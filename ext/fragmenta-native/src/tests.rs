use super::*;
use std::fs;
use tempfile::tempdir;

const PNG: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=";

#[test]
fn native_module_shares_persisted_settings_between_calls() -> BridgeResult<()> {
    use crate::Fragmenta;
    let dir = tempdir()?;
    *CURRENT.lock().unwrap() = Some(Session::open(dir.path().into())?);
    let call = |route: &str, args: Value| -> BridgeResult<Value> {
        Ok(serde_json::from_str(&Fragmenta::request(
            route.to_owned(),
            args.to_string(),
        )?)?)
    };
    assert!(call("settings.get", json!([])).is_err());
    assert!(call("missing", json!({})).is_err());
    let initial = call("settings.get", json!({}))?;
    assert_eq!(initial["data_dir"], json!(dir.path().join("data")));
    call(
        "settings.save",
        json!({
            "theme":"Dark","editor_font_px":75,"editor_font_family":"  ",
            "custom_font_families":["Arial"," arial "],"layout":{"tile_width":400}
        }),
    )?;
    let settings = call("settings.get", json!({}))?;
    assert_eq!(settings["theme"], "Dark");
    assert_eq!(settings["editor_font_px"], 24.0);
    assert_eq!(settings["editor_font_family"], Value::Null);
    assert_eq!(settings["custom_font_families"], json!(["Arial"]));
    assert_eq!(settings["layout"]["tile_width"], 400.0);
    assert_eq!(
        settings["layout"]["tile_height"],
        initial["layout"]["tile_height"]
    );
    assert!(call("settings.save", json!({"data_dir":"."})).is_err());
    assert!(call("settings.save", json!({"theme":"Invalid"})).is_err());
    *CURRENT.lock().unwrap() = None;
    let mut reopened = Session::open(dir.path().into())?;
    assert_eq!(reopened.dispatch("settings.get", &json!({}))?, settings);
    Ok(())
}

#[test]
fn edits_keep_current_tags_while_search_and_counts_follow_changes() -> BridgeResult<()> {
    let dir = tempdir()?;
    let mut s = Session::open(dir.path().into())?;
    let mut note = s.dispatch(
        "saveNote",
        &json!({"id":0,"title":"草稿","content":"第一行"}),
    )?;
    let id = note["id"].clone();
    assert!(id.as_i64().unwrap() > 0);
    s.dispatch("createTag", &json!({"name":"随笔","color":"#00abba"}))?;
    assert!(s.dispatch("createTag", &json!({"name":"随笔"})).is_err());
    assert!(s.dispatch("createTag", &json!({"name":" "})).is_err());
    s.dispatch("setNoteTags", &json!({"id":id,"tags":["随笔"," 随笔 ",""]}))?;
    s.dispatch("renameTag", &json!({"name":"随笔","to":"手记"}))?;
    s.dispatch("colorTag", &json!({"name":"手记","color":"#aabbcc"}))?;
    let tags = s.dispatch("tags", &json!({}))?;
    assert_eq!(tags[0]["note_count"], 1);
    assert_eq!(tags[0]["color"], "#aabbcc");
    note["content"] = json!("原窗口的编辑");
    let saved = s.dispatch("saveNote", &note)?;
    assert_eq!(saved["tags"], json!(["手记"]));
    assert_eq!(saved["created_at"], note["created_at"]);
    let filter = json!({"tags":["手记"],"query":"窗口","sort":"Title"});
    assert_eq!(s.dispatch("notes", &filter)?, json!([saved]));
    s.dispatch("deleteTag", &json!({"name":"手记"}))?;
    assert_eq!(s.dispatch("notes", &filter)?, json!([]));
    s.dispatch("deleteNote", &json!({"id":id}))?;
    assert!(s.dispatch("saveNote", &note).is_err());
    assert_eq!(s.dispatch("notes", &json!({}))?, json!([]));
    Ok(())
}

#[test]
fn todo_intervals_and_dates_round_trip_without_timezone_shifts() -> BridgeResult<()> {
    let dir = tempdir()?;
    let mut s = Session::open(dir.path().into())?;
    let range = json!({"from":"2028-02-29","to":"2028-02-29"});
    let mut todo = json!({
        "id":0,"date":"2028-02-29","content":"读书","done":false,
        "start":"08:30","end":"10:00"
    });
    for invalid in [json!("08:30"), json!("28:00"), json!("10:0"), Value::Null] {
        let mut invalid_todo = todo.clone();
        invalid_todo["end"] = invalid;
        assert!(s.dispatch("saveTodo", &invalid_todo).is_err());
    }
    let saved = s.dispatch("saveTodo", &todo)?;
    todo["id"] = saved["id"].clone();
    assert_eq!(s.dispatch("todos", &range)?, json!([todo]));
    todo["start"] = Value::Null;
    todo["end"] = Value::Null;
    todo["done"] = json!(true);
    assert_eq!(s.dispatch("saveTodo", &todo)?, todo);
    assert_eq!(s.dispatch("todos", &range)?, json!([todo]));
    s.dispatch("deleteTodo", &todo)?;
    assert_eq!(s.dispatch("todos", &range)?, json!([]));
    Ok(())
}

