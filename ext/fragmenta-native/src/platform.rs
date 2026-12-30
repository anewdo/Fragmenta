#[cfg(windows)]
pub fn installed_fonts() -> Vec<String> {
    use std::{collections::BTreeSet, ptr};
    use windows_sys::Win32::Graphics::Gdi::{
        DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC, TEXTMETRICW,
    };

    unsafe extern "system" fn collect(
        font: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        data: isize,
    ) -> i32 {
        // EnumFontFamiliesExW 在当前线程同步调用，LOGFONTW 与调用者的集合都在有效期内。
        let face = unsafe { &(*font).lfFaceName };
        let end = face.iter().position(|&c| c == 0).unwrap_or(face.len());
        let name = String::from_utf16_lossy(&face[..end]);
        if !name.is_empty() && !name.starts_with('@') {
            let names = unsafe { &mut *(data as *mut BTreeSet<String>) };
            names.insert(name);
        }
        1
    }

    let mut names = BTreeSet::<String>::new();
    let request = LOGFONTW {
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    // 同一个线程获取并释放屏幕 DC，names 在枚举返回前不会移动。
    unsafe {
        let dc = GetDC(ptr::null_mut());
        if !dc.is_null() {
            EnumFontFamiliesExW(
                dc,
                &request,
                Some(collect),
                ptr::from_mut(&mut names) as isize,
                0,
            );
            ReleaseDC(ptr::null_mut(), dc);
        }
    }
    names.into_iter().collect()
}

#[cfg(not(windows))]
pub fn installed_fonts() -> Vec<String> {
    Vec::new()
}

use serde_json::{Value, json};

#[cfg(not(windows))]
pub fn cursor(_: &Value) -> Value {
    Value::Null
}

/// NSH places each monitor in points relative to the primary display. Match its
/// display id so a secondary screen can use a different DPI from the primary.
#[cfg(windows)]
pub fn cursor(body: &Value) -> Value {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{
            DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST,
            MONITORINFOEXW, MonitorFromPoint,
        },
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            WindowsAndMessaging::{EDD_GET_DEVICE_INTERFACE_NAME, GetCursorPos},
        },
    };
    let mut p = POINT::default();
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut device = DISPLAY_DEVICEW {
        cb: size_of::<DISPLAY_DEVICEW>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut y_dpi) = (96_u32, 96_u32);
    // The output structures and monitor name outlive each synchronous Win32 call.
    unsafe {
        if GetCursorPos(&mut p) == 0 {
            return Value::Null;
        }
        let monitor = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, std::ptr::from_mut(&mut info).cast()) == 0
        {
            return Value::Null;
        }
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut y_dpi) < 0 || dpi == 0 {
            dpi = 96;
        }
        EnumDisplayDevicesW(
            info.szDevice.as_ptr(),
            0,
            &mut device,
            EDD_GET_DEVICE_INTERFACE_NAME,
        );
    }
    let raw: &[u16] = if device.DeviceID[0] != 0 {
        &device.DeviceID
    } else {
        &info.szDevice
    };
    let name =
        String::from_utf16_lossy(&raw[..raw.iter().position(|c| *c == 0).unwrap_or(raw.len())]);
    let id = format!(
        "{:016x}",
        nsh_core::desktop::DisplayId::from_name(name.as_bytes()).0
    );
    let scale = 96.0 / f64::from(dpi);
    let (mut x, mut y) = (f64::from(p.x) * scale, f64::from(p.y) * scale);
    if let Some(display) = body["displays"]
        .as_array()
        .and_then(|items| items.iter().find(|d| d["id"] == id))
    {
        let origin = &display["bounds"]["origin"];
        let rect = info.monitorInfo.rcMonitor;
        x = origin["x"].as_f64().unwrap_or(0.) + f64::from(p.x - rect.left) * scale;
        y = origin["y"].as_f64().unwrap_or(0.) + f64::from(p.y - rect.top) * scale;
    }
    json!({ "x": x, "y": y })
}
