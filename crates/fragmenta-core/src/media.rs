//! 图片图库：内容哈希命名去重与 `imgs/` 引用解析。
//!
//! 图库物理目录由构造注入（应用层传 `{data_dir}/imgs`，随数据目录整体迁移）；
//! 正文中的引用统一为 `imgs/{name}` 逻辑前缀，解析规则与渲染插件同源。

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

/// media 层错误。
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, MediaError>;

/// 图片图库：`imgs/` 平铺于 `data_dir` 内，随数据目录整体迁移。
#[derive(Debug, Clone)]
pub struct Images {
    base: PathBuf,
}

/// Win32 也将 CON.txt 和 COM1.png 视为设备名。
pub(crate) fn is_device(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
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

/// Markdown 使用斜线。逐段验证后，读取图库与写出 assets 使用同一个相对路径。
pub(crate) fn gallery_path(reference: &str) -> Option<&str> {
    let path = reference.strip_prefix("imgs/")?;
    path.split('/')
        .all(|name| {
            !name.is_empty()
                && !name.ends_with(['.', ' '])
                && !name.contains(['\\', ':', '<', '>', '|', '"', '*', '?'])
                && !name.chars().any(char::is_control)
                && !is_device(name)
        })
        .then_some(path)
}

/// 同时拒绝 Windows 目录联接。导出不能通过图库中的链接读取外部文件。
pub(crate) fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    metadata.is_symlink()
}

impl Images {
    pub fn new(base: PathBuf) -> Self {
        Self { base }
    }

    /// 导入图片字节：sha256 内容哈希命名，同名文件已存在则复用；
    /// 返回正文相对引用 `imgs/{hash}.{ext}`。
    ///
    /// 扩展名做规范化（去前导句点、转小写），空扩展落为无扩展名文件。
    pub fn import(&self, bytes: &[u8], ext: &str) -> Result<String> {
        let hex: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        if !ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "无效图片扩展名").into());
        }
        let name = if ext.is_empty() {
            hex
        } else {
            format!("{hex}.{ext}")
        };
        let reference = format!("imgs/{name}");
        let path = self
            .resolve(&reference)
            .ok_or_else(|| io::Error::other("无法访问图库文件"))?;
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, bytes)?;
        }
        Ok(reference)
    }

    /// 解析正文引用为可加载路径（与渲染插件语义一致）：
    ///
    /// - `imgs/文件名` → 图库目录下的路径
    /// - 本机绝对路径 → 仅供预览
    /// - 其余（越界相对路径 / 协议 URL 等）→ `None`
    ///
    /// 缺失文件仍返回路径，由调用方回退处理。
    pub fn resolve(&self, ref_path: &str) -> Option<PathBuf> {
        if let Some(rest) = gallery_path(ref_path) {
            let mut path = PathBuf::new();
            for element in
                std::iter::once(self.base.as_path()).chain(rest.split('/').map(Path::new))
            {
                path.push(element);
                match fs::symlink_metadata(&path) {
                    Ok(meta) if !is_link(&meta) => {}
                    Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                    _ => return None,
                }
            }
            Some(path)
        } else if Path::new(ref_path).is_absolute()
            && !ref_path.starts_with('\\')
            && !ref_path.starts_with("//")
        {
            Some(PathBuf::from(ref_path))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_paths_cannot_escape_their_root() {
        let base = PathBuf::from("test-images");
        let images = Images::new(base.clone());
        assert_eq!(
            images.resolve("imgs/相册/照片.png"),
            Some(base.join("相册/照片.png"))
        );
        for bad in [
            "imgs/",
            "imgs//x",
            "imgs/../x",
            "imgs/./x",
            "imgs/a/../../x",
            "imgs/C:/x",
            "imgs/x:stream",
            "imgs/CON.png",
            "imgs/a/.. /x",
            r"imgs/..\x",
            r"imgs/\\server\x",
            r"\\server\share\file",
            "https://example.org/x",
        ] {
            assert_eq!(images.resolve(bad), None, "{bad}");
        }
        assert!(images.import(b"abc", "../bad").is_err());
    }
}
