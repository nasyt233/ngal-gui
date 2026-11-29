use serde::{Deserialize, Serialize};
use std::path::Path;

pub const CONFIG_PATH: &str = "assets/config.json";
pub const GAME_CONFIG_PATH: &str = "assets/game.json";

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
    pub menu_opacity: f32,
    pub show_fps: bool,
    pub auto_delay: f32,
    pub dialog_font_size: f32,
    pub click_to_advance: bool,
    pub nameplate_opacity: f32,
    pub accent_theme: u8,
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
            menu_opacity: 0.65,
            show_fps: false,
            auto_delay: 2.0,
            dialog_font_size: 16.0,
            click_to_advance: true,
            nameplate_opacity: 0.9,
            accent_theme: 0,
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
        let cfg = if !Path::new(path).exists() {
            let c = Config::default();
            c.save(path);
            c
        } else {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        };
        // 自动补全缺失字段并写回文件
        cfg.save(path);
        cfg
    }

    pub fn save(&self, path: &str) {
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
        let cfg = if !Path::new(path).exists() {
            let c = GameConfig::default();
            c.save(path);
            c
        } else {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default()
        };
        cfg.save(path);
        cfg
    }

    pub fn save(&self, path: &str) {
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

    pub fn get_index_path(&self) -> String {
        format!("assets/dialog/{}", self.index)
    }

    pub fn get_logo_path(&self) -> String {
        format!("assets/portraits/{}", self.logo)
    }
}
