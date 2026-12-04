//! 命令行子命令：new / status / build / info，以及打包模式启动。

use crate::assets;
use crate::config::{GameConfig, GAME_CONFIG_PATH};
use crate::crypto;
use crate::parser::{CommandAction, StoryParser};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn fail(message: impl AsRef<str>) -> ! {
    eprintln!("❌ {}", message.as_ref());
    std::process::exit(1);
}

fn display(path: &Path) -> String {
    path.display().to_string()
}

// ============================================================
// new：创建新项目
// ============================================================
pub fn new_project(dir: PathBuf) {
    let base = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir.clone()
    };

    let game_json = base.join(GAME_CONFIG_PATH);
    if game_json.exists() {
        fail(format!("项目已存在，不覆盖: {}", display(&base)));
    }

    let title = base
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty() && *name != ".")
        .unwrap_or("ngal")
        .to_string();

    for sub in ["dialog", "portraits", "music", "voices", "videos"] {
        if let Err(err) = fs::create_dir_all(base.join("assets").join(sub)) {
            fail(format!("创建 assets/{sub} 失败: {err}"));
        }
    }
    if let Err(err) = fs::create_dir_all(base.join("save")) {
        fail(format!("创建 save 目录失败: {err}"));
    }

    let config = crate::defaults::default_game_json(&title);
    if let Err(err) = fs::write(&game_json, config) {
        fail(format!("写入 assets/game.json 失败: {err}"));
    }
    let story = crate::defaults::default_story(&title);
    if let Err(err) = fs::write(base.join("assets/dialog/dialogue.ng"), story) {
        fail(format!("写入示例剧情失败: {err}"));
    }

    println!("✅ 项目创建成功: {}", display(&base));
    println!("   标题: {title}");
    println!(
        "   运行: ngal-gui {}",
        if base == PathBuf::from(".") {
            ".".to_string()
        } else {
            display(&base)
        }
    );
    println!("   检查: ngal-gui status {}", display(&base));
    println!("   打包: ngal-gui build {}", display(&base));
}

// ============================================================
// status：检查缺失资源
// ============================================================
#[derive(Default)]
struct StatusReport {
    title: String,
    version: String,
    images: usize,
    music: usize,
    voices: usize,
    videos: usize,
    stories: usize,
    lines: usize,
    words: usize,
    total_bytes: u64,
    missing_images: Vec<String>,
    missing_music: Vec<String>,
    missing_voices: Vec<String>,
    missing_videos: Vec<String>,
    missing_stories: Vec<String>,
    missing_labels: Vec<String>,
}

