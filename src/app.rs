use crate::config::{Config, GameConfig, GAME_CONFIG_PATH};
use crate::fonts::{apply_text_styles, load_system_cjk_font};
use crate::parser::{StoryParser, VisualImage, PORTRAIT_SLOTS};
use crate::save::SaveData;
use crate::texture::load_texture;
use crate::typewriter::Typewriter;
use crate::utils::ensure_asset_structure;
use eframe::egui;
use std::collections::HashMap;
#[cfg(target_os = "android")]
use std::sync::atomic::AtomicBool;
#[cfg(target_os = "android")]
use std::sync::Arc;

#[derive(PartialEq, Clone, Copy)]
pub enum Screen {
    Splash,
    Menu,
    Settings,
    Game,
    Save,
    Load,
}

#[derive(Clone)]
pub(crate) struct DisplayImage {
    pub image: VisualImage,
    pub texture: Option<egui::TextureHandle>,
}

pub struct NgalApp {
    pub(crate) portraits: [Option<DisplayImage>; PORTRAIT_SLOTS],
    pub(crate) head: Option<DisplayImage>,
    pub(crate) screen: Screen,
    pub last_screen: Screen,
    pub(crate) config: Config,
    pub(crate) game_config: GameConfig,
    pub(crate) config_path: String,
    pub(crate) background: Option<egui::TextureHandle>,
    pub(crate) current_bg_path: Option<String>,
    pub(crate) current_script_file: String,
    pub(crate) current_label: String,
    pub(crate) current_bgm: Option<String>,
    pub(crate) audio: crate::audio::AudioManager,
    pub(crate) video: Option<crate::video::VideoPlayer>,
    pub(crate) video_skip_confirm: bool,
    pub(crate) video_notice: Option<String>,
    pub(crate) texture_cache: HashMap<String, egui::TextureHandle>,
    pub(crate) save_slots_cache: HashMap<usize, Option<SaveData>>,
    pub(crate) save_thumb_cache: HashMap<usize, Option<egui::TextureHandle>>,
    pub(crate) saveload_cache_dirty: bool,
    pub(crate) save_notice: Option<(String, f32)>,
    pub(crate) hide_ui: bool,
    pub(crate) speaker: String,
    pub(crate) typewriter: Typewriter,

    pub(crate) parser: StoryParser,
    pub(crate) line_index: usize,
    pub(crate) history: Vec<(String, String)>,

    pub(crate) auto_play: bool,
    pub(crate) auto_timer: f32,
    pub(crate) is_skipping: bool,
    pub(crate) show_log: bool,
    pub(crate) waiting_input: bool,
    pub(crate) input_prompt: String,
    pub(crate) input_buffer: String,
    pub(crate) input_var_name: String,

    pub(crate) sleep_timer: f32,
    #[cfg(target_os = "android")]
    pub(crate) android_back: Option<Arc<AtomicBool>>,
    #[cfg(target_os = "android")]
    pub(crate) android_exit: Option<Arc<AtomicBool>>,
    #[cfg(target_os = "android")]
    pub(crate) android_in_game: Option<Arc<AtomicBool>>,
    #[cfg(target_os = "android")]
    pub(crate) android_ime_result: Option<Arc<std::sync::Mutex<Option<String>>>>,
    #[cfg(target_os = "android")]
    pub(crate) android_ime_request: Option<Arc<AtomicBool>>,

    pub(crate) splash_index: usize,
    pub(crate) splash_timer: f32,
    pub(crate) splash_textures: HashMap<String, egui::TextureHandle>,
}

impl NgalApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: Config, config_path: String) -> Self {
        let ctx = &cc.egui_ctx;

        ensure_asset_structure(GAME_CONFIG_PATH);
        let game_config = GameConfig::load_or_default(GAME_CONFIG_PATH);
        load_system_cjk_font(ctx);
        apply_text_styles(ctx);

        let initial_screen = if !game_config.splash_screens.is_empty() {
            Screen::Splash
        } else {
            Screen::Menu
        };

        let default_bg_path = game_config.get_background_path();
        let script_path = game_config.get_index_path();

        let parser = StoryParser::load_from_file(&script_path);
        let default_bg = load_texture(ctx, &default_bg_path);

