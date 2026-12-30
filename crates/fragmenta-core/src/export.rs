//! 导出笔记为 `.md` 文件：每篇一个文件，文件名取标题（非法字符替换、空标题回退、
//! 重名追加 id）；整批共用一个 `assets/`，仅拷入被正文引用的图库图片，绝对路径引用
//! 原样保留。只导出不导入。

use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::Path,
};

use crate::media::{Images, gallery_path, is_device, is_link};
use crate::model::Note;

/// export 层错误（批次级失败：输出目录无法建立等）。
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ExportError>;

/// 导出失败项（单项失败只记录，不中断批次）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportFailure {
    /// 笔记 `.md` 写出失败。
    Note {
        id: i64,
        title: String,
        error: String,
    },
    /// 被引用的图库图片拷贝失败（源缺失或 IO 错误）。
    Asset { reference: String, error: String },
}

/// 导出结果报告。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// 成功写出的笔记 `.md` 数。
    pub notes: usize,
    /// 成功拷入 `assets/` 的图片数（按图库引用去重）。
    pub assets: usize,
    /// 失败项明细。
    pub failures: Vec<ExportFailure>,
}

/// 导出一批笔记到 `out_dir`（目录不存在时自动创建）。
///
/// 批次级目录失败返回 `Err`；单篇写出 / 单图拷贝失败记入报告，不中断批次。
pub fn export_notes(notes: &[Note], out_dir: &Path, images: &Images) -> Result<ExportReport> {
    let assets_dir = out_dir.join("assets");
    fs::create_dir_all(out_dir)?;
    ensure_folder(&assets_dir)?;

    let mut report = ExportReport::default();

    // 改写各篇正文并收集被引用的图库图片（整个批次去重，同名只拷一份）
    let mut contents = Vec::with_capacity(notes.len());
    let mut gallery_refs: Vec<String> = Vec::new();
    let mut seen_refs: HashSet<String> = HashSet::new();
    for note in notes {
        let (text, refs) = rewrite_content(&note.content);
        contents.push(text);
        for r in refs {
            if seen_refs.insert(r.clone()) {
                gallery_refs.push(r);
            }
        }
    }

    // 仅被引用的图库图片拷入 assets/（保持图库内相对结构）
    for r in &gallery_refs {
        match copy_image(images, &assets_dir, r) {
            Ok(_) => report.assets += 1,
            Err(e) => report.failures.push(ExportFailure::Asset {
                reference: r.clone(),
                error: e.to_string(),
            }),
        }
    }

    // 每篇笔记一个 .md
    let mut used_names: HashSet<String> = HashSet::new();
    for (note, content) in notes.iter().zip(&contents) {
        let name = note_filename(&note.title, note.id, &mut used_names);
        match fs::File::create_new(out_dir.join(format!("{name}.md")))
            .and_then(|mut file| file.write_all(content.as_bytes()))
        {
            Ok(()) => report.notes += 1,
            Err(e) => report.failures.push(ExportFailure::Note {
                id: note.id,
                title: note.title.clone(),
                error: e.to_string(),
            }),
        }
    }

    Ok(report)
}

fn ensure_folder(path: &Path) -> io::Result<()> {
    match fs::create_dir(path) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(path)?;
            if meta.is_dir() && !is_link(&meta) {
                Ok(())
            } else {
                Err(io::Error::other("图片导出位置不是普通目录"))
            }
        }
        result => result,
    }
}

fn copy_image(images: &Images, assets: &Path, reference: &str) -> io::Result<()> {
    let relative = gallery_path(reference).ok_or_else(|| io::Error::other("无效图库路径"))?;
    let source = images
        .resolve(reference)
        .ok_or_else(|| io::Error::other("无法访问图库文件"))?;
    let mut input = fs::File::open(source)?;
    let mut target = assets.to_owned();
    if let Some((parents, _)) = relative.rsplit_once('/') {
        for name in parents.split('/') {
            target.push(name);
            ensure_folder(&target)?;
        }
    }
    let mut output = fs::File::create_new(assets.join(relative))?;
    io::copy(&mut input, &mut output)?;
    Ok(())
}