pub fn show_status(dir: PathBuf, json: bool) {
    let base = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir
    };

    let game_json = base.join(GAME_CONFIG_PATH);
    if !game_json.exists() {
        fail(format!(
            "目录中没有游戏文件: {}（缺少 assets/game.json）\n输入 ngal-gui new <目录> 创建项目",
            display(&base)
        ));
    }

    assets::set_filesystem();

    let config = GameConfig::load_or_default(&display(&game_json));
    let mut report = StatusReport {
        title: config.title.clone(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        ..Default::default()
    };

    let portraits = base.join("assets/portraits");
    let music = base.join("assets/music");
    let voices = base.join("assets/voices");
    let videos = base.join("assets/videos");
    let dialog = base.join("assets/dialog");

    for (dir_path, kind) in [
        (&portraits, "image"),
        (&music, "music"),
        (&voices, "voice"),
        (&videos, "video"),
        (&dialog, "story"),
    ] {
        let (count, bytes) = count_files(dir_path);
        report.total_bytes += bytes;
        match kind {
            "image" => report.images += count,
            "music" => report.music += count,
            "voice" => report.voices += count,
            "video" => report.videos += count,
            _ => report.stories += count,
        }
    }

    // 解析所有剧情文件，检查引用
    let story_files = collect_story_files(&dialog);
    let mut parsed: HashMap<String, StoryParser> = HashMap::new();
    for file in &story_files {
        let path = display(file);
        if let Ok(content) = fs::read_to_string(file) {
            report.lines += content.lines().count();
            report.words += content.chars().filter(|c| !c.is_whitespace()).count();
        }
        parsed.insert(path, StoryParser::load_from_file(&display(file)));
    }

    for (file, parser) in &parsed {
        let file_name = Path::new(file)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| file.clone());

        for node in &parser.nodes {
            if let Some(bg) = &node.bg_path {
                if !bg.is_empty() {
                    let _ = &file_name;
                    check(&base, bg, &mut report.missing_images, "图片");
                }
            }
            if let Some(action) = &node.command_action {
                match action {
                    CommandAction::Portrait {
                        image: Some(image), ..
                    } => {
                        let _ = &file_name;
                        check(&base, &image.path, &mut report.missing_images, "图片");
                    }
                    CommandAction::Head(Some(image)) => {
                        let _ = &file_name;
                        check(&base, &image.path, &mut report.missing_images, "图片");
                    }
                    CommandAction::Video { path } if !path.is_empty() => {
                        let p = resolve_video_path(&base, path);
                        check_path(&p, &mut report.missing_videos, "视频");
                    }
                    CommandAction::Load {
                        file: Some(target), ..
                    } => {
                        let p = base.join(target);
                        check_path(&p, &mut report.missing_stories, "剧情");
                    }
                    _ => {}
                }
            }
            if let Some(music) = &node.music_path {
                if !music.is_empty() {
                    let _ = &file_name;
                    check(&base, music, &mut report.missing_music, "音乐");
                }
            }
            if let Some(voice) = &node.voice_path {
                if !voice.is_empty() {
                    let _ = &file_name;
                    check(&base, voice, &mut report.missing_voices, "语音");
                }
            }
        }
    }

    // 检查 load 目标标签是否存在
    for (file, parser) in &parsed {
        let file_name = Path::new(file)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| file.clone());
        for node in &parser.nodes {
            if let Some(CommandAction::Load {
                file: Some(target),
                target_label,
            }) = &node.command_action
            {
                if target_label.is_empty() {
                    continue;
                }
                if let Some(target_parser) = parsed.get(&display(&base.join(target))) {
                    if !target_parser.label_map.contains_key(target_label) {
                        let text = format!(
                            "{file_name} → {}: 标签 [{target_label}] 不存在",
                            display(&base.join(target))
                        );
                        if !report.missing_labels.contains(&text) {
                            report.missing_labels.push(text);
                        }
                    }
                }
            }
        }
    }

    if json {
        print_status_json(&report);
    } else {
        print_status_text(&report);
    }
}

fn check(base: &Path, rel: &str, out: &mut Vec<String>, kind: &str) {
    let path = if Path::new(rel).is_absolute() {
        PathBuf::from(rel)
    } else {
        base.join(rel)
    };
    check_path(&path, out, kind);
}

fn check_path(path: &Path, out: &mut Vec<String>, kind: &str) {
    if path.is_dir() || path.exists() {
        return;
    }
    let text = format!("{kind}文件缺失: {}", path.display());
    if !out.contains(&text) {
        out.push(text);
    }
}

fn resolve_video_path(base: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else if path.starts_with("assets/") {
        base.join(path)
    } else {
        base.join("assets/videos").join(path)
    }
}

fn count_files(dir: &Path) -> (usize, u64) {
    let mut count = 0;
    let mut bytes = 0;
    fn walk(dir: &Path, count: &mut usize, bytes: &mut u64) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                walk(&path, count, bytes);
            } else if path.is_file() {
                *count += 1;
                if let Ok(meta) = entry.metadata() {
                    *bytes += meta.len();
                }
            }
        }
    }
    walk(dir, &mut count, &mut bytes);
    (count, bytes)
}

