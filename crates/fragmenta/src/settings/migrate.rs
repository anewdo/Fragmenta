//! 数据目录切换。独立备份数据库和图库，保留旧目录作为切换时的快照。

use fragmenta_core::db::Db;
use std::fs;
use std::io;
use std::path::Path;

/// 返回错误时仍使用原来的数据库。
#[derive(Debug, thiserror::Error)]
pub enum DataDirError {
    /// 目标目录与当前数据目录相同或互为父子嵌套。
    #[error("目标目录与当前数据目录相同或相互嵌套，请另选位置")]
    SameOrNested,
    /// 目标目录已存在且非空。
    #[error("目标目录非空，迁移要求空目录或不存在（将自动新建）")]
    NotEmpty,
    /// 目标位置不是文件夹。
    #[error("目标位置不是文件夹")]
    NotDirectory,
    /// 目标目录不可写。
    #[error("目标目录不可写：{0}")]
    NotWritable(io::Error),
    /// 在线备份或试开失败。
    #[error("数据库在线备份失败：{0}")]
    Backup(#[from] fragmenta_core::db::DbError),
    /// imgs 图库随迁拷贝失败。
    #[error("图库随迁失败：{0}")]
    Copy(#[source] io::Error),
    /// settings.json 持久化失败（目标产物已清理，内存态未变）。
    #[error("保存设置失败：{0}")]
    Save(String),
}

/// 校验迁移目标目录：不存在则新建；已存在时必须为空；
/// canonicalize 后与当前数据目录相同或互为父子嵌套一律拒绝。
///
/// 校验失败时若目标目录系本次新建，顺带移除（仅空目录可删，不留垃圾）。
fn validate_target(old_dir: &Path, new_dir: &Path) -> Result<(), DataDirError> {
    let created = !new_dir.exists();
    let check = || -> Result<(), DataDirError> {
        if created {
            fs::create_dir_all(new_dir).map_err(DataDirError::NotWritable)?;
        }
        if !new_dir.is_dir() {
            return Err(DataDirError::NotDirectory);
        }
        // canonicalize 归一（大小写 / .. / 短路径名）后再判同目录与嵌套：
        // 同目录会让备份源目标同文件，嵌套可能递归复制图库。
        let old_canon = old_dir.canonicalize().map_err(DataDirError::NotWritable)?;
        let new_canon = new_dir.canonicalize().map_err(DataDirError::NotWritable)?;
        if new_canon == old_canon
            || new_canon.starts_with(&old_canon)
            || old_canon.starts_with(&new_canon)
        {
            return Err(DataDirError::SameOrNested);
        }
        // 目标必须为空目录（本次新建的自然为空）
        if fs::read_dir(&new_canon)
            .map_err(DataDirError::NotWritable)?
            .next()
            .is_some()
        {
            return Err(DataDirError::NotEmpty);
        }
        Ok(())
    };
    let result = check();
    if result.is_err() && created {
        // 本次新建的空目录，失败时移除；预存的旧目录不动
        let _ = fs::remove_dir(new_dir);
    }
    result
}

/// 调用前由界面同步保存所有打开的便笺。此处不让出事件循环，确保快照和切换之间
/// 不会有其他界面事件继续向旧库写入。持久化是最后一个可能失败的步骤。
pub(super) fn switch_directory(
    db: &Db,
    old: &Path,
    target: &Path,
    persist: impl FnOnce() -> Result<(), String>,
) -> Result<(), DataDirError> {
    validate_target(old, target)?;
    let db_path = target.join("fragmenta.db");
    let images = target.join("imgs");
    fs::File::create_new(&db_path).map_err(DataDirError::NotWritable)?;
    if let Err(error) = fs::create_dir(&images) {
        let _ = fs::remove_file(&db_path);
        return Err(DataDirError::NotWritable(error));
    }
    let stage = || {
        let staged = db.stage_migration(&db_path)?;
        let src = old.join("imgs");
        if src.try_exists().map_err(DataDirError::Copy)? {
            copy_images(&src, &images).map_err(DataDirError::Copy)?;
        }
        persist().map_err(DataDirError::Save)?;
        Ok(staged)
    };
    match stage() {
        Ok(staged) => {
            db.swap_connection(staged);
            Ok(())
        }
        Err(error) => {
            // 暂存连接已关闭。只回收本次创建的目标产物，保留原数据及用户选择的文件夹。
            let _ = fs::remove_file(db_path);
            let _ = fs::remove_dir_all(images);
            Err(error)
        }
    }
}

fn copy_images(src: &Path, dst: &Path) -> io::Result<()> {
    // 不跟随符号链接或 Windows 目录联接，以免复制到图库之外或循环。
    let metadata = fs::symlink_metadata(src)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & REPARSE_POINT != 0 {
            return Err(io::Error::other(format!(
                "图库中包含链接：{}",
                src.display()
            )));
        }
    }
    if !metadata.is_dir() {
        return Err(io::Error::other(format!("无效图库目录：{}", src.display())));
    }
    for item in fs::read_dir(src)? {
        let item = item?;
        let to = dst.join(item.file_name());
        let kind = item.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&to)?;
            copy_images(&item.path(), &to)?;
        } else if kind.is_file() {
            fs::copy(item.path(), to)?;
        } else {
            return Err(io::Error::other(format!(
                "无法复制图库文件：{}",
                item.path().display()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fragmenta_core::model::{Note, NoteFilter, Todo};
    use fragmenta_core::settings::Settings;
    use jiff::{Timestamp, civil::Date};

    fn seed(dir: &Path) -> Db {
        let db = Db::open(&dir.join("fragmenta.db")).unwrap();
        let now = Timestamp::now();
        db.upsert_note(&mut Note {
            id: 0,
            title: "原始内容".into(),
            content: "![图片](imgs/pic.png)".into(),
            tags: vec![],
            created_at: now,
            updated_at: now,
        })
        .unwrap();
        db.upsert_todo(&mut Todo {
            id: 0,
            content: "迁移前待办".into(),
            date: Date::new(2026, 10, 23).unwrap(),
            interval: None,
            done: false,
            created_at: now,
            updated_at: now,
        })
        .unwrap();
        fs::create_dir(dir.join("imgs")).unwrap();
        fs::write(dir.join("imgs/pic.png"), b"test").unwrap();
        db
    }

    fn read_note(db: &Db) -> Note {
        db.notes(&NoteFilter::default()).unwrap().pop().unwrap()
    }

    #[test]
    fn snapshot_is_preserved_and_new_edits_use_new_connection() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("data");
        let target = tmp.path().join("新目录");
        let prefs = tmp.path().join("settings.json");
        let db = seed(&old);
        switch_directory(&db, &old, &target, || {
            Settings {
                data_dir: target.clone(),
                ..Default::default()
            }
            .save(&prefs)
            .map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(Settings::load(&prefs).unwrap().data_dir, target);
        let day = Date::new(2026, 10, 23).unwrap();
        assert_eq!(db.todos_between(day, day).unwrap().len(), 1);
        assert_eq!(fs::read(target.join("imgs/pic.png")).unwrap(), b"test");
        assert_eq!(fs::read(old.join("imgs/pic.png")).unwrap(), b"test");
        let mut note = read_note(&db);
        note.title = "切换后编辑".into();
        db.upsert_note(&mut note).unwrap();
        drop(db);
        assert_eq!(
            read_note(&Db::open(&target.join("fragmenta.db")).unwrap()).title,
            "切换后编辑"
        );
        assert_eq!(
            read_note(&Db::open(&old.join("fragmenta.db")).unwrap()).title,
            "原始内容"
        );
    }

    #[test]
    fn rejects_nonempty_and_nested_folders_before_persisting() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("data");
        let db = seed(&old);
        let occupied = tmp.path().join("occupied");
        fs::create_dir(&occupied).unwrap();
        fs::write(occupied.join("unrelated"), b"keep").unwrap();
        for nested in [old.clone(), old.join("nested"), tmp.path().to_path_buf()] {
            assert!(matches!(
                switch_directory(&db, &old, &nested, || panic!("unexpected save")),
                Err(DataDirError::SameOrNested)
            ));
        }
        assert!(matches!(
            switch_directory(&db, &old, &occupied, || panic!("unexpected save")),
            Err(DataDirError::NotEmpty)
        ));
        assert_eq!(fs::read(occupied.join("unrelated")).unwrap(), b"keep");
    }

    #[test]
    fn invalid_gallery_does_not_commit_the_directory_switch() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("data");
        let target = tmp.path().join("new");
        let db = Db::open(&old.join("fragmenta.db")).unwrap();
        fs::write(old.join("imgs"), b"not a folder").unwrap();
        let result = switch_directory(&db, &old, &target, || panic!("unexpected save"));
        assert!(matches!(result, Err(DataDirError::Copy(_))));
        assert_eq!(fs::read_dir(target).unwrap().count(), 0);
        assert_eq!(fs::read(old.join("imgs")).unwrap(), b"not a folder");
    }

    #[test]
    fn failed_save_releases_staged_files_and_keeps_existing_connection() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("data");
        let target = tmp.path().join("new");
        let db = seed(&old);
        let result = switch_directory(&db, &old, &target, || Err("只读".to_string()));
        assert!(matches!(result, Err(DataDirError::Save(_))));
        assert_eq!(fs::read_dir(target).unwrap().count(), 0);
        assert_eq!(read_note(&db).title, "原始内容");
        assert_eq!(fs::read(old.join("imgs/pic.png")).unwrap(), b"test");
    }
}
