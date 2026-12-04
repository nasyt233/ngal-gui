use eframe::egui::{self, Context, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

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
        "/system/fonts/NotoSansSC-Regular.otf".to_owned(),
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
         Linux: sudo apt install fonts-wqy-microhei\n\
         Windows: 确认 C:\\Windows\\Fonts 下存在微软雅黑或黑体"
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