/// 改写正文：markdown 链接 / 图片目标中 `imgs/` 前缀的引用改写为 `assets/`，
/// 返回（新正文, 被引用的图库目标全名列表，按出现顺序去重前）。
fn rewrite_content(content: &str) -> (String, Vec<String>) {
    let mut out = String::with_capacity(content.len());
    let mut refs = Vec::new();
    let mut cursor = 0; // 已拷贝到的字节位置
    let mut from = 0; // 下一次搜索的起点
    while let Some(pos) = content[from..].find("](imgs/") {
        let start = from + pos + 2; // 目标（imgs/…）起点
        let rest = &content[start..];
        // markdown 目标不含未转义空白，终止于 ')' 或首个空白
        let end = rest
            .find(|c: char| c == ')' || c.is_whitespace())
            .unwrap_or(rest.len());
        let token = &rest[..end];
        out.push_str(&content[cursor..start]);
        if let Some(path) = gallery_path(token) {
            out.push_str("assets/");
            out.push_str(path);
        } else {
            // 非法路径不改写，批次报告中保留原引用。
            out.push_str(token);
        }
        refs.push(token.to_string());
        cursor = start + end;
        from = cursor;
    }
    out.push_str(&content[cursor..]);
    (out, refs)
}

/// 笔记导出文件名（不含扩展名）：标题规范化 → 空标题回退 → 撞名或 Windows
/// 保留名作转义。候选序列 `{base}` → `{base}-{id}` → `{base}-{id}-2` → …（保证终止）。
fn note_filename(title: &str, id: i64, used: &mut HashSet<String>) -> String {
    let mut base = sanitize_filename(title);
    if base.is_empty() {
        base = "未命名".to_string();
    }
    if is_device(&base) {
        base.insert(0, '_');
    }
    // 超长截断：最坏情形（字符全为代理对）100 字符占 200 个 UTF-16 单元，
    // 连同 id 后缀与 .md 仍低于 NTFS 255 单元的分量上限
    if base.chars().count() > 100 {
        base = base.chars().take(100).collect();
    }
    let mut candidate = base.clone();
    let mut seq: u32 = 0;
    while !used.insert(candidate.to_lowercase()) {
        seq += 1;
        candidate = if seq == 1 {
            format!("{base}-{id}")
        } else {
            format!("{base}-{id}-{seq}")
        };
    }
    candidate
}

/// 文件名规范化：Windows 非法字符（`< > : " / \ | ? *` 与控制字符）替换为 `_`，
/// 去除首尾空白与句点（尾部句点 / 空白在 Windows 上非法）。
fn sanitize_filename(title: &str) -> String {
    title
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                '_'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim_matches(|c: char| c == ' ' || c == '.')
        .to_string()
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    fn note(id: i64, title: &str, content: &str) -> Note {
        let now = Timestamp::now();
        Note {
            id,
            title: title.to_owned(),
            content: content.to_owned(),
            tags: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn only_copy_referenced_gallery_files_and_report_unsafe_paths() {
        let root = common::TempDir::new("export-gallery");
        let gallery = root.path().join("imgs");
        let output = root.path().join("export");
        let images = Images::new(gallery.clone());
        let outside = root.path().join("private.png");
        fs::write(&outside, b"private").unwrap();
        fs::create_dir_all(gallery.join("sub")).unwrap();
        fs::write(gallery.join("sub/a.png"), b"ok").unwrap();
        fs::write(gallery.join("unreferenced.png"), b"unused").unwrap();
        assert_eq!(
            images.resolve(&outside.display().to_string()),
            Some(outside.clone())
        );

        let content = format!(
            "![图](imgs/sub/a.png) ![图](imgs/sub/a.png) ![绝对]({}) ![越界](imgs/../private.png) ![空](imgs/)",
            outside.display()
        );
        let report = export_notes(&[note(1, "图片", &content)], &output, &images).unwrap();
        assert_eq!(
            (report.notes, report.assets, report.failures.len()),
            (1, 1, 2)
        );
        assert_eq!(fs::read(output.join("assets/sub/a.png")).unwrap(), b"ok");
        assert!(!output.join("private.png").exists());
        assert!(!output.join("assets/unreferenced.png").exists());
        assert_eq!(
            fs::read_to_string(output.join("图片.md")).unwrap(),
            content.replace("imgs/sub/", "assets/sub/")
        );
    }

    #[test]
    fn windows_names_do_not_overwrite_each_other() {
        let root = common::TempDir::new("export-names");
        let gallery = Images::new(root.path().join("imgs"));
        let notes = [
            note(1, "Note", "第一篇"),
            note(2, "note", "第二篇"),
            note(3, "CON.txt", "第三篇"),
        ];
        let report = export_notes(&notes, root.path(), &gallery).unwrap();
        assert_eq!(report.notes, 3);
        assert!(report.failures.is_empty());
        for (file, contents) in [
            ("Note.md", "第一篇"),
            ("note-2.md", "第二篇"),
            ("_CON.txt.md", "第三篇"),
        ] {
            assert_eq!(
                fs::read_to_string(root.path().join(file)).unwrap(),
                contents
            );
        }
    }
}
