use std::{path::PathBuf, sync::Mutex};

use fragmenta_core::{
    db::Db,
    model::{Note, NoteFilter, NoteSort, Todo, normalize_tags},
    settings::Settings,
};
use jiff::{
    Timestamp,
    civil::{Date, Time},
};
use serde_json::{Value, json};

use crate::{files, platform, settings};

pub type BridgeResult<T> = Result<T, Box<dyn std::error::Error>>;

// The main window, hidden tray user interface and all quick notes share a
// connection and a single settings snapshot. Serialize migrations with writes.
static CURRENT: Mutex<Option<Session>> = Mutex::new(None);

pub fn request(route: &str, body: &str) -> Result<String, String> {
    let run = || -> BridgeResult<String> {
        let body: Value = serde_json::from_str(body)?;
        if !body.is_object() {
            return Err("请求内容应为 JSON 对象".into());
        }
        let mut guard = CURRENT.lock().map_err(|_| "数据服务不可用")?;
        if guard.is_none() {
            *guard = Some(Session::open(settings::home()?)?);
        }
        let session = guard.as_mut().ok_or("无法连接笔记库")?;
        Ok(session.dispatch(route, &body)?.to_string())
    };
    run().map_err(|e| e.to_string())
}

struct Session {
    home: PathBuf,
    db: Db,
    settings: Settings,
}

impl Session {
    fn open(home: PathBuf) -> BridgeResult<Self> {
        let settings = settings::load(&home)?;
        let db = Db::open(&settings.data_dir.join("fragmenta.db"))?;
        Ok(Self { home, db, settings })
    }

