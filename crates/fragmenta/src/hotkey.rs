//! 先向系统申请新热键，获准后才释放旧键。所有绑定归属应用根，切换页面不影响注册。

use nsh_core::{
    desktop::Shortcut,
    element::desktop::{register_global_shortcut, unregister_global_shortcut},
    prelude::*,
};

use crate::State;

#[derive(Clone, Copy)]
struct Hotkey {
    root: Owner,
    state: State,
    current: Stored<Option<(Shortcut, String)>>,
    busy: Stored<bool>,
}

pub(super) fn install(s: State) {
    global::<Option<Hotkey>>().set(Some(Hotkey {
        root: Owner::current(),
        state: s,
        current: stored(None),
        busy: stored(false),
    }));
    let key = s
        .settings
        .with_untracked(|settings| settings.tile_hotkey.clone());
    spawn(async move {
        if let Err(error) = rebind(&key).await {
            s.notify(error);
        }
    });
}

/// 兼容旧设置中的 KeyN、Digit5 等物理键名。
fn normalize(key: &str) -> String {
    let mut parts: Vec<_> = key.split('+').map(str::trim).collect();
    if let Some(key) = parts.last_mut() {
        let lower = key.to_ascii_lowercase();
        if lower
            .strip_prefix("key")
            .is_some_and(|v| v.len() == 1 && v.as_bytes()[0].is_ascii_alphabetic())
        {
            *key = &key[3..];
        } else if lower
            .strip_prefix("digit")
            .is_some_and(|v| v.len() == 1 && v.as_bytes()[0].is_ascii_digit())
        {
            *key = &key[5..];
        }
    }
    parts.join("+")
}

// 设置页在系统应答之前被卸载时，撤回本次申请，继续保留旧键。
struct Pending {
    hotkey: Hotkey,
    key: Option<String>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        if self.hotkey.root.is_live() {
            self.hotkey.busy.replace(false);
            if let Some(key) = &self.key {
                unregister_global_shortcut(key);
            }
        }
    }
}

pub(crate) async fn rebind(key: &str) -> Result<(), String> {
    let key = normalize(key);
    let next = Shortcut::parse(&key, false).map_err(|_| format!("快捷键格式无效（{key}）"))?;
    let hotkey = global::<Option<Hotkey>>()
        .get_untracked()
        .ok_or("快捷键服务尚未就绪")?;
    if hotkey.busy.get() {
        return Err("正在更改快捷键，请稍后重试".into());
    }
    if hotkey
        .current
        .with(|old| old.as_ref().is_some_and(|(active, _)| *active == next))
    {
        return Ok(());
    }

    hotkey.busy.replace(true);
    let mut pending = Pending {
        hotkey,
        key: Some(key.clone()),
    };
    let answer = hotkey.root.run(|| {
        register_global_shortcut(&key, move || {
            hotkey.state.new_tile();
        })
    });
    if !answer.await {
        return Err(format!("无法注册 {key}，请检查是否被占用或更换组合键"));
    }
    pending.key = None;
    if let Some((_, old)) = hotkey.current.replace(Some((next, key))) {
        unregister_global_shortcut(&old);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_existing_hotkey_settings_and_equivalent_bindings() {
        let parse = |key| Shortcut::parse(&normalize(key), false).unwrap();
        assert_eq!(parse("ctrl+alt+n"), parse("Alt + Ctrl + KeyN"));
        assert_eq!(parse("ctrl+5"), parse("Control+Digit5"));
        assert_eq!(parse("super+F5"), parse("win+f5"));
        assert!(Shortcut::parse(&normalize("ctrl+NotAKey"), false).is_err());
    }
}
