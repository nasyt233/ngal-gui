//! 桌面版游戏管理器：直接运行 `ngal-gui` 且当前目录没有游戏时打开。

use crate::config::{GameConfig, GAME_CONFIG_PATH};
use crate::defaults;
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};

const BG: Color32 = Color32::from_rgb(16, 21, 28);
const CARD: Color32 = Color32::from_rgb(26, 34, 44);
const INK: Color32 = Color32::from_rgb(232, 238, 243);
const MUTED: Color32 = Color32::from_rgb(138, 154, 168);
const ACCENT: Color32 = Color32::from_rgb(112, 224, 178);

pub fn run(root: PathBuf) -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ngal-gui 游戏库")
            .with_inner_size([1000.0, 700.0])
            .with_min_inner_size([640.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ngal-gui 游戏库",
        options,
        Box::new(move |cc| {
            crate::fonts::load_fonts(&cc.egui_ctx, "", "");
            crate::fonts::apply_text_styles(&cc.egui_ctx);
            Ok(Box::new(LibraryApp::new(root)))
        }),
    )
}

struct Entry {
    path: PathBuf,
    title: String,
    packed: bool,
}

pub struct LibraryApp {
    root: PathBuf,
    entries: Vec<Entry>,
    new_name: String,
    root_input: String,
    status: String,
}

impl LibraryApp {
    fn new(root: PathBuf) -> Self {
        let root = if root.as_os_str().is_empty() {
            std::env::current_dir().unwrap_or_default()
        } else {
            root
        };
        let entries = scan(&root);
        Self {
            root_input: root.display().to_string(),
            root,
            entries,
            new_name: String::new(),
            status: "选择要运行的项目，或在这里新建一个".into(),
        }
    }

    fn refresh(&mut self) {
        self.entries = scan(&self.root);
        self.status = format!("找到 {} 个项目", self.entries.len());
    }
}

impl eframe::App for LibraryApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.override_text_color = Some(INK);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = CARD;
        ctx.set_style(style);

        egui::TopBottomPanel::top("library_top")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ngal-gui").size(24.0).strong().color(ACCENT));
                    ui.label(RichText::new("游戏库").size(15.0).color(MUTED));
                    ui.add_space(10.0);
                    if ui.button("刷新").clicked() {
                        self.refresh();
                    }
                });
            });

        egui::TopBottomPanel::bottom("library_status")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(8))
            .show(ctx, |ui| {
                ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("目录").size(12.0).color(MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.root_input)
                            .desired_width(420.0),
                    );
                    if ui.button("打开").clicked() {
                        let path = PathBuf::from(self.root_input.trim());
                        if path.is_dir() {
                            self.root = path;
                            self.refresh();
                        } else {
                            self.status = "目录不存在".into();
                        }
                    }
                });
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("新建游戏").size(12.0).color(MUTED));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_name)
                            .hint_text("游戏名字")
                            .desired_width(200.0),
                    );
                    if ui.button("创建并编辑").clicked() {
                        let name = self.new_name.trim();
                        if name.is_empty() {
                            self.status = "先输入游戏名字".into();
                        } else {
                            match create_project(&self.root, name) {
                                Ok(path) => {
                                    self.status = format!("已创建 {}", path.display());
                                    self.new_name.clear();
                                    self.refresh();
                                    spawn(&[std::ffi::OsStr::new("edit"), path.as_os_str()]);
                                }
                                Err(error) => self.status = error,
                            }
                        }
                    }
                });

                ui.add_space(10.0);
                ui.separator();

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.entries.is_empty() {
                            ui.add_space(20.0);
                            ui.label(
                                RichText::new(
                                    "这个目录里还没有游戏。上面可以新建，或者把已有游戏放进来。",
                                )
                                .size(14.0)
                                .color(MUTED),
                            );
                            return;
                        }
                        let mut open: Option<PathBuf> = None;
                        let mut edit: Option<PathBuf> = None;
                        for entry in &self.entries {
                            egui::Frame::NONE
                                .fill(CARD)
                                .corner_radius(10)
                                .inner_margin(10)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(
                                                RichText::new(&entry.title)
                                                    .size(16.0)
                                                    .strong()
                                                    .color(INK),
                                            );
                                            ui.label(
                                                RichText::new(entry.path.display().to_string())
                                                    .size(11.0)
                                                    .color(MUTED),
                                            );
                                            ui.label(
                                                RichText::new(if entry.packed {
                                                    "打包文件 · 旁边的 save/ 存档"
                                                } else {
                                                    "项目目录 · 存档在 save/"
                                                })
                                                .size(11.0)
                                                .color(MUTED),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new("打开").color(
                                                                Color32::from_rgb(12, 34, 28),
                                                            ),
                                                        )
                                                        .fill(ACCENT),
                                                    )
                                                    .clicked()
                                                {
                                                    open = Some(entry.path.clone());
                                                }
                                                if !entry.packed && ui.button("编辑").clicked() {
                                                    edit = Some(entry.path.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(8.0);
                        }
                        if let Some(path) = open {
                            spawn(&[path.as_os_str()]);
                            self.status = format!("已启动 {}", path.display());
                        }
                        if let Some(path) = edit {
                            spawn(&[std::ffi::OsStr::new("edit"), path.as_os_str()]);
                            self.status = format!("正在编辑 {}", path.display());
                        }
                    });
            });
    }
}

fn scan(root: &Path) -> Vec<Entry> {
    let mut entries = Vec::new();
    let Ok(read_dir) = std::fs::read_dir(root) else {
        return entries;
    };
    for item in read_dir.flatten() {
        let path = item.path();
        if path.is_dir() {
            let config_path = path.join(GAME_CONFIG_PATH);
            if !config_path.is_file() {
                continue;
            }
            let title = std::fs::read_to_string(&config_path)
                .ok()
                .and_then(|text| serde_json::from_str::<GameConfig>(&text).ok())
                .map(|config| config.title)
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("游戏")
                        .to_string()
                });
            entries.push(Entry {
                path,
                title,
                packed: false,
            });
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ngal"))
        {
            let title = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("游戏")
                .to_string();
            entries.push(Entry {
                path,
                title,
                packed: true,
            });
        }
    }
    entries.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    entries
}

fn create_project(root: &Path, name: &str) -> Result<PathBuf, String> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err("名字里不能包含 / 或 ..".into());
    }
    let dir = root.join(name);
    if dir.join(GAME_CONFIG_PATH).is_file() {
        return Err(format!("{} 已经存在", dir.display()));
    }
    for sub in ["dialog", "portraits", "music", "voices", "videos", "font"] {
        std::fs::create_dir_all(dir.join("assets").join(sub)).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dir.join("save")).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(GAME_CONFIG_PATH), defaults::default_game_json(name))
        .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("assets/dialog/dialogue.ng"),
        defaults::default_story(name),
    )
    .map_err(|e| e.to_string())?;
    Ok(dir)
}

fn spawn(args: &[&std::ffi::OsStr]) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = std::process::Command::new(exe).args(args).spawn();
}
