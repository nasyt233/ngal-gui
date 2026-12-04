//! 内容编辑器：文本编辑 + 模块拖拽编辑。
//!
//! 桌面用 `ngal-gui edit [目录]` 打开；Android 在游戏库点“创建 / 编辑”进入。
//! 编辑器直接读写项目目录里的 `assets/game.json` 和 `assets/dialog/*.ng`，
//! 不依赖运行时资源缓存，因此游戏的 assets 可以放在外部存储。

use crate::config::{GameConfig, GAME_CONFIG_PATH};
use crate::defaults;
use crate::fonts;
use crate::parser::StoryParser;
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};

const BG: Color32 = Color32::from_rgb(16, 21, 28);
const CARD: Color32 = Color32::from_rgb(26, 34, 44);
const INK: Color32 = Color32::from_rgb(232, 238, 243);
const MUTED: Color32 = Color32::from_rgb(138, 154, 168);
const ACCENT: Color32 = Color32::from_rgb(112, 224, 178);
const DANGER: Color32 = Color32::from_rgb(226, 128, 110);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Text,
    Blocks,
}

/// 当前聚焦的输入框，供 Android 系统输入法回填。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    None,
    Title,
    NewFile,
    Block(usize, u8),
}

impl Field {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Dialogue,
    Background,
    Portrait,
    Music,
    Choice,
    Label,
    Jump,
    Sleep,
    Raw,
}

impl Kind {
    const ALL: [Kind; 9] = [
        Kind::Dialogue,
        Kind::Background,
        Kind::Portrait,
        Kind::Music,
        Kind::Choice,
        Kind::Label,
        Kind::Jump,
        Kind::Sleep,
        Kind::Raw,
    ];

    fn label(self) -> &'static str {
        match self {
            Kind::Dialogue => "对白",
            Kind::Background => "背景",
            Kind::Portrait => "立绘",
            Kind::Music => "音乐",
            Kind::Choice => "选项",
            Kind::Label => "标签",
            Kind::Jump => "跳转",
            Kind::Sleep => "等待",
            Kind::Raw => "原文",
        }
    }

    fn defaults(self) -> Block {
        let mut block = Block {
            kind: self,
            ..Default::default()
        };
        match self {
            Kind::Dialogue => block.a = "系统".into(),
            Kind::Sleep => block.a = "2".into(),
            Kind::Portrait => block.b = "3".into(),
            _ => {}
        }
        block
    }
}

#[derive(Clone, Default)]
struct Block {
    kind: Kind,
    /// 说话人 / 文件名 / 标签 / 秒数
    a: String,
    /// 台词 / 槽位
    b: String,
    /// 选项，形如 `接受:accept|拒绝:refuse`
    c: String,
}

impl Default for Kind {
    fn default() -> Self {
        Kind::Dialogue
    }
}

impl Block {
    fn to_line(&self) -> String {
        match self.kind {
            Kind::Dialogue => {
                let speaker = if self.a.trim().is_empty() {
                    "旁白"
                } else {
                    self.a.trim()
                };
                format!("{speaker}:{}", self.b)
            }
            Kind::Background => format!("bg:{}", self.a.trim()),
            Kind::Portrait => {
                if self.b.trim().is_empty() {
                    format!("img:{}", self.a.trim())
                } else {
                    format!("img:{}:{}", self.a.trim(), self.b.trim())
                }
            }
            Kind::Music => format!("music:{}", self.a.trim()),
            Kind::Choice => format!("choose:{}", self.c.trim()),
            Kind::Label => format!("[{}]", self.a.trim()),
            Kind::Jump => format!("load:{}", self.a.trim()),
            Kind::Sleep => format!("sleep:{}", self.a.trim()),
            Kind::Raw => self.b.clone(),
        }
    }

