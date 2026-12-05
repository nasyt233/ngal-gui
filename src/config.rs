use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CONFIG_PATH: &str = "assets/config.json";
pub const GAME_CONFIG_PATH: &str = "assets/game.json";

/// 配置文件路径：目录模式用 assets/config.json，打包模式用 save/config.json。
pub fn config_path() -> &'static str {
    // 打包运行（内存资源）和 Android 外部目录运行都把设置放进 save/，
    // 这样不会往游戏自己的 assets/ 里写入文件。
    if crate::assets::is_memory() || cfg!(target_os = "android") {
        "save/config.json"
    } else {
        CONFIG_PATH
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub fullscreen: bool,
    pub window_width: u32,
    pub window_height: u32,
    pub text_speed: f32,
    pub bgm_volume: f32,
    pub voice_volume: f32,
    pub dialog_opacity: f32,
    /// 对白框高度占屏幕高度的比例。
    pub dialog_height: f32,
    pub menu_opacity: f32,
    pub show_fps: bool,
    pub auto_delay: f32,
    pub dialog_font_size: f32,
    pub click_to_advance: bool,
    pub nameplate_opacity: f32,
    pub accent_theme: u8,
    /// 设置里选择的字体（assets/font 下的文件名）；空 = 自动。
    pub font_choice: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            fullscreen: false,
            window_width: 1280,
            window_height: 720,
            text_speed: 25.0,
            bgm_volume: 0.7,
            voice_volume: 1.0,
            dialog_opacity: 0.85,
            dialog_height: 0.26,
            menu_opacity: 0.65,
            show_fps: false,
            auto_delay: 2.0,
            dialog_font_size: 16.0,
            click_to_advance: true,
            nameplate_opacity: 0.9,
            accent_theme: 0,
            font_choice: String::new(),
        }
    }
}

impl Config {
    pub fn save_slot_range(page: usize) -> std::ops::RangeInclusive<usize> {
        let start = page.clamp(1, 10) * 8 - 7;
        start..=start + 7
    }

    pub fn accent_color(&self) -> (u8, u8, u8) {
        match self.accent_theme {
            1 => (198, 92, 70),
            2 => (205, 157, 62),
            _ => (125, 229, 186),
        }
    }

    pub fn load_or_default(path: &str) -> Self {
        // 用户配置始终在磁盘上（目录模式 assets/config.json，打包模式 save/config.json）。
        let content = std::fs::read_to_string(path).unwrap_or_default();
        let cfg = if content.trim().is_empty() {
            Config::default()
        } else {
            serde_json::from_str::<Config>(&content).unwrap_or_default()
        };
        cfg.save(path);
        cfg
    }

    pub fn save(&self, path: &str) {
        if let Some(parent) = Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct GameConfig {
    pub title: String,
    pub logo: String,
    pub background: String,
    pub bgm: String,
    pub index: String,
    pub menu_layout: i32,
    pub splash_screens: Vec<String>,
    /// 游戏自带字体文件名（放在 assets/font 下）。
    pub font: String,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            title: "Ngal 视觉小说引擎".to_string(),
            logo: "logo.png".to_string(),
            background: "bg.png".to_string(),
            bgm: "bg.mp3".to_string(),
            index: "dialogue.ng".to_string(),
            menu_layout: 1,
            splash_screens: vec!["logo.png".to_string()],
            font: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    #[test]
    fn save_pages_cover_eighty_unique_slots() {
        let pages: Vec<usize> = (1..=10).flat_map(Config::save_slot_range).collect();
        assert_eq!(pages.len(), 80);
        assert_eq!(pages.first(), Some(&1));
        assert_eq!(pages.last(), Some(&80));
        assert!(pages.windows(2).all(|pair| pair[1] == pair[0] + 1));
    }

    #[test]
    fn index_candidates_cover_legacy_ngal_layout() {
        use super::GameConfig;
        let mut config = GameConfig::default();
        config.index = "dialog/dialogue.ng".into();
        let candidates = config.index_candidates();
        assert!(candidates.contains(&"assets/dialog/dialogue.ng".to_string()));
        assert_eq!(candidates.first().unwrap(), "assets/dialog/dialog/dialogue.ng");

        config.index = "dialogue.ng".into();
        let candidates = config.index_candidates();
        assert_eq!(candidates.first().unwrap(), "assets/dialog/dialogue.ng");
    }

    #[test]
    fn accent_theme_has_distinct_palettes() {
        let mut config = Config::default();
        let mint = config.accent_color();
        config.accent_theme = 1;
        let coral = config.accent_color();
        config.accent_theme = 2;
        let gold = config.accent_color();
        assert_ne!(mint, coral);
        assert_ne!(coral, gold);
        assert_ne!(gold, mint);
    }
}

impl GameConfig {
    pub fn load_or_default(path: &str) -> Self {
        let content = if crate::assets::is_memory() {
            crate::assets::read_text(path)
        } else {
            Some(
                std::fs::read_to_string(path)
                    .ok()
                    .unwrap_or_else(|| "".to_string()),
            )
        };
        let cfg = content
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .and_then(|s| serde_json::from_str::<GameConfig>(s).ok())
            .unwrap_or_default();
        // 打包模式的 assets 是只读内存，不写回。
        if !crate::assets::is_memory() {
            cfg.save(path);
        }
        cfg
    }

    pub fn save(&self, path: &str) {
        if crate::assets::is_memory() {
            return;
        }
        if let Some(parent) = Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, s);
        }
    }

    pub fn get_background_path(&self) -> String {
        format!("assets/portraits/{}", self.background)
    }

    pub fn get_bgm_path(&self) -> Option<String> {
        let name = self.bgm.trim();
        (!name.is_empty()).then(|| format!("assets/music/{name}"))
    }

    /// 入口剧情可能的路径，按优先级排列。
    ///
    /// ngal-gui 自己写的是 `dialogue.ng`（相对 `assets/dialog`），
    /// 旧版 ngal 终端引擎写的是 `dialog/dialogue.ng`（相对 `assets`），两种都要认。
    pub fn index_candidates(&self) -> Vec<String> {
        let raw = self.index.trim();
        let raw = raw.strip_prefix("./").unwrap_or(raw);
        let mut candidates: Vec<String> = Vec::new();
        let mut push = |value: String| {
            if !value.is_empty() && !candidates.contains(&value) {
                candidates.push(value);
            }
        };
        push(format!("assets/dialog/{raw}"));
        push(format!("assets/{raw}"));
        if raw.starts_with("assets/") {
            push(raw.to_string());
        }
        if let Some(rest) = raw.strip_prefix("dialog/") {
            push(format!("assets/dialog/{rest}"));
        }
        candidates
    }

    pub fn get_index_path(&self) -> String {
        let candidates = self.index_candidates();
        for candidate in &candidates {
            if crate::assets::exists(candidate) {
                return candidate.clone();
            }
        }
        candidates
            .first()
            .cloned()
            .unwrap_or_else(|| format!("assets/dialog/{}", self.index))
    }

    pub fn get_logo_path(&self) -> String {
        format!("assets/portraits/{}", self.logo)
    }
}
