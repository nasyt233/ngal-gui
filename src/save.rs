use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone)]
pub struct DialogueState {
    pub scene_id: String,
    pub cmd_index: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub enum EngineState {
    InDialogue(DialogueState),
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ImageParams {
    pub filename: String,
    pub position: u8,
    pub scale: f32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SaveData {
    pub state: EngineState,
    pub menu_selected: usize,
    pub variables: HashMap<String, String>,
    pub current_image: Option<String>,
    pub timestamp: String,
    pub current_file: String,
    pub background: Option<String>,
    pub bgm: Option<String>,
    pub image_params: Option<ImageParams>,
    #[serde(default)]
    pub portraits: Option<[Option<crate::parser::VisualImage>; crate::parser::PORTRAIT_SLOTS]>,
    #[serde(default)]
    pub head: Option<crate::parser::VisualImage>,

    #[serde(default)]
    pub preview_text: String,
    #[serde(default)]
    pub background_path: Option<String>,
    #[serde(default)]
    pub note: String,
}

impl SaveData {
    pub fn save_to_slot(slot: usize, data: &SaveData) -> Result<(), std::io::Error> {
        let dir = std::path::Path::new("save");
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("slot_{}.json", slot));
        static NEXT_TEMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nonce = NEXT_TEMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temp_path = dir.join(format!(".slot_{slot}.{}.{}.tmp", std::process::id(), nonce));
        let json = serde_json::to_vec_pretty(data)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        use std::io::Write;
        file.write_all(&json)?;
        file.sync_all()?;
        drop(file);
        if let Err(err) = std::fs::rename(&temp_path, &path) {
            let _ = std::fs::remove_file(&temp_path);
            return Err(err);
        }
        Ok(())
    }

    pub fn load_from_slot(slot: usize) -> Option<SaveData> {
        let path = format!("save/slot_{}.json", slot);
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    }

    pub fn delete_slot(slot: usize) -> Result<(), std::io::Error> {
        std::fs::remove_file(format!("save/slot_{}.json", slot))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::VisualImage;

    fn sample() -> SaveData {
        SaveData {
            state: EngineState::InDialogue(DialogueState {
                scene_id: "start".into(),
                cmd_index: 3,
            }),
            menu_selected: 0,
            variables: HashMap::new(),
            current_image: None,
            timestamp: "2026-01-01 00:00:00".into(),
            current_file: "dialogue.ng".into(),
            background: None,
            bgm: None,
            image_params: None,
            portraits: Some([
                Some(VisualImage {
                    path: "assets/portraits/a.png".into(),
                    scale: 0.9,
                    opacity: 0.8,
                    flip: true,
                }),
                None,
                None,
                None,
                Some(VisualImage {
                    path: "assets/portraits/e.png".into(),
                    scale: 1.0,
                    opacity: 1.0,
                    flip: false,
                }),
            ]),
            head: Some(VisualImage {
                path: "assets/portraits/face.png".into(),
                scale: 1.0,
                opacity: 1.0,
                flip: false,
            }),
            preview_text: "你好".into(),
            background_path: None,
            note: String::new(),
        }
    }

    #[test]
    fn five_portraits_and_head_survive_json_roundtrip() {
        let data = sample();
        let json = serde_json::to_string(&data).expect("serialize");
        let back: SaveData = serde_json::from_str(&json).expect("deserialize");
        let portraits = back.portraits.expect("portraits");
        assert_eq!(portraits.len(), 5);
        assert_eq!(
            portraits[0].as_ref().unwrap().path,
            "assets/portraits/a.png"
        );
        assert!(portraits[0].as_ref().unwrap().flip);
        assert_eq!(
            portraits[4].as_ref().unwrap().path,
            "assets/portraits/e.png"
        );
        assert_eq!(back.head.unwrap().path, "assets/portraits/face.png");
    }

    #[test]
    fn legacy_save_without_new_fields_still_loads() {
        let json = r#"{
            "state": {"InDialogue": {"scene_id": "index", "cmd_index": 0}},
            "menu_selected": 0,
            "variables": {},
            "current_image": "assets/portraits/old.png",
            "timestamp": "2025-01-01 00:00:00",
            "current_file": "dialogue.ng",
            "background": null,
            "bgm": null,
            "image_params": {"filename": "old.png", "position": 3, "scale": 70.0}
        }"#;
        let data: SaveData = serde_json::from_str(json).expect("legacy save");
        assert!(data.portraits.is_none());
        assert!(data.head.is_none());
        assert_eq!(
            data.current_image.as_deref(),
            Some("assets/portraits/old.png")
        );
    }
}