    fn from_line(line: &str) -> Self {
        let text = line.trim();
        let mut block = Block::default();
        if text.is_empty() {
            block.kind = Kind::Raw;
            return block;
        }
        if text.starts_with('[') && text.ends_with(']') && text.len() > 2 {
            block.kind = Kind::Label;
            block.a = text[1..text.len() - 1].to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("bg:") {
            block.kind = Kind::Background;
            block.a = rest.to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("music:") {
            block.kind = Kind::Music;
            block.a = rest.to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("load:") {
            block.kind = Kind::Jump;
            block.a = rest.to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("sleep:") {
            block.kind = Kind::Sleep;
            block.a = rest.to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("choose:") {
            block.kind = Kind::Choice;
            block.c = rest.to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("img:") {
            block.kind = Kind::Portrait;
            let mut parts = rest.splitn(2, ':');
            block.a = parts.next().unwrap_or("").to_string();
            block.b = parts.next().unwrap_or("").to_string();
            return block;
        }
        // `说话人:台词`，至少有一个冒号；变量赋值、if 等走原文。
        if let Some((speaker, line)) = text.split_once(':') {
            if !speaker.contains(' ') && !speaker.contains('=') {
                block.kind = Kind::Dialogue;
                block.a = speaker.to_string();
                block.b = line.to_string();
                return block;
            }
        }
        block.kind = Kind::Raw;
        block.b = line.to_string();
        block
    }
}

pub struct EditorApp {
    root: PathBuf,
    game: GameConfig,
    game_dirty: bool,
    files: Vec<PathBuf>,
    selected: usize,
    mode: Mode,
    text: String,
    blocks: Vec<Block>,
    dirty: bool,
    status: String,
    new_file_name: String,
    show_help: bool,
    focus: Field,
}

impl EditorApp {
    pub fn new(root: PathBuf, ctx: &egui::Context) -> Self {
        let root = if root.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            root
        };
        let root = if root.is_absolute() {
            root
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(&root))
                .unwrap_or(root)
        };
        let game = ensure_project(&root);
        // 编辑器以项目目录为工作目录，字体和资源都按相对路径读取。
        if std::env::set_current_dir(&root).is_ok() {
            crate::assets::set_filesystem();
        }
        fonts::load_fonts(ctx, &game.font, "");
        fonts::apply_text_styles(ctx);
        let files = list_story_files(&root);
        let selected = files
            .iter()
            .position(|file| {
                file.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name == game.index)
            })
            .unwrap_or(0);
        let text = files
            .get(selected)
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_default();
        let blocks = text_to_blocks(&text);
        Self {
            root,
            game,
            game_dirty: false,
            files,
            selected,
            mode: Mode::Text,
            text,
            blocks,
            dirty: false,
            status: "就绪".into(),
            new_file_name: String::new(),
            show_help: false,
            focus: Field::None,
        }
    }

    fn file_path(&self) -> Option<PathBuf> {
        self.files.get(self.selected).cloned()
    }

    fn collect_blocks(&mut self) {
        self.blocks = text_to_blocks(&self.text);
    }

    fn apply_blocks(&mut self) {
        self.text = blocks_to_text(&self.blocks);
        self.dirty = true;
    }

    fn save(&mut self) {
        if let Some(path) = self.file_path() {
            let content = if self.mode == Mode::Blocks {
                blocks_to_text(&self.blocks)
            } else {
                self.text.clone()
            };
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match std::fs::write(&path, content.as_bytes()) {
                Ok(()) => {
                    if self.mode == Mode::Blocks {
                        self.text = content;
                    }
                    self.dirty = false;
                    self.status = format!("已保存 {}", display_name(&path));
                }
                Err(error) => self.status = format!("保存失败：{error}"),
            }
        } else {
            self.status = "还没有选择剧情文件".into();
        }
        if self.game_dirty {
            let game_json = self.root.join(GAME_CONFIG_PATH);
            if let Ok(data) = serde_json::to_string_pretty(&self.game) {
                match std::fs::write(&game_json, data) {
                    Ok(()) => self.game_dirty = false,
                    Err(error) => self.status = format!("写入 game.json 失败：{error}"),
                }
            }
        }
    }

    fn select_file(&mut self, index: usize) {
        if index == self.selected || index >= self.files.len() {
            return;
        }
        if self.dirty {
            self.save();
        }
        self.selected = index;
        self.text = self
            .file_path()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        self.blocks = text_to_blocks(&self.text);
        self.dirty = false;
        self.status = format!("打开 {}", display_name(&self.files[index]));
    }

    /// 当前聚焦输入框里的文字，用于拉起系统输入法。
    #[cfg(target_os = "android")]
    fn focus_text(&self) -> Option<String> {
        match self.focus {
            Field::Title => Some(self.game.title.clone()),
            Field::NewFile => Some(self.new_file_name.clone()),
            Field::Block(index, slot) => {
                let block = self.blocks.get(index)?;
                Some(match slot {
                    0 => block.a.clone(),
                    1 => block.b.clone(),
                    _ => block.c.clone(),
                })
            }
            Field::None => None,
        }
    }

    #[cfg(target_os = "android")]
    fn apply_ime(&mut self, text: String) {
        match self.focus {
            Field::Title => {
                self.game.title = text;
                self.game_dirty = true;
            }
            Field::NewFile => self.new_file_name = text,
            Field::Block(index, slot) => {
                if let Some(block) = self.blocks.get_mut(index) {
                    match slot {
                        0 => block.a = text,
                        1 => block.b = text,
                        _ => block.c = text,
                    }
                    self.dirty = true;
                }
            }
            Field::None => self.status = "先点一下要输入的输入框".into(),
        }
    }

    fn validate(&mut self) {
        let parser = StoryParser::parse_content(&self.text);
        let labels = parser.label_map.len();
        let lines = self.text.lines().filter(|line| !line.trim().is_empty()).count();
        self.status = format!("语法检查通过：{labels} 个标签，{lines} 行内容");
    }

    fn create_file(&mut self) {
        let mut name = self.new_file_name.trim().to_string();
        if name.is_empty() {
            name = "new.ng".into();
        }
        if !name.ends_with(".ng") && !name.ends_with(".txt") {
            name.push_str(".ng");
        }
        let path = self.root.join("assets/dialog").join(&name);
        if path.exists() {
            self.status = format!("{name} 已存在");
            return;
        }
        let template = format!("# {name}\n\n[{}]\n系统:新的剧情开始了。\n", name.trim_end_matches(".ng"));
        if let Err(error) = std::fs::write(&path, template) {
            self.status = format!("创建失败：{error}");
            return;
        }
        self.files.push(path.clone());
        self.files.sort();
        self.new_file_name.clear();
        let index = self
            .files
            .iter()
            .position(|file| file == &path)
            .unwrap_or(0);
        self.select_file(index);
        self.status = format!("已创建 {name}");
    }
}

impl Drop for EditorApp {
    fn drop(&mut self) {
        if self.dirty {
            self.save();
        }
    }
}

fn ensure_project(root: &Path) -> GameConfig {
    for sub in ["dialog", "portraits", "music", "voices", "videos", "font"] {
        let _ = std::fs::create_dir_all(root.join("assets").join(sub));
    }
    let _ = std::fs::create_dir_all(root.join("save"));
    let game_json = root.join(GAME_CONFIG_PATH);
    if !game_json.is_file() {
        let title = root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(defaults::DEFAULT_TITLE)
            .to_string();
        let _ = std::fs::write(&game_json, defaults::default_game_json(&title));
    }
    let game = std::fs::read_to_string(&game_json)
        .ok()
        .and_then(|text| serde_json::from_str::<GameConfig>(&text).ok())
        .unwrap_or_default();
    let index = root.join("assets/dialog").join(&game.index);
    if !index.is_file() {
        let _ = std::fs::write(&index, defaults::default_story(&game.title));
    }
    game
}

fn list_story_files(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("assets/dialog"))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_file()
                        && path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext == "ng" || ext == "txt")
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn list_assets(root: &Path, folder: &str) -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(root.join("assets").join(folder))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_file())
                .filter_map(|entry| entry.file_name().to_str().map(|name| name.to_string()))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("剧情")
        .to_string()
}