fn collect_story_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut items: Vec<_> = entries.flatten().collect();
        items.sort_by_key(|entry| entry.file_name());
        for entry in items {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path
                .extension()
                .is_some_and(|ext| ext == "ng" || ext == "txt")
            {
                out.push(path);
            }
        }
    }
    walk(dir, &mut files);
    files
}

fn print_status_text(report: &StatusReport) {
    println!("项目名: {}", report.title);
    println!("版本号: {}", report.version);
    println!(
        "当前总大小: {:.2} MB",
        report.total_bytes as f64 / 1024.0 / 1024.0
    );
    println!("图片: {:>4} 张", report.images);
    println!("音乐: {:>4} 首", report.music);
    println!("语音: {:>4} 个", report.voices);
    println!("视频: {:>4} 个", report.videos);
    println!("剧情: {:>4} 个", report.stories);
    println!("行数: {:>4} 行", report.lines);
    println!("字数: {:>4} 字", report.words);

    let sections = [
        ("图片", &report.missing_images),
        ("音乐", &report.missing_music),
        ("语音", &report.missing_voices),
        ("视频", &report.missing_videos),
        ("剧情", &report.missing_stories),
        ("标签", &report.missing_labels),
    ];
    if sections.iter().all(|(_, list)| list.is_empty()) {
        println!("\n✅ 未发现缺失资源");
        return;
    }

    println!("\n缺失内容");
    for (title, list) in sections {
        if list.is_empty() {
            continue;
        }
        println!("\n{title}");
        for message in list {
            println!("  {message}");
        }
    }
}

fn print_status_json(report: &StatusReport) {
    let json = serde_json::json!({
        "title": report.title,
        "version": report.version,
        "bytes": report.total_bytes,
        "images": report.images,
        "music": report.music,
        "voices": report.voices,
        "videos": report.videos,
        "stories": report.stories,
        "lines": report.lines,
        "words": report.words,
        "missing": {
            "images": report.missing_images,
            "music": report.missing_music,
            "voices": report.missing_voices,
            "videos": report.missing_videos,
            "stories": report.missing_stories,
            "labels": report.missing_labels,
        }
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&json).unwrap_or_else(|_| "{}".to_string())
    );
}

