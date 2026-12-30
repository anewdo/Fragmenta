//! Portable data layout shared with the original Windows application.
use fragmenta_core::{
    db::Db,
    settings::{self, Settings},
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{migrate, session::BridgeResult};

/// NSH dev runners and CLI tests are shared tools, never store notes beside them.
pub fn home() -> BridgeResult<PathBuf> {
    if let Some(home) = std::env::var_os("FRAGMENTA_HOME").filter(|p| !p.is_empty()) {
        return Ok(std::path::absolute(home)?);
    }
    let exe = std::env::current_exe()?;
    let name = exe
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if name == "nsh" || name.starts_with("nsh-") || name.starts_with("fragmenta_native-") {
        return Ok(nsh_core::data_dir()
            .ok_or("请设置 FRAGMENTA_HOME 作为开发数据目录")?
            .join("fragmenta-dev"));
    }
    Ok(exe.parent().ok_or("无法定位应用目录")?.to_path_buf())
}

pub fn load(home: &Path) -> BridgeResult<Settings> {
    fs::create_dir_all(home)?;
    let file = home.join("settings.json");
    let mut settings = Settings::load(&file)?;
    if !file.try_exists()? {
        settings.data_dir = home.join("data");
        persist(home, &settings)?;
    } else {
        // Existing settings may predate data_dir. Resolve relative paths consistently
        // even when autostart launches the executable with a different working directory.
        let saved: Value = serde_json::from_slice(&fs::read(&file)?)?;
        if saved.get("data_dir").is_none() {
            settings.data_dir = home.join("data");
        } else if settings.data_dir.is_relative() {
            settings.data_dir = home.join(&settings.data_dir);
        }
    }
    Ok(settings)
}

pub fn persist(home: &Path, settings: &Settings) -> BridgeResult<()> {
    let tmp = home.join(format!("settings.{}.tmp", std::process::id()));
    settings.save(&tmp)?;
    fs::rename(tmp, home.join("settings.json"))?;
    Ok(())
}

pub fn update(previous: &Settings, patch: &Value) -> BridgeResult<Settings> {
    let mut merged = serde_json::to_value(previous)?;
    for (k, value) in patch.as_object().ok_or("设置格式无效")? {
        if k == "data_dir" && value != &merged[k] {
            return Err("请使用存储迁移功能更改数据目录".into());
        }
        if merged.get(k).is_none() {
            return Err(format!("不支持的设置 {k}").into());
        }
        if k == "layout" {
            for (key, item) in value.as_object().ok_or("布局格式无效")? {
                merged[k][key] = item.clone();
            }
        } else {
            merged[k] = value.clone();
        }
    }
    let mut next: Settings = serde_json::from_value(merged)?;
    next.editor_font_px = settings::clamp_font_px(next.editor_font_px);
    next.tile_font_px = settings::clamp_font_px(next.tile_font_px);
    next.editor_line_height = settings::clamp_line_height(next.editor_line_height);
    next.tile_line_height = settings::clamp_line_height(next.tile_line_height);
    next.editor_font_family = settings::normalize_font_family(next.editor_font_family);
    next.tile_font_family = settings::normalize_font_family(next.tile_font_family);
    next.custom_font_families = settings::normalize_font_families(next.custom_font_families);
    Ok(next)
}

pub fn relocate(home: &Path, db: &Db, settings: &mut Settings, path: &str) -> BridgeResult<()> {
    let target = if path.is_empty() {
        home.join("data")
    } else {
        PathBuf::from(path)
    };
    if !target.is_absolute() {
        return Err("请选择绝对路径".into());
    }
    if target != settings.data_dir {
        let mut next = settings.clone();
        next.data_dir.clone_from(&target);
        migrate::switch_directory(db, &settings.data_dir, &target, || {
            persist(home, &next).map_err(|e| e.to_string())
        })?;
        *settings = next;
    }
    Ok(())
}

pub fn open_folder(settings: &Settings) -> BridgeResult<()> {
    #[cfg(windows)]
    {
        let windows = std::env::var_os("SystemRoot").ok_or("无法定位 Windows 目录")?;
        std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
            .arg(&settings.data_dir)
            .spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = settings;
        Err("仅支持 Windows".into())
    }
}