fn text_to_blocks(text: &str) -> Vec<Block> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter(|line| !line.trim().is_empty())
        .map(Block::from_line)
        .collect()
}

fn blocks_to_text(blocks: &[Block]) -> String {
    let mut text = String::new();
    for block in blocks {
        text.push_str(&block.to_line());
        text.push('\n');
    }
    text
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.override_text_color = Some(INK);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = CARD;
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        ctx.set_style(style);

        #[cfg(target_os = "android")]
        if let Some((1, Some(text))) = crate::poll_pending_input() {
            self.apply_ime(text);
            self.status = "已用系统输入法写入".into();
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::S)) {
            self.save();
        }
        let focus = std::cell::Cell::new(self.focus);

        egui::TopBottomPanel::top("editor_top")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(12))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ngal-gui").size(22.0).strong().color(ACCENT));
                    ui.label(RichText::new("内容编辑器").size(15.0).color(MUTED));
                    ui.add_space(10.0);
                    if ui
                        .add(egui::Button::new("文本编辑").selected(self.mode == Mode::Text))
                        .clicked()
                    {
                        self.mode = Mode::Text;
                    }
                    if ui
                        .add(egui::Button::new("拖拽模块").selected(self.mode == Mode::Blocks))
                        .clicked()
                    {
                        if self.mode == Mode::Text {
                            self.collect_blocks();
                        }
                        self.mode = Mode::Blocks;
                    }
                    ui.add_space(6.0);
                    if ui
                        .add(egui::Button::new(RichText::new("保存").color(Color32::from_rgb(12, 34, 28)))
                            .fill(ACCENT))
                        .clicked()
                    {
                        self.save();
                    }
                    #[cfg(target_os = "android")]
                    if ui.button("⌨ 系统输入").on_hover_text("用手机输入法输入中文").clicked() {
                        match self.focus_text() {
                            Some(text) => crate::android_request_ime_id(&text, 1),
                            None => self.status = "先点一下要输入的位置".into(),
                        }
                    }
                    if self.dirty {
                        ui.label(RichText::new("● 未保存").size(12.0).color(DANGER));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("关闭").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("帮助").clicked() {
                            self.show_help = !self.show_help;
                        }
                    });
                });
            });

        egui::SidePanel::left("editor_files")
            .resizable(true)
            .default_width(230.0)
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(12))
            .show(ctx, |ui| {
                ui.label(RichText::new("项目").strong());
                ui.label(
                    RichText::new(self.root.display().to_string())
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add_space(6.0);
                ui.label(RichText::new("标题").size(12.0).color(MUTED));
                let title_response = ui.text_edit_singleline(&mut self.game.title);
                if title_response.changed() {
                    self.game_dirty = true;
                }
                if title_response.has_focus() {
                    focus.set(Field::Title);
                }
                ui.separator();
                ui.label(RichText::new("剧情文件").strong());
                let mut pick: Option<usize> = None;
                for (index, file) in self.files.iter().enumerate() {
                    let selected = index == self.selected;
                    let label = RichText::new(format!("▤ {}", display_name(file))).size(14.0);
                    if ui.selectable_label(selected, label).clicked() {
                        pick = Some(index);
                    }
                }
                if self.files.is_empty() {
                    ui.label(RichText::new("还没有剧情文件").size(12.0).color(MUTED));
                }
                if let Some(index) = pick {
                    self.select_file(index);
                }
                ui.separator();
                ui.label(RichText::new("新建剧情文件").size(12.0).color(MUTED));
                ui.horizontal(|ui| {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut self.new_file_name)
                            .hint_text("chapter2.ng")
                            .desired_width(110.0),
                    );
                    if response.has_focus() {
                        focus.set(Field::NewFile);
                    }
                    if ui.button("创建").clicked() {
                        self.create_file();
                    }
                });
                ui.add_space(6.0);
                if ui.button("刷新文件列表").clicked() {
                    self.files = list_story_files(&self.root);
                    self.selected = self.selected.min(self.files.len().saturating_sub(1));
                }
                ui.separator();
                let mut copied: Option<String> = None;
                egui::CollapsingHeader::new(RichText::new("素材库（左下角文件管理）").strong())
                    .default_open(true)
                    .show(ui, |ui| {
                        for (folder, label) in [
                            ("portraits", "图片 / 立绘"),
                            ("music", "音乐"),
                            ("voices", "语音"),
                            ("videos", "视频"),
                            ("font", "字体"),
                        ] {
                            let files = list_assets(&self.root, folder);
                            egui::CollapsingHeader::new(format!("{label}（{}）", files.len()))
                                .id_salt(folder)
                                .show(ui, |ui| {
                                    if files.is_empty() {
                                        ui.label(
                                            RichText::new("空").size(11.0).color(MUTED),
                                        );
                                    }
                                    for name in &files {
                                        if ui
                                            .add(
                                                egui::Label::new(
                                                    RichText::new(format!("▧ {name}")).size(12.0),
                                                )
                                                .selectable(false)
                                                .sense(egui::Sense::click()),
                                            )
                                            .on_hover_text("点击复制资源路径")
                                            .clicked()
                                        {
                                            copied = Some(format!("{folder}/{name}"));
                                        }
                                    }
                                });
                        }
                    });
                if let Some(path) = copied {
                    ui.ctx().copy_text(path.clone());
                    self.status = format!("已复制路径：{path}");
                }
            });

        egui::TopBottomPanel::bottom("editor_status")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(8))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&self.status).size(13.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Ctrl+S 保存")
                                .size(11.0)
                                .color(Color32::from_rgb(96, 112, 126)),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG).inner_margin(12))
            .show(ctx, |ui| match self.mode {
                Mode::Text => self.text_mode(ui, &focus),
                Mode::Blocks => self.blocks_mode(ui, &focus),
            });
        self.focus = focus.get();

        if self.show_help {
            egui::Window::new("编辑器帮助")
                .collapsible(false)
                .resizable(true)
                .show(ctx, |ui| {
                    ui.label("文本编辑：直接写 ngal 剧本，支持 [标签]、bg:、img:、music:、choose: 等语法。");
                    ui.label("拖拽模块：把常见的画面/对白做成积木，按住 ⠿ 拖动可以调整顺序。");
                    ui.label("两种模式不会自动同步：用“文本 → 模块”或“模块 → 文本”按钮手动转换。");
                    ui.label("转换会丢掉注释（# 开头）和多余空行，建议先保存一份。");
                    ui.label("保存后回到游戏库打开这个目录就能试玩。");
                });
        }
    }
}

