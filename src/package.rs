use crate::crypto;
use std::{collections::HashMap, fs, io::Read, path::Path};

type PackedFiles = HashMap<String, Vec<u8>>;

pub fn try_read_packed(file: &Path) -> Result<(u32, PackedFiles), Box<dyn std::error::Error>> {
    try_read_packed_bytes(&fs::read(file)?)
}

pub fn try_read_packed_bytes(
    bytes: &[u8],
) -> Result<(u32, PackedFiles), Box<dyn std::error::Error>> {
    let (version, zip_data) = if bytes.starts_with(b"PK") {
        (0u32, bytes.to_vec())
    } else if bytes.len() >= 8 && bytes.starts_with(crypto::MAGIC) {
        let version = u32::from_le_bytes(bytes[4..8].try_into()?);
        if !matches!(version, 2 | 3) {
            return Err(format!("不支持的包版本：{version}").into());
        }
        (version, crypto::decrypt(&bytes[8..])?)
    } else {
        return Err("无效的 .ngal 文件".into());
    };
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_data))?;
    let mut files = HashMap::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if entry.is_file() {
            let name = entry.name()?.into_owned();
            let mut buffer = Vec::new();
            entry.read_to_end(&mut buffer)?;
            files.insert(name, buffer);
        }
    }
    Ok((version, strip_common_prefix(files)))
}

/// 兼容“把工程文件夹整个压缩”的包：`标题/assets/game.json`。
/// 若根目录没有 `assets/game.json`，而所有条目都在同一个顶层目录下，则去掉该层前缀。
fn strip_common_prefix(files: PackedFiles) -> PackedFiles {
    if files.contains_key("assets/game.json") {
        return files;
    }
    let Some(first) = files.keys().next() else {
        return files;
    };
    let Some((prefix, _)) = first.split_once('/') else {
        return files;
    };
    let prefix = format!("{prefix}/");
    if !files.keys().all(|name| name.starts_with(&prefix)) {
        return files;
    }
    let start = prefix.len();
    files
        .into_iter()
        .map(|(name, data)| (name[start..].to_string(), data))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str) -> (String, Vec<u8>) {
        (path.to_string(), path.as_bytes().to_vec())
    }

    #[test]
    fn nested_project_folder_is_flattened() {
        let files: PackedFiles = [
            entry("我的游戏/assets/game.json"),
            entry("我的游戏/assets/dialog/dialogue.ng"),
        ]
        .into_iter()
        .collect();
        let normalized = strip_common_prefix(files);
        assert!(normalized.contains_key("assets/game.json"));
        assert!(normalized.contains_key("assets/dialog/dialogue.ng"));
    }

    #[test]
    fn root_layout_is_untouched() {
        let files: PackedFiles = [
            entry("assets/game.json"),
            entry("我的游戏/assets/dialog/other.ng"),
        ]
        .into_iter()
        .collect();
        let normalized = strip_common_prefix(files);
        assert!(normalized.contains_key("我的游戏/assets/dialog/other.ng"));
    }

    #[test]
    fn archive_without_assets_is_untouched() {
        let files: PackedFiles = [entry("readme.txt")].into_iter().collect();
        let normalized = strip_common_prefix(files);
        assert!(normalized.contains_key("readme.txt"));
    }
}