#[test]
fn preview_and_export_only_use_current_gallery_after_migration() -> BridgeResult<()> {
    let dir = tempdir()?;
    let mut s = Session::open(dir.path().into())?;
    let image = json!({"mime":"image/png","base64":PNG});
    let src = s.dispatch("importImage", &image)?;
    assert_eq!(s.dispatch("importImage", &image)?, src);
    let target = dir.path().join("新数据");
    let old_image = dir.path().join("data").join(src.as_str().unwrap());
    let settings = s.dispatch("settings.migrate", &json!({"path":target}))?;
    assert_eq!(settings["data_dir"], json!(target));
    drop(s);
    let mut s = Session::open(dir.path().into())?;
    assert!(old_image.is_file());
    assert_eq!(
        s.dispatch("imageData", &json!({"src":src}))?,
        format!("data:image/png;base64,{PNG}")
    );
    assert_eq!(
        s.dispatch("imageData", &json!({"src":old_image}))?,
        Value::Null
    );
    let text = format!(
        "![]({}) ![]({})",
        src.as_str().unwrap(),
        old_image.display()
    );
    for title in ["Title", "title", "NUL.txt"] {
        s.dispatch("saveNote", &json!({"id":0,"title":title,"content":text}))?;
    }
    let out = dir.path().join("导出");
    let export = json!({"path":out});
    let report = s.dispatch("notes.export", &export)?;
    assert_eq!(
        report,
        json!({"notes":3,"assets":1,"failures":0,"path":out})
    );
    assert_eq!(fs::read_dir(&out)?.count(), 4);
    assert_eq!(fs::read_dir(out.join("assets"))?.count(), 1);
    let again = s.dispatch("notes.export", &export)?;
    assert_ne!(again["path"], report["path"]);
    Ok(())
}

#[test]
fn invalid_gallery_links_return_null_and_block_export_before_creating_files() -> BridgeResult<()> {
    let dir = tempdir()?;
    let mut s = Session::open(dir.path().into())?;
    let output = dir.path().join("export");
    let export = json!({"path":output});
    let mut note = json!({"title":"路径检查","id":0});
    for bad in [
        "imgs/",
        "imgs/../fragmenta.db",
        "imgs//server",
        "imgs/C:/one",
        "imgs/a\\b",
        "imgs/a:stream",
        "imgs/CON.txt",
        "imgs/test/./n",
    ] {
        assert!(s.dispatch("imageData", &json!({"src":bad}))?.is_null());
        note["content"] = json!(format!("![]({bad})"));
        note = s.dispatch("saveNote", &note)?;
        assert!(s.dispatch("notes.export", &export).is_err());
    }
    assert!(!output.exists());
    Ok(())
}

#[cfg(windows)]
#[test]
fn junction_cannot_expose_external_images_to_preview_export_or_migration() -> BridgeResult<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::process::Command;
    let dir = tempdir()?;
    let mut s = Session::open(dir.path().into())?;
    let outside = dir.path().join("outside");
    fs::create_dir(&outside)?;
    fs::write(outside.join("private.png"), STANDARD.decode(PNG)?)?;
    let imgs = dir.path().join("data/imgs");
    fs::create_dir_all(&imgs)?;
    // Fixed arguments run in a private temporary directory. Both the junction
    // and its destination are part of this fixture.
    let result = Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/j", r"data\imgs\link", "outside"])
        .current_dir(dir.path())
        .output()?;
    assert!(result.status.success(), "{result:?}");
    assert!(imgs.join("link/private.png").is_file());
    let image = json!({"src":"imgs/link/private.png"});
    assert!(s.dispatch("imageData", &image)?.is_null());
    let note = json!({"id":0,"title":"图片","content":"![](imgs/link/private.png)"});
    s.dispatch("saveNote", &note)?;
    let out = json!({"path":dir.path().join("copy")});
    assert!(s.dispatch("notes.export", &out).is_err());
    assert!(s.dispatch("settings.migrate", &out).is_err());
    assert_eq!(
        fs::read(outside.join("private.png"))?,
        STANDARD.decode(PNG)?
    );
    Ok(())
}
