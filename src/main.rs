mod app;
mod assets;
mod audio;
mod cli;
mod commands;
mod config;
mod crypto;
mod defaults;
mod fonts;
mod game_logic;
mod parser;
mod save;
mod texture;
mod typewriter;
mod ui;
mod utils;
mod video;

mod screens {
    pub mod game;
    pub mod menu;
    pub mod saveload;
    pub mod settings;
    pub mod splash;
}

use app::NgalApp;
use cli::{Args, Command};
use config::{Config, GameConfig, GAME_CONFIG_PATH};
use std::sync::Arc;

fn main() -> Result<(), eframe::Error> {
    let args = Args::parse();

    match args.command {
        Command::Help => {
            Args::print_help();
            return Ok(());
        }
        Command::Version => {
            Args::print_version();
            return Ok(());
        }
        Command::New { dir } => {
            commands::new_project(dir);
            return Ok(());
        }
        Command::Status { dir, json } => {
            commands::show_status(dir, json);
            return Ok(());
        }
        Command::Build { dir, output, plain } => {
            commands::build_project(dir, output, plain);
            return Ok(());
        }
        Command::Info { file } => {
            commands::show_info(file);
            return Ok(());
        }
        Command::Run { target, debug } => {
            if target
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("ngal"))
            {
                commands::prepare_packed(&target, debug);
            } else {
                commands::prepare_project(&target);
            }
        }
    }

    hide_console_in_gui_mode();

    let game_config = GameConfig::load_or_default(GAME_CONFIG_PATH);
    let icon = load_icon(&game_config.get_logo_path());

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(&game_config.title)
        .with_inner_size([1280.0, 720.0]);

    if let Some(icon_data) = icon {
        viewport = viewport.with_icon(Arc::new(icon_data));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let config_path = config::config_path().to_string();
    let config = Config::load_or_default(&config_path);

    let result = eframe::run_native(
        &game_config.title,
        options,
        Box::new(move |cc| Ok(Box::new(NgalApp::new(cc, config, config_path)))),
    );

    assets::cleanup_cache();
    result
}

/// GUI 模式不需要控制台窗口；CLI 子命令则保留控制台以输出信息。
#[cfg(windows)]
fn hide_console_in_gui_mode() {
    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
    }
    // SAFETY: FreeConsole 仅解除控制台关联，无参数、无内存风险。
    unsafe {
        let _ = FreeConsole();
    }
}

#[cfg(not(windows))]
fn hide_console_in_gui_mode() {}

fn load_icon(path: &str) -> Option<egui::IconData> {
    let bytes = assets::read_bytes(path)?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}