// ============================================================
// build：打包为 .ngal
// ============================================================
pub fn build_project(dir: PathBuf, output: Option<PathBuf>, plain: bool) {
    let base = if dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        dir
    };
    let base = base.canonicalize().unwrap_or(base);

    let assets_dir = base.join("assets");
    if !assets_dir.exists() {
        fail(format!("找不到 assets 目录: {}", display(&assets_dir)));
    }

    let config = GameConfig::load_or_default(&display(&base.join(GAME_CONFIG_PATH)));
    let default_name = sanitize_filename(&config.title);

    let output_path = match output {
        Some(path) => {
            if path.extension().is_none() {
                path.with_extension("ngal")
            } else {
                path
            }
        }
        None => PathBuf::from(format!("{default_name}.ngal")),
    };

    println!("📦 正在收集文件...");
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    collect_assets(&assets_dir, "assets", &mut files);
    if files.is_empty() {
        fail("assets 目录为空");
    }
    let total_bytes: u64 = files
        .iter()
        .filter_map(|(path, _)| fs::metadata(path).ok())
        .map(|meta| meta.len())
        .sum();
    println!(
        "   共 {} 个文件，{:.2} MB",
        files.len(),
        total_bytes as f64 / 1024.0 / 1024.0
    );

    println!("🗜️  正在压缩...");
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let total = files.len();
    let mut last_percent = usize::MAX;
    for (index, (source, name)) in files.iter().enumerate() {
        if let Err(err) = zip.start_file(name.clone(), options) {
            fail(format!("写入压缩包失败: {err}"));
        }
        let mut file = fs::File::open(source).unwrap_or_else(|err| {
            fail(format!("读取 {} 失败: {err}", source.display()));
        });
        let mut buffer = Vec::new();
        if let Err(err) = file.read_to_end(&mut buffer) {
            fail(format!("读取 {} 失败: {err}", source.display()));
        }
        if let Err(err) = zip.write_all(&buffer) {
            fail(format!("写入压缩包失败: {err}"));
        }

        let percent = (index + 1) * 100 / total;
        if percent != last_percent {
            last_percent = percent;
            let filled = 30 * (index + 1) / total;
            let bar = format!("{}{}", "█".repeat(filled), "░".repeat(30 - filled));
            print!("\r   [{bar}] {percent:>3}%  ({}/{total})", index + 1);
            let _ = std::io::stdout().flush();
        }
    }
    println!();

    let cursor = match zip.finish() {
        Ok(cursor) => cursor,
        Err(err) => fail(format!("完成压缩失败: {err}")),
    };
    let zip_data = cursor.into_inner();

    let mut file = match fs::File::create(&output_path) {
        Ok(file) => file,
        Err(err) => fail(format!("创建 {} 失败: {err}", output_path.display())),
    };
    if plain {
        // 不加密时直接写标准 zip，任何解压工具都能打开。
        if let Err(err) = file.write_all(&zip_data) {
            fail(format!("写入 {} 失败: {err}", output_path.display()));
        }
    } else {
        println!("🔒 正在加密...");
        let encrypted = match crypto::encrypt(&zip_data) {
            Ok(data) => data,
            Err(err) => fail(err),
        };
        let _ = file.write_all(crypto::MAGIC);
        let _ = file.write_all(&crypto::FORMAT_VERSION.to_le_bytes());
        if let Err(err) = file.write_all(&encrypted) {
            fail(format!("写入 {} 失败: {err}", output_path.display()));
        }
    }
    drop(file);

    let size = fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0);
    println!("✅ 打包完成: {}", display(&output_path));
    println!("   大小: {:.2} MB", size as f64 / 1024.0 / 1024.0);
    println!(
        "   压缩率: {:.1}%",
        if total_bytes > 0 {
            size as f64 / total_bytes as f64 * 100.0
        } else {
            100.0
        }
    );
}

fn collect_assets(dir: &Path, prefix: &str, out: &mut Vec<(PathBuf, String)>) {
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
            collect_assets(&path, &zip_name, out);
        } else if path.is_file() {
            out.push((path, zip_name));
        }
    }
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().to_string();
    if trimmed.is_empty() {
        "game".to_string()
    } else {
        trimmed
    }
}

// ============================================================
// info：查看 .ngal 信息
// ============================================================
pub fn show_info(file: PathBuf) {
    let (version, files) = read_packed(&file);
    let mut game_json = None;
    let mut total: u64 = 0;
    let mut dirs: HashSet<String> = HashSet::new();
    for (name, data) in &files {
        total += data.len() as u64;
        if name == GAME_CONFIG_PATH {
            game_json = String::from_utf8(data.clone()).ok();
        }
        if let Some((dir, _)) = name.split_once('/') {
            dirs.insert(dir.to_string());
        }
    }
    println!("文件: {}", display(&file));
    println!(
        "格式: {}",
        if version == 0 {
            "明文 zip（可直接解压）"
        } else {
            "加密包"
        }
    );
    println!("格式版本: {version}");
    println!("文件数: {}", files.len());
    println!("解压后大小: {:.2} MB", total as f64 / 1024.0 / 1024.0);
    if let Some(content) = game_json {
        if let Ok(config) = serde_json::from_str::<GameConfig>(&content) {
            println!("标题: {}", config.title);
            println!("入口: assets/dialog/{}", config.index);
        }
    }
    let mut dirs: Vec<String> = dirs.into_iter().collect();
    dirs.sort();
    println!("目录: {}", dirs.join(", "));
}

