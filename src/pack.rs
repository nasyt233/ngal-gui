//! 项目打包：把 `assets/` 打成 `.ngal`（加密）或标准 `.zip`。
//!
//! 编辑器的「打包」按钮和命令行 `ngal-gui build` 共用这份逻辑。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// 收集 assets 下的所有文件，`name` 是写进压缩包的路径。
fn collect(dir: &Path, prefix: &str, out: &mut Vec<(PathBuf, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<_> = entries.flatten().collect();
    items.sort_by_key(|entry| entry.file_name());
    for entry in items {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let zip_name = format!("{prefix}/{name}");
        if path.is_dir() {
            collect(&path, &zip_name, out);
        } else if path.is_file() {
            out.push((path, zip_name));
        }
    }
}

/// 打包项目，返回生成的文件大小。`encrypted=false` 时是普通 zip。
pub fn pack(base: &Path, output: &Path, encrypted: bool) -> Result<u64, String> {
    let assets = base.join("assets");
    if !assets.is_dir() {
        return Err(format!("找不到 assets 目录：{}", assets.display()));
    }
    let mut files = Vec::new();
    collect(&assets, "assets", &mut files);
    if files.is_empty() {
        return Err("assets 目录里没有文件".into());
    }

    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (path, name) in &files {
        zip.start_file(name.clone(), options)
            .map_err(|error| format!("写入压缩包失败：{error}"))?;
        let bytes =
            fs::read(path).map_err(|error| format!("读取 {} 失败：{error}", path.display()))?;
        zip.write_all(&bytes)
            .map_err(|error| format!("写入压缩包失败：{error}"))?;
    }
    let data = zip
        .finish()
        .map_err(|error| format!("完成压缩失败：{error}"))?
        .into_inner();

    if let Some(parent) = output.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut file =
        fs::File::create(output).map_err(|error| format!("创建 {} 失败：{error}", output.display()))?;
    if encrypted {
        let encrypted = crate::crypto::encrypt(&data)?;
        file.write_all(crate::crypto::MAGIC)
            .map_err(|error| format!("写入 {} 失败：{error}", output.display()))?;
        file.write_all(&crate::crypto::FORMAT_VERSION.to_le_bytes())
            .map_err(|error| format!("写入 {} 失败：{error}", output.display()))?;
        file.write_all(&encrypted)
            .map_err(|error| format!("写入 {} 失败：{error}", output.display()))?;
    } else {
        file.write_all(&data)
            .map_err(|error| format!("写入 {} 失败：{error}", output.display()))?;
    }
    drop(file);
    Ok(fs::metadata(output).map(|meta| meta.len()).unwrap_or(0))
}

/// 默认输出文件名：标题.ngal / 标题.zip。
pub fn default_output(base: &Path, title: &str, encrypted: bool) -> PathBuf {
    let cleaned: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let name = cleaned.trim();
    let name = if name.is_empty() { "game" } else { name };
    let ext = if encrypted { "ngal" } else { "zip" };
    base.join(format!("{name}.{ext}"))
}