impl EditorApp {
    fn text_mode(&mut self, ui: &mut egui::Ui, focus: &std::cell::Cell<Field>) {
        let _ = focus;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("文本模式").strong());
            if ui.button("语法检查").clicked() {
                self.validate();
            }
            if ui.button("文本 → 模块").clicked() {
                self.collect_blocks();
                self.status = format!("已转换为 {} 个模块", self.blocks.len());
            }
            ui.label(
                RichText::new("每行一句台词或一条指令")
                    .size(12.0)
                    .color(MUTED),
            );
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .id_salt("editor_text")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let response = ui.add(
                    egui::TextEdit::multiline(&mut self.text)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(28)
                        .lock_focus(true),
                );
                if response.changed() {
                    self.dirty = true;
                }
            });
    }

    fn blocks_mode(&mut self, ui: &mut egui::Ui, focus: &std::cell::Cell<Field>) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("模块模式").strong());
            let mut add: Option<Kind> = None;
            egui::ComboBox::from_id_salt("add_block")
                .selected_text("＋ 添加模块")
                .show_ui(ui, |ui| {
                    for kind in Kind::ALL {
                        if ui.selectable_label(false, kind.label()).clicked() {
                            add = Some(kind);
                        }
                    }
                });
            if let Some(kind) = add {
                self.blocks.push(kind.defaults());
                self.dirty = true;
            }
            if ui.button("文本 → 模块").clicked() {
                self.collect_blocks();
                self.status = format!("已载入 {} 个模块", self.blocks.len());
            }
            if ui.button("模块 → 文本").clicked() {
                self.apply_blocks();
                self.status = "已生成文本，记得保存".into();
            }
            if !self.blocks.is_empty() && ui.button("清空模块").clicked() {
                self.blocks.clear();
                self.dirty = true;
            }
        });
        ui.add_space(6.0);

        let mut move_from: Option<(usize, usize)> = None;
        let mut delete: Option<usize> = None;
        let mut up: Option<usize> = None;
        let mut down: Option<usize> = None;
        let mut changed = false;
        let count = self.blocks.len();

        egui::ScrollArea::vertical()
            .id_salt("editor_blocks")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if count == 0 {
                    ui.label(
                        RichText::new("点上面的“＋ 添加模块”开始，或从文本导入。")
                            .color(MUTED),
                    );
                }
                for index in 0..count {
                    let block = &mut self.blocks[index];
                    let (_, dropped) = ui.dnd_drop_zone::<usize, _>(
                        egui::Frame::NONE.inner_margin(2.0),
                        |ui| {
                            egui::Frame::NONE
                                .fill(CARD)
                                .corner_radius(8)
                                .inner_margin(10)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let handle = ui
                                            .dnd_drag_source(
                                                egui::Id::new(("block_drag", index)),
                                                index,
                                                |ui| {
                                                    ui.label(
                                                        RichText::new("⠿").size(18.0).color(MUTED),
                                                    );
                                                },
                                            )
                                            .response;
                                        handle.on_hover_text("拖动调整顺序");
                                        ui.label(
                                            RichText::new(format!("{}. {}", index + 1, block.kind.label()))
                                                .strong()
                                                .color(ACCENT),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui.button("✕").on_hover_text("删除").clicked() {
                                                    delete = Some(index);
                                                }
                                                if ui
                                                    .add_enabled(index + 1 < count, egui::Button::new("↓"))
                                                    .clicked()
                                                {
                                                    down = Some(index);
                                                }
                                                if ui
                                                    .add_enabled(index > 0, egui::Button::new("↑"))
                                                    .clicked()
                                                {
                                                    up = Some(index);
                                                }
                                            },
                                        );
                                    });
                                    ui.add_space(4.0);
                                    changed |= block_fields(ui, block, index, focus);
                                });
                        },
                    );
                    if let Some(from) = dropped {
                        move_from = Some((*from, index));
                    }
                }
            });

        if let Some(index) = delete {
            self.blocks.remove(index);
            changed = true;
        }
        if let Some(index) = up {
            if index > 0 {
                self.blocks.swap(index, index - 1);
                changed = true;
            }
        }
        if let Some(index) = down {
            if index + 1 < self.blocks.len() {
                self.blocks.swap(index, index + 1);
                changed = true;
            }
        }
        if let Some((from, to)) = move_from {
            if from != to && from < self.blocks.len() {
                let block = self.blocks.remove(from);
                let target = to.min(self.blocks.len());
                self.blocks.insert(target, block);
                changed = true;
            }
        }
        if changed {
            self.dirty = true;
        }

        if !self.blocks.is_empty() {
            ui.separator();
            ui.label(RichText::new("脚本预览").size(12.0).color(MUTED));
            egui::ScrollArea::vertical()
                .id_salt("editor_preview")
                .max_height(120.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(blocks_to_text(&self.blocks))
                            .monospace()
                            .size(12.0)
                            .color(MUTED),
                    );
                });
        }
    }
}