        let speed = config.text_speed;
        Self {
            screen: initial_screen,
            last_screen: Screen::Menu,
            config,
            game_config,
            config_path,
            background: default_bg,
            portraits: Default::default(),
            head: None,
            current_bg_path: Some(default_bg_path),
            current_script_file: script_path,
            current_label: "index".to_string(),
            current_bgm: None,
            audio: crate::audio::AudioManager::default(),
            video: None,
            video_skip_confirm: false,
            video_notice: None,
            texture_cache: HashMap::new(),
            save_slots_cache: HashMap::new(),
            save_thumb_cache: HashMap::new(),
            saveload_cache_dirty: true,
            save_notice: None,
            hide_ui: false,
            speaker: "".to_owned(),
            typewriter: Typewriter::new("", speed),
            parser,
            line_index: 0,
            history: vec![],
            auto_play: false,
            auto_timer: 0.0,
            is_skipping: false,
            show_log: false,
            waiting_input: false,
            input_buffer: String::new(),
            input_var_name: String::new(),
            input_prompt: String::new(),
            sleep_timer: 0.0,
            #[cfg(target_os = "android")]
            android_back: None,
            #[cfg(target_os = "android")]
            android_exit: None,
            #[cfg(target_os = "android")]
            android_in_game: None,
            #[cfg(target_os = "android")]
            android_ime_result: None,
            #[cfg(target_os = "android")]
            android_ime_request: None,
            splash_index: 0,
            splash_timer: 0.0,
            splash_textures: HashMap::new(),
        }
    }
}

#[cfg(target_os = "android")]
impl NgalApp {
    pub fn set_android_back_flags(
        &mut self,
        flag: Arc<AtomicBool>,
        exit: Arc<AtomicBool>,
        in_game: Arc<AtomicBool>,
        ime_result: Arc<std::sync::Mutex<Option<String>>>,
        ime_request: Arc<AtomicBool>,
    ) {
        self.android_back = Some(flag);
        self.android_exit = Some(exit);
        self.android_in_game = Some(in_game);
        self.android_ime_result = Some(ime_result);
        self.android_ime_request = Some(ime_request);
    }
}

impl eframe::App for NgalApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "android")]
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        #[cfg(target_os = "android")]
        if let Some(state) = &self.android_in_game {
            state.store(
                self.screen == Screen::Game,
                std::sync::atomic::Ordering::Release,
            );
        }
        #[cfg(target_os = "android")]
        if self
            .android_exit
            .as_ref()
            .is_some_and(|flag| flag.swap(false, std::sync::atomic::Ordering::AcqRel))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(result) = self
            .android_ime_result
            .as_ref()
            .and_then(|result| result.lock().ok()?.take())
        {
            self.input_buffer = result;
        }
        #[cfg(target_os = "android")]
        if self
            .android_back
            .as_ref()
            .is_some_and(|flag| flag.swap(false, std::sync::atomic::Ordering::AcqRel))
        {
            ctx.input_mut(|input| {
                input.events.push(egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: Some(egui::Key::Escape),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            });
        }
        match self.screen {
            Screen::Splash => self.draw_splash(ctx),
            Screen::Menu => self.draw_menu(ctx),
            Screen::Settings => self.draw_settings(ctx),
            Screen::Game => {
                if self.video.is_none() {
                    self.preload_upcoming_images(ctx);
                }
                self.draw_game(ctx);
            }
            Screen::Save => self.draw_saveload(ctx, true),
            Screen::Load => self.draw_saveload(ctx, false),
        }

        let in_game = self.screen == Screen::Game;
        let story_audio = in_game
            || (self.last_screen == Screen::Game
                && matches!(self.screen, Screen::Settings | Screen::Save | Screen::Load));
        if !story_audio {
            self.audio.stop_voice();
        }
        let menu_bgm = (!story_audio && self.screen != Screen::Splash)
            .then(|| self.game_config.get_bgm_path())
            .flatten();
        let bgm = if self.video.is_some() {
            None
        } else if story_audio {
            self.current_bgm.as_deref()
        } else {
            menu_bgm.as_deref()
        };
        self.audio.play_bgm(bgm, self.config.bgm_volume);
        self.audio.set_voice_volume(self.config.voice_volume);

        if self.config.show_fps {
            self.draw_performance_overlay(ctx);
        }
    }
}
