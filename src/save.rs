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