    fn dispatch(&mut self, route: &str, body: &Value) -> BridgeResult<Value> {
        let db = &self.db;
        let field = |name: &str| {
            body.get(name)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("缺少文本字段 {name}"))
        };
        let id = || {
            body["id"]
                .as_i64()
                .filter(|id| *id >= 0)
                .ok_or("无效的编号")
        };
        let name = || nonempty(&body["name"], "标签名");
        let tags = || -> BridgeResult<Vec<String>> {
            Ok(normalize_tags(serde_json::from_value::<Vec<String>>(
                body["tags"].clone(),
            )?))
        };
        let color = || -> BridgeResult<Option<&str>> {
            match body.get("color") {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(v))
                    if v.len() == 7
                        && v.starts_with('#')
                        && v[1..].bytes().all(|c| c.is_ascii_hexdigit()) =>
                {
                    Ok(Some(v))
                }
                _ => Err("颜色必须为 #RRGGBB".into()),
            }
        };

        let result = match route {
            "settings.get" => json!(self.settings),
            "settings.save" => {
                let next = settings::update(&self.settings, body)?;
                settings::persist(&self.home, &next)?;
                self.settings = next;
                json!(self.settings)
            }
            "settings.fonts" => json!(platform::installed_fonts()),
            "settings.open" => {
                settings::open_folder(&self.settings)?;
                Value::Null
            }
            "settings.migrate" => {
                settings::relocate(&self.home, db, &mut self.settings, field("path")?)?;
                json!(self.settings)
            }
            "notes.export" => files::export(db, &self.settings.data_dir, field("path")?)?,
            "importImage" => {
                files::import(&self.settings.data_dir, field("mime")?, field("base64")?)?
            }
            "imageData" => json!(files::image_data(&self.settings.data_dir, field("src")?)),
            "cursor" => platform::cursor(body),
            "notes" => {
                let filter = NoteFilter {
                    query: body["query"].as_str().unwrap_or_default().to_owned(),
                    tags: if body.get("tags").is_some() {
                        tags()?
                    } else {
                        vec![]
                    },
                    sort: match body["sort"].as_str().unwrap_or("UpdatedAt") {
                        "UpdatedAt" => NoteSort::UpdatedAt,
                        "CreatedAt" => NoteSort::CreatedAt,
                        "Title" => NoteSort::Title,
                        _ => return Err("无效的笔记排序方式".into()),
                    },
                };
                Value::Array(db.notes(&filter)?.iter().map(note_json).collect())
            }
            "saveNote" => {
                let now = Timestamp::now();
                let mut note = Note {
                    id: id()?,
                    title: field("title")?.to_string(),
                    content: field("content")?.to_string(),
                    tags: vec![],
                    created_at: now,
                    updated_at: now,
                };
                // Text edits and tag changes are separate operations. Never accept
                // stale tags from an editor that has been open in another window.
                if note.id != 0 {
                    note.tags = db
                        .notes(&NoteFilter::default())?
                        .into_iter()
                        .find(|v| v.id == note.id)
                        .ok_or("笔记已删除")?
                        .tags;
                }
                db.upsert_note(&mut note)?;
                note_json(&note)
            }
            "deleteNote" => {
                db.delete_note(id()?)?;
                Value::Null
            }
            "setNoteTags" => {
                db.set_note_tags(id()?, &tags()?)?;
                Value::Null
            }
            "tags" => {
                let tags = db.tags_with_usage()?;
                Value::Array(
                    tags.into_iter()
                        .map(|t| {
                            json!({
                                "id": t.id, "name": t.name,
                                "color": t.color, "note_count": t.note_count,
                            })
                        })
                        .collect(),
                )
            }
            "createTag" => {
                if !db.ensure_tag(name()?, color()?)? {
                    return Err(format!("标签 {} 已存在", name()?).into());
                }
                Value::Null
            }
            "renameTag" => {
                let to = nonempty(&body["to"], "新标签名")?;
                if name()? != to {
                    db.rename_tag(name()?, to)?;
                }
                Value::Null
            }
            "colorTag" => {
                db.set_tag_color(name()?, color()?)?;
                Value::Null
            }
            "deleteTag" => {
                db.delete_tag(name()?)?;
                Value::Null
            }
            "todos" => {
                let from: Date = field("from")?.parse()?;
                let to: Date = field("to")?.parse()?;
                if from > to {
                    return Err("查询开始日期不能晚于结束日期".into());
                }
                Value::Array(db.todos_between(from, to)?.iter().map(todo_json).collect())
            }
            "saveTodo" => {
                let now = Timestamp::now();
                let mut todo = Todo {
                    id: id()?,
                    content: nonempty(&body["content"], "待办内容")?.to_string(),
                    date: field("date")?.parse()?,
                    done: body["done"].as_bool().ok_or("待办状态必须为布尔值")?,
                    interval: interval(&body["start"], &body["end"])?,
                    created_at: now,
                    updated_at: now,
                };
                db.upsert_todo(&mut todo)?;
                todo_json(&todo)
            }
            "deleteTodo" => {
                db.delete_todo(id()?)?;
                Value::Null
            }
            _ => return Err(format!("未识别的请求 {route}").into()),
        };
        Ok(result)
    }
}

fn nonempty<'a>(value: &'a Value, title: &str) -> BridgeResult<&'a str> {
    let text = value.as_str().unwrap_or_default().trim();
    if text.is_empty() {
        return Err(format!("{title}不能为空").into());
    }
    Ok(text)
}

fn note_json(n: &Note) -> Value {
    json!({
        "id":n.id, "title":n.title, "content":n.content, "tags":n.tags,
        "created_at":n.created_at.to_string(), "updated_at":n.updated_at.to_string(),
    })
}

fn todo_json(t: &Todo) -> Value {
    let clock = |time: Time| format!("{:02}:{:02}", time.hour(), time.minute());
    json!({
        "id":t.id, "content":t.content, "date":t.date.to_string(), "done":t.done,
        "start":t.interval.map(|(start,_)| clock(start)),
        "end":t.interval.map(|(_,end)| clock(end)),
    })
}

fn interval(start: &Value, end: &Value) -> BridgeResult<Option<(Time, Time)>> {
    if start.is_null() && end.is_null() {
        return Ok(None);
    }
    let parse = |value: &Value| -> BridgeResult<Time> {
        let t = value.as_str().ok_or("请同时填写开始和结束时间")?;
        if t.len() != 5 || t.as_bytes()[2] != b':' {
            return Err("时间请使用 HH:MM 格式".into());
        }
        Ok(t.parse()?)
    };
    let (start, end) = (parse(start)?, parse(end)?);
    if start >= end {
        return Err("结束时间必须晚于开始时间".into());
    }
    Ok(Some((start, end)))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
