//! NSH 通过 AppOptions.single_instance 将后续启动参数转交首个实例。

use nsh_core::{element::desktop::launch, prelude::*};

use super::MainWindow;

/// 不同目录的便携版可并行使用，规范路径大小写差异不产生新实例。
pub fn app_id() -> String {
    let exe = std::env::current_exe()
        .ok()
        .map(|path| std::fs::canonicalize(&path).unwrap_or(path))
        .unwrap_or_default();
    id_for_path(&exe.to_string_lossy())
}

fn id_for_path(path: &str) -> String {
    let key = path
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("com.anewdo.fragmenta.p{key:016x}")
}

fn visible(args: &[String]) -> bool {
    !args.iter().any(|arg| arg == "--silent")
}

pub(super) fn visible_at_launch() -> bool {
    visible(&launch().args)
}

pub(super) fn listen(main: MainWindow) {
    // on_reopen 先于参数到达，即使是 --silent 也会触发，故只处理带参数的事件。
    spawn(async move {
        loop {
            if visible(&next_second_instance().await.args) {
                main.show();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_copies_have_distinct_ids() {
        let id = id_for_path(r"C:\Apps\Fragmenta.exe");
        assert_eq!(id, id_for_path(r"c:\apps\fragmenta.exe"));
        assert_ne!(id, id_for_path(r"D:\Apps\Fragmenta.exe"));
    }

    #[test]
    fn only_silent_launch_skips_the_window() {
        assert!(visible(&[]));
        assert!(visible(&["--silent-no".into()]));
        assert!(!visible(&["--silent".into()]));
    }
}
