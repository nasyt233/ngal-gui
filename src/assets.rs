//! 资源读取抽象：普通目录模式直接读文件，打包模式从内存读取，
//! 这样 `.ngal` 免解压也能运行。

use std::collections::HashMap;
use std::path::Path;
#[cfg(not(target_os = "android"))]
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};

pub struct MemoryAssets {
    pub files: HashMap<String, Vec<u8>>,
}

pub enum ResourceSource {
    /// 直接读取工作目录下的 assets/（桌面目录模式与 Android 外部目录模式）。
    FileSystem,
    Memory(Arc<MemoryAssets>),
}

static SOURCE: OnceLock<RwLock<Option<ResourceSource>>> = OnceLock::new();

fn source_lock() -> &'static RwLock<Option<ResourceSource>> {
    SOURCE.get_or_init(|| RwLock::new(None))
}

pub fn set_filesystem() {
    *source_lock().write().unwrap() = Some(ResourceSource::FileSystem);
}

pub fn set_memory(files: HashMap<String, Vec<u8>>) {
    *source_lock().write().unwrap() =
        Some(ResourceSource::Memory(Arc::new(MemoryAssets { files })));
}

pub fn is_memory() -> bool {
    matches!(
        source_lock().read().unwrap().as_ref(),
        Some(ResourceSource::Memory(_))
    )
}

pub fn read_text(path: &str) -> Option<String> {
    let guard = source_lock().read().unwrap();
    match guard.as_ref()? {
        ResourceSource::FileSystem => std::fs::read_to_string(path).ok(),
        ResourceSource::Memory(memory) => memory
            .files
            .get(path)
            .and_then(|bytes| String::from_utf8(bytes.clone()).ok()),
    }
}

pub fn read_bytes(path: &str) -> Option<Vec<u8>> {
    let guard = source_lock().read().unwrap();
    match guard.as_ref()? {
        ResourceSource::FileSystem => std::fs::read(path).ok(),
        ResourceSource::Memory(memory) => memory.files.get(path).cloned(),
    }
}

/// 列出目录下的直接子文件（资源路径）。目录模式读文件系统，打包模式读内存条目。
pub fn list(dir: &str) -> Vec<String> {
    let prefix = format!("{dir}/");
    let guard = source_lock().read().unwrap();
    match guard.as_ref() {
        Some(ResourceSource::Memory(memory)) => memory
            .files
            .keys()
            .filter(|name| {
                name.starts_with(&prefix) && !name[prefix.len()..].contains('/')
            })
            .cloned()
            .collect(),
        _ => {
            let mut files = Vec::new();
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    if !entry.path().is_file() {
                        continue;
                    }
                    if let Some(name) = entry.file_name().to_str() {
                        files.push(format!("{prefix}{name}"));
                    }
                }
            }
            files.sort();
            files
        }
    }
}

pub fn exists(path: &str) -> bool {
    let guard = source_lock().read().unwrap();
    match guard.as_ref() {
        Some(ResourceSource::FileSystem) => Path::new(path).exists(),
        Some(ResourceSource::Memory(memory)) => memory.files.contains_key(path),
        None => Path::new(path).exists(),
    }
}

/// 将资源落盘为临时文件（视频需要真实的文件路径交给 ffmpeg）。
#[cfg(not(target_os = "android"))]
pub fn materialize(path: &str) -> Option<PathBuf> {
    let guard = source_lock().read().unwrap();
    match guard.as_ref()? {
        ResourceSource::FileSystem => {
            let p = Path::new(path);
            p.exists().then(|| p.to_path_buf())
        }
        ResourceSource::Memory(memory) => {
            let data = memory.files.get(path)?;
            let temp_root = std::env::temp_dir().join("ngal-gui-cache");
            let _ = std::fs::create_dir_all(&temp_root);
            let temp_path = temp_root.join(path.replace('/', "_"));
            if !temp_path.exists() {
                let _ = std::fs::write(&temp_path, data);
            }
            Some(temp_path)
        }
    }
}

#[cfg(not(target_os = "android"))]
pub fn cleanup_cache() {
    let should_clean = is_memory();
    if should_clean {
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("ngal-gui-cache"));
    }
}
