//! Keep arbitrary Markdown references out of filesystem operations.
//! fragmenta-core remains the sole owner of image hashing and Markdown export.
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use fragmenta_core::{db::Db, export::export_notes, media::Images, model::NoteFilter};
use serde_json::{Value, json};

use crate::session::BridgeResult;

pub fn import(dir: &Path, mime: &str, encoded: &str) -> BridgeResult<Value> {
    let ext = match mime.to_ascii_lowercase().as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/webp" => "webp",
        _ => return Err("不支持的图片格式".into()),
    };
    let data = STANDARD.decode(encoded)?;
    if data.is_empty() {
        return Err("图片为空".into());
    }
    let gallery = dir.join("imgs");
    reject_link(&gallery)?;
    Ok(json!(Images::new(gallery).import(&data, ext)?))
}

/// No filesystem privileges are required on the TSX side. Only return raster
/// image data within this gallery, never the local path or arbitrary bytes.
pub fn image_data(dir: &Path, src: &str) -> Option<String> {
    let path = gallery_file(dir, src).ok()?;
    if !path.is_file() {
        return None;
    }
    let data = fs::read(path).ok()?;
    let mime = match data.as_slice() {
        bytes if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => "png",
        [0xff, 0xd8, 0xff, ..] => "jpeg",
        bytes if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") => "gif",
        [b'B', b'M', ..] => "bmp",
        bytes if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") => "webp",
        _ => return None,
    };
    Some(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(data)
    ))
}

fn reject_link(path: &Path) -> BridgeResult<()> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(value) => value,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err("图库路径不能包含目录联接".into());
        }
    }
    if metadata.is_symlink() {
        return Err("图库路径不能包含符号链接".into());
    }
    Ok(())
}

fn device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|n| {
            matches!(
                n,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

fn gallery_file(dir: &Path, reference: &str) -> BridgeResult<PathBuf> {
    let tail = reference.strip_prefix("imgs/").ok_or("无效图库引用")?;
    let mut path = dir.join("imgs");
    reject_link(&path)?;
    for part in tail.split('/') {
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.contains(['\\', ':', '<', '>', '|', '"', '*', '?'])
            || part.chars().any(char::is_control)
            || device(part)
        {
            return Err(format!("图库引用不安全，无法导出 {reference}").into());
        }
        path.push(part);
        reject_link(&path)?;
    }
    Ok(path)
}

fn check_references(dir: &Path, text: &str) -> BridgeResult<()> {
    // Match the exact link syntax consumed by fragmenta_core::export.
    for (i, _) in text.match_indices("](imgs/") {
        let token = text[i + 2..]
            .split(|c: char| c == ')' || c.is_whitespace())
            .next()
            .unwrap_or_default();
        gallery_file(dir, token)?;
    }
    Ok(())
}

// Prepare distinct titles for Windows volumes, including case-only differences
// and names which collide after fragmenta-core sanitizes a file name.
fn distinct_name(title: &str, id: i64, used: &mut HashSet<String>) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut base = cleaned
        .trim_matches([' ', '.'])
        .chars()
        .take(100)
        .collect::<String>();
    if base.is_empty() {
        base.push_str("未命名");
    }
    if device(&base) {
        base.insert(0, '_');
    }
    base = base
        .chars()
        .take(100)
        .collect::<String>()
        .trim_end_matches([' ', '.'])
        .to_owned();
    let mut candidate = base.clone();
    let mut attempt = 1;
    while !used.insert(candidate.to_lowercase()) {
        let suffix = if attempt == 1 {
            format!("-{id}")
        } else {
            format!("-{id}-{attempt}")
        };
        candidate = base.chars().take(100 - suffix.len()).collect::<String>() + &suffix;
        attempt += 1;
    }
    candidate
}

pub fn export(db: &Db, dir: &Path, parent: &str) -> BridgeResult<Value> {
    let mut notes = db.notes(&NoteFilter::default())?;
    let mut names = HashSet::new();
    for note in &mut notes {
        check_references(dir, &note.content)?;
        note.title = distinct_name(&note.title, note.id, &mut names);
    }
    let mut output = PathBuf::from(parent);
    if !output.is_absolute() {
        return Err("请选择导出目录".into());
    }
    fs::create_dir_all(&output)?;
    if fs::read_dir(&output)?.next().is_some() {
        output.push(format!(
            "Fragmenta-{}",
            jiff::Timestamp::now().as_millisecond()
        ));
        fs::create_dir(&output)?;
    }
    let report = export_notes(&notes, &output, &Images::new(dir.join("imgs")))?;
    Ok(json!({
        "notes": report.notes, "assets": report.assets,
        "failures": report.failures.len(), "path": output,
    }))
}
