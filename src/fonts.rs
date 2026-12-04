//! 字体加载：优先使用游戏自带字体（assets/font），其次系统 CJK 字体。

use eframe::egui::{self, Context, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

pub const FONT_DIR: &str = "assets/font";

/// 列出 assets/font 下可用的字体文件（返回完整资源路径）。
pub fn available_fonts() -> Vec<String> {
    let mut fonts: Vec<String> = crate::assets::list(FONT_DIR)
        .into_iter()
        .filter(|path| is_font_file(path))
        .collect();
    fonts.sort();
    fonts
}

/// 字体文件名（用于显示）。
pub fn font_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_font_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".ttf") || lower.ends_with(".otf") || lower.ends_with(".ttc")
}

/// 简单的字体文件头校验，避免把坏文件塞给 egui 导致崩溃。
fn looks_like_font(bytes: &[u8]) -> bool {
    match bytes {
        [0x00, 0x01, 0x00, 0x00, ..] => true,
        [b'O', b'T', b'T', b'O', ..] => true,
        [b't', b'r', b'u', b'e', ..] => true,
        [b't', b't', b'c', b'f', ..] => true,
        [b'w', b'O', b'F', b'2', ..] => true,
        [b'w', b'O', b'F', b'F', ..] => true,
        _ => false,
    }
}

fn install(ctx: &Context, bytes: &[u8]) -> bool {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "game".to_owned(),
        Arc::new(FontData::from_owned(bytes.to_vec())),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "game".to_owned());
    }
    ctx.set_fonts(fonts);
    true
}

/// 尝试加载游戏自带字体。`configured` 可以是文件名，也可以是 `assets/font/x.ttf` 形式。
pub fn load_game_fonts(ctx: &Context, configured: &str) -> Option<String> {
    let mut candidates: Vec<String> = Vec::new();
    let configured = configured.trim();
    if !configured.is_empty() {
        candidates.push(if configured.contains('/') {
            configured.to_string()
        } else {
            format!("{FONT_DIR}/{configured}")
        });
    }
    for path in available_fonts() {
        if !candidates.contains(&path) {
            candidates.push(path);
        }
    }
    for path in candidates {
        let Some(bytes) = crate::assets::read_bytes(&path) else {
            continue;
        };
        if !looks_like_font(&bytes) {
            eprintln!("[字体] 跳过无法识别的字体文件: {path}");
            continue;
        }
        install(ctx, &bytes);
        eprintln!("[字体] 已加载游戏字体: {path}");
        return Some(path);
    }
    None
}

/// 按“游戏配置 → 设置里的选择 → 系统字体”的顺序加载，返回当前字体说明。
pub fn load_fonts(ctx: &Context, configured: &str, choice: &str) -> String {
    let choice = choice.trim();
    if !choice.is_empty() {
        let path = if choice.contains('/') {
            choice.to_string()
        } else {
            format!("{FONT_DIR}/{choice}")
        };
        if let Some(bytes) = crate::assets::read_bytes(&path) {
            if looks_like_font(&bytes) {
                install(ctx, &bytes);
                return format!("游戏字体：{}", font_name(&path));
            }
        }
    }
    if let Some(path) = load_game_fonts(ctx, configured) {
        return format!("游戏字体：{}", font_name(&path));
    }
    if load_system_cjk_font(ctx) {
        return "系统字体".to_string();
    }
    "未找到中文字体，请在 assets/font 放入字体文件".to_string()
}

/// 重新应用字号样式（切换字体后调用）。
pub fn refresh_styles(ctx: &Context) {
    apply_text_styles(ctx);
}

pub fn load_system_cjk_font(ctx: &Context) -> bool {
    let mut candidates: Vec<String> = Vec::new();

    #[cfg(windows)]
    {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        let fonts_dir = std::path::Path::new(&windir).join("Fonts");
        for name in [
            "msyh.ttc",
            "msyhbd.ttc",
            "simhei.ttf",
            "simsun.ttc",
            "Deng.ttf",
            "msyhl.ttc",
        ] {
            candidates.push(fonts_dir.join(name).to_string_lossy().into_owned());
        }
    }

    #[cfg(target_os = "android")]
    candidates.extend([
        "/system/fonts/NotoSansCJK-Regular.ttc".to_owned(),
        "/system/fonts/NotoSansCJKsc-Regular.otf".to_owned(),
        "/system/fonts/NotoSansSC-Regular.otf".to_owned(),
        "/system/fonts/NotoSansHans-Regular.otf".to_owned(),
        "/system/fonts/DroidSansFallbackFull.ttf".to_owned(),
        "/system/fonts/DroidSans.ttf".to_owned(),
    ]);

    candidates.extend(
        [
            // Debian / Ubuntu / Kali
            "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
            "/usr/share/fonts/truetype/arphic/uming.ttc",
            // Arch
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
            // macOS
            "/System/Library/Fonts/PingFang.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
        ]
        .iter()
        .map(|s| s.to_string()),
    );

    for path in &candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if !looks_like_font(&bytes) {
                continue;
            }
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("cjk".to_owned(), Arc::new(FontData::from_owned(bytes)));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "cjk".to_owned());
            ctx.set_fonts(fonts);
            eprintln!("[字体] 已加载系统字体: {path}");
            return true;
        }
    }

    eprintln!(
        "[字体] 未找到可用的系统 CJK 字体。\n\
         把 .ttf/.otf/.ttc 放进 assets/font 并在 assets/game.json 里设置 \"font\"；\n\
         Linux 也可以执行: sudo apt install fonts-wqy-microhei"
    );
    false
}

pub fn apply_text_styles(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(14.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(18.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(20.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(32.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(16.0, FontFamily::Monospace),
        ),
    ]
    .into();
    ctx.set_style(style);
}
