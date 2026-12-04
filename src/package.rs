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
    Ok((version, files))
}