// ============================================================
// 打包运行
// ============================================================
pub fn read_packed(file: &Path) -> (u32, HashMap<String, Vec<u8>>) {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(err) => fail(format!("读取 {} 失败: {err}", file.display())),
    };
    let (version, zip_data) = if bytes.len() >= 2 && &bytes[..2] == b"PK" {
        // --plain 打出的包就是普通 zip，可直接解压。
        (0u32, bytes)
    } else if bytes.len() >= 8 && &bytes[..4] == crypto::MAGIC {
        let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        let payload = &bytes[8..];
        let zip_data = match crypto::decrypt(payload) {
            Ok(data) => data,
            Err(err) => fail(format!("解密失败: {err}")),
        };
        (version, zip_data)
    } else {
        fail(format!(
            "不是有效的 .ngal 文件（既不是 zip 也不是加密包）: {}",
            file.display()
        ));
    };

    let mut archive = match zip::ZipArchive::new(std::io::Cursor::new(zip_data)) {
        Ok(archive) => archive,
        Err(err) => fail(format!("解析压缩包失败: {err}")),
    };
    let mut files = HashMap::new();
    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(entry) => entry,
            Err(err) => fail(format!("读取压缩包条目失败: {err}")),
        };
        if entry.is_file() {
            let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
            let mut buffer = Vec::new();
            if let Err(err) = entry.read_to_end(&mut buffer) {
                fail(format!("读取 {name} 失败: {err}"));
            }
            files.insert(name, buffer);
        }
    }
    (version, files)
}

/// 加载 `.ngal` 到内存并切换工作目录，返回是否需要清理缓存。
pub fn prepare_packed(file: &Path, debug: bool) -> bool {
    let (version, files) = read_packed(file);
    if debug {
        println!("=====================================");
        println!("运行模式: 内存 + 免解压");
        println!("格式版本: {version}");
        println!("资源数量: {}", files.len());
        println!(
            "工作目录: {}",
            display(file.parent().unwrap_or(Path::new(".")))
        );
        println!("=====================================");
    }

    if let Some(parent) = file.parent() {
        let parent = if parent.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            parent.to_path_buf()
        };
        if let Err(err) = std::env::set_current_dir(&parent) {
            fail(format!("切换工作目录失败: {err}"));
        }
    }
    assets::set_memory(files);
    let _ = fs::create_dir_all("save");
    true
}

/// 普通模式启动前的目录定位。
pub fn prepare_project(target: &Path) {
    if !target.exists() {
        fail(format!("目录不存在: {}", target.display()));
    }
    let dir = if target == Path::new(".") {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    } else {
        target.to_path_buf()
    };
    assets::set_filesystem();
    if target != Path::new(".") {
        if let Err(err) = std::env::set_current_dir(&dir) {
            fail(format!("切换工作目录失败: {err}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ngal-gui-test-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("assets/dialog")).unwrap();
        fs::write(
            dir.join("assets/game.json"),
            r#"{"title":"Packed Test","logo":"logo.png","background":"bg.png","bgm":"bg.mp3","index":"dialogue.ng","menu_layout":1,"splash_screens":[]}"#,
        )
        .unwrap();
        fs::write(
            dir.join("assets/dialog/dialogue.ng"),
            "[welcome]\n系统:打包测试\nend\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn build_then_read_packed_roundtrip() {
        let dir = temp_project("roundtrip");
        let output = dir.join("out.ngal");
        build_project(dir.clone(), Some(output.clone()), false);

        let (version, files) = read_packed(&output);
        assert_eq!(version, crate::crypto::FORMAT_VERSION);
        assert!(files.contains_key("assets/game.json"));
        assert!(files.contains_key("assets/dialog/dialogue.ng"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plain_pack_uses_version_zero_and_skips_encryption() {
        let dir = temp_project("plain");
        let output = dir.join("plain.ngal");
        build_project(dir.clone(), Some(output.clone()), true);

        let bytes = fs::read(&output).unwrap();
        // 明文包必须就是标准 zip，任何解压工具都能直接打开。
        assert_eq!(&bytes[..2], b"PK");
        assert!(bytes.len() > 4);

        let (version, files) = read_packed(&output);
        assert_eq!(version, 0);
        assert!(!files.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