fn block_fields(ui: &mut egui::Ui, block: &mut Block, index: usize, focus: &std::cell::Cell<Field>) -> bool {
    let mut changed = false;
    let mark = |response: &egui::Response, slot: u8| {
        if response.has_focus() {
            focus.set(Field::Block(index, slot));
        }
    };
    ui.horizontal_wrapped(|ui| match block.kind {
        Kind::Dialogue => {
            ui.label("说话人");
            let a = ui.add(egui::TextEdit::singleline(&mut block.a).desired_width(90.0));
            mark(&a, 0);
            changed |= a.changed();
            ui.label("台词");
            let b = ui.add(
                egui::TextEdit::singleline(&mut block.b)
                    .hint_text("要显示的对白")
                    .desired_width(f32::INFINITY),
            );
            mark(&b, 1);
            changed |= b.changed();
        }
        Kind::Background => {
            ui.label("图片");
            let a = ui.add(
                egui::TextEdit::singleline(&mut block.a)
                    .hint_text("bg.png（留空表示关闭背景）")
                    .desired_width(f32::INFINITY),
            );
            mark(&a, 0);
            changed |= a.changed();
        }
        Kind::Portrait => {
            ui.label("图片");
            let a = ui.add(
                egui::TextEdit::singleline(&mut block.a)
                    .hint_text("logo.png")
                    .desired_width(220.0),
            );
            mark(&a, 0);
            changed |= a.changed();
            ui.label("槽位 1-5");
            let b = ui.add(egui::TextEdit::singleline(&mut block.b).desired_width(60.0));
            mark(&b, 1);
            changed |= b.changed();
        }
        Kind::Music => {
            ui.label("音乐");
            let a = ui.add(
                egui::TextEdit::singleline(&mut block.a)
                    .hint_text("bg.mp3（留空停止音乐）")
                    .desired_width(f32::INFINITY),
            );
            mark(&a, 0);
            changed |= a.changed();
        }
        Kind::Choice => {
            ui.label("选项");
            let c = ui.add(
                egui::TextEdit::singleline(&mut block.c)
                    .hint_text("接受:accept|拒绝:refuse")
                    .desired_width(f32::INFINITY),
            );
            mark(&c, 2);
            changed |= c.changed();
        }
        Kind::Label => {
            ui.label("标签名");
            let a = ui.add(
                egui::TextEdit::singleline(&mut block.a)
                    .hint_text("chapter2")
                    .desired_width(180.0),
            );
            mark(&a, 0);
            changed |= a.changed();
        }
        Kind::Jump => {
            ui.label("跳到标签");
            let a = ui.add(
                egui::TextEdit::singleline(&mut block.a)
                    .hint_text("index")
                    .desired_width(180.0),
            );
            mark(&a, 0);
            changed |= a.changed();
        }
        Kind::Sleep => {
            ui.label("等待秒数");
            let a = ui.add(egui::TextEdit::singleline(&mut block.a).desired_width(70.0));
            mark(&a, 0);
            changed |= a.changed();
        }
        Kind::Raw => {
            let b = ui.add(
                egui::TextEdit::multiline(&mut block.b)
                    .hint_text("直接写一行剧本，例如 if score >= 10: good_end")
                    .desired_width(f32::INFINITY)
                    .desired_rows(2),
            );
            mark(&b, 1);
            changed |= b.changed();
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogue_roundtrip() {
        let block = Block::from_line("嘉豪:你好");
        assert_eq!(block.kind, Kind::Dialogue);
        assert_eq!(block.to_line(), "嘉豪:你好");
    }

    #[test]
    fn commands_roundtrip() {
        for line in [
            "bg:bg.png",
            "img:logo.png:3",
            "music:bg.mp3",
            "load:index",
            "sleep:2",
            "[chapter2]",
            "choose:接受:accept|拒绝:refuse",
        ] {
            assert_eq!(Block::from_line(line).to_line(), line, "{line}");
        }
    }

    #[test]
    fn raw_lines_are_preserved() {
        let line = "if score >= 10: good_end";
        let block = Block::from_line(line);
        assert_eq!(block.kind, Kind::Raw);
        assert_eq!(block.to_line(), line);
    }

    #[test]
    fn blocks_text_roundtrip_keeps_order() {
        let text = "bg:bg.png\n系统:第一句\nload:index\n";
        assert_eq!(blocks_to_text(&text_to_blocks(text)), text);
    }
}
