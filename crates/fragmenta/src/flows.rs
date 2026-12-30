use fragmenta_core::{db::Db, settings::Settings};
use nsh_core::{
    platform::{Idiom, Os},
    prelude::*,
};
use nsh_testing::{DialogAnswer, Headless, windowed_root};
use std::path::PathBuf;

use crate::{
    State, shell,
    store::{Editor, blank},
};

fn state() -> State {
    let dir = engine_context::<PathBuf>().unwrap();
    let settings = Settings {
        data_dir: dir.to_path_buf(),
        ..Default::default()
    };
    State::new(
        Db::open(&dir.join("fragmenta.db")).unwrap(),
        settings,
        dir.join("settings.json"),
    )
}

#[component]
fn Workspace() -> impl IntoElement {
    shell::main_view(state())
}

fn start<C: Component>(temp: &tempfile::TempDir) -> Headless
where
    C::Props: Default,
{
    let mut config = nsh_engine::EngineConfig::new(windowed_root::<C>());
    config.viewport = size(px(1180.), px(740.));
    config.environment.os = Os::Windows;
    config.environment.idiom = Idiom::Desktop;
    config.context = config.context.with(temp.path().to_path_buf());
    Headless::start(config).unwrap()
}

#[test]
fn write_preview_filter_restart_and_delete() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut app = start::<Workspace>(&dir);
    app.wait_for("id:note-title")?;
    app.type_text("id:note-title", "出发之前")?;
    app.type_text("id:note-body", "# 收拾行李")?;
    app.press("分屏")?;
    app.wait_for("已保存")?;
    app.press("预览")?;
    app.wait_for("text:收拾行李")?;
    app.press("源码")?;
    app.press("＋ 新建笔记")?;
    app.type_text("id:note-title", "新的记录")?;
    app.press("label:待办")?;
    app.wait_for("今天")?;
    app.press("label:笔记")?;
    app.type_text("text:搜索标题或正文", "行李")?;
    app.press("出发之前")?;
    assert_eq!(app.screen().input_text("id:note-body")?, Some("# 收拾行李"));
    drop(app);

    let db = Db::open(&dir.path().join("fragmenta.db")).unwrap();
    let notes = db.notes(&Default::default()).unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].title, "新的记录");
    assert_eq!(notes[1].content, "# 收拾行李");
    let mut app = start::<Workspace>(&dir);
    app.wait_for("id:note-title")?;
    assert_eq!(app.screen().input_text("id:note-title")?, Some("新的记录"));
    app.on_dialog(|_| DialogAnswer::Press("删除".to_owned()));
    app.press("删除")?;
    app.wait_for("新笔记")?;
    assert_eq!(db.notes(&Default::default()).unwrap().len(), 1);
    Ok(())
}

#[component]
fn ConcurrentEditors() -> impl IntoElement {
    let s = state();
    let a = Editor::new(s, blank());
    let b = Editor::new(s, blank());
    let db = s.db.get();
    a.edit(s, |n| n.title = "甲".into());
    b.edit(s, |n| n.title = "乙".into());
    assert!(s.flush());
    assert_ne!(a.id(), b.id());
    a.set_tags(s, vec!["已整理".into()]);
    assert!(b.switch(s, a.note.get()));
    a.edit(s, |n| n.content = "同步".into());
    b.edit(s, |n| n.title = "新标题".into());
    assert!(s.flush());
    assert_eq!(a.note.get(), b.note.get());
    let notes = db.notes(&Default::default()).unwrap();
    assert_eq!(notes.len(), 2);
    let edited = notes.iter().find(|n| n.id == a.id()).unwrap();
    assert_eq!(edited.content, "同步");
    assert_eq!(edited.title, "新标题");
    assert_eq!(edited.tags, ["已整理"]);
    db.delete_note(a.id()).unwrap();
    a.edit(s, |n| n.content = "最后一段".into());
    assert!(!a.switch(s, blank()));
    assert!(a.failed.get());
    assert_eq!(a.note.get().content, "最后一段");
    text("已保留草稿")
}

#[test]
fn simultaneous_drafts_follow_their_own_note_and_failed_save_blocks_switch() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut app = start::<ConcurrentEditors>(&dir);
    app.wait_for("已保留草稿")
}
