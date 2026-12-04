//! 内容编辑器：文本编辑 + 单列拼图画布。
//!
//! 顶部：模式切换与游戏设置；左上：模块面板；左下：文件管理（含图片预览）；
//! 右侧：单列拼图区（无上限高度，右侧快速滚动条）。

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
const TEXT_SIZE: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Text,
    Canvas,
}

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

    fn icon(self) -> &'static str {
        match self {
            Kind::Dialogue => "💬",
            Kind::Background => "🖼",
            Kind::Portrait => "👤",
            Kind::Music => "🎵",
            Kind::Choice => "❓",
            Kind::Label => "🏷",
            Kind::Jump => "↪",
            Kind::Sleep => "⏱",
            Kind::Raw => "✎",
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

impl Default for Kind {
    fn default() -> Self {
        Kind::Dialogue
    }
}

#[derive(Clone, Default)]
struct Block {
    kind: Kind,
    a: String,
    b: String,
    c: String,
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
                if self.c.trim().is_empty() {
                    format!("{speaker}:{}", self.b)
                } else {
                    format!("{speaker}:{}:{}", self.b, self.c.trim())
                }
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
        for (prefix, kind) in [
            ("bg:", Kind::Background),
            ("music:", Kind::Music),
            ("load:", Kind::Jump),
            ("sleep:", Kind::Sleep),
            ("choose:", Kind::Choice),
        ] {
            if let Some(rest) = text.strip_prefix(prefix) {
                block.kind = kind;
                if kind == Kind::Choice {
                    block.c = rest.to_string();
                } else {
                    block.a = rest.to_string();
                }
                return block;
            }
        }
        if let Some(rest) = text.strip_prefix("img:") {
            block.kind = Kind::Portrait;
            let mut parts = rest.splitn(2, ':');
            block.a = parts.next().unwrap_or("").to_string();
            block.b = parts.next().unwrap_or("").to_string();
            return block;
        }
        if let Some((speaker, rest)) = text.split_once(':') {
            if !speaker.contains(' ') && !speaker.contains('=') {
                let mut parts = rest.splitn(2, ':');
                block.kind = Kind::Dialogue;
                block.a = speaker.to_string();
                block.b = parts.next().unwrap_or("").to_string();
                block.c = parts.next().unwrap_or("").to_string();
                return block;
            }
        }
        block.kind = Kind::Raw;
        block.b = text.to_string();
        block
    }

    /// 拼图上显示的完整信息。
    fn summary(&self) -> String {
        match self.kind {
            Kind::Dialogue => {
                let speaker = if self.a.trim().is_empty() { "旁白" } else { self.a.trim() };
                if self.c.trim().is_empty() {
                    format!("{speaker}：{}", self.b)
                } else {
                    format!("{speaker}：{}\n配音：{}", self.b, self.c)
                }
            }
            Kind::Background => {
                if self.a.trim().is_empty() {
                    "关闭背景".into()
                } else {
                    format!("背景：{}", self.a)
                }
            }
            Kind::Portrait => {
                if self.a.trim().is_empty() {
                    "关闭立绘".into()
                } else {
                    format!("立绘：{} · 槽位 {}", self.a, if self.b.is_empty() { "?" } else { &self.b })
                }
            }
            Kind::Music => {
                if self.a.trim().is_empty() {
                    "停止音乐".into()
                } else {
                    format!("音乐：{}", self.a)
                }
            }
            Kind::Choice => format!("选项：{}", self.c.replace('|', "\n")),
            Kind::Label => format!("[{}]", self.a),
            Kind::Jump => format!("跳转到 [{}]", self.a),
            Kind::Sleep => format!("等待 {} 秒", self.a),
            Kind::Raw => self.b.clone(),
        }
    }
}

/// 拖放负载：从模块面板拖入，或在拼图里拖动排序。
#[derive(Clone)]
enum DropPayload {
    New(Block),
    Move(usize),
}

struct Draft {
    block: Block,
    index: Option<usize>,
}

#[derive(Default, Clone, Copy)]
struct CardAction {
    edit: bool,
    remove: bool,
}

/// 一块拼图的内容，返回点了哪个按钮。
fn card_body(ui: &mut egui::Ui, block: &Block, color: Color32) -> CardAction {
    let mut action = CardAction::default();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} {}", block.kind.icon(), block.kind.label()))
                .size(TEXT_SIZE)
                .strong()
                .color(color),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(egui::Button::new(
                    RichText::new("删除").size(11.0).color(DANGER),
                ))
                .clicked()
            {
                action.remove = true;
            }
            if ui
                .add(egui::Button::new(RichText::new("属性").size(11.0)))
                .clicked()
            {
                action.edit = true;
            }
        });
    });
    ui.label(RichText::new(block.summary()).size(TEXT_SIZE).color(INK));
    ui.label(
        RichText::new(block.to_line())
            .size(10.0)
            .color(Color32::from_rgb(96, 112, 126)),
    );
    action
}

struct Preview {
    name: String,
    texture: egui::TextureHandle,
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
    draft: Option<Draft>,
    show_settings: bool,
    show_help: bool,
    scroll: f32,
    preview: Option<Preview>,
}

impl EditorApp {
    pub fn new(root: PathBuf, ctx: &egui::Context) -> Self {
        #[cfg(target_os = "android")]
        ctx.set_zoom_factor(0.82);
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
            mode: Mode::Canvas,
            text,
            blocks,
            dirty: false,
            status: "就绪：把左上角模块拖到右边，或直接写文本".into(),
            new_file_name: String::new(),
            draft: None,
            show_settings: false,
            show_help: false,
            scroll: 0.0,
            preview: None,
        }
    }

    fn file_path(&self) -> Option<PathBuf> {
        self.files.get(self.selected).cloned()
    }

    fn save(&mut self) {
        if let Some(path) = self.file_path() {
            let content = if self.mode == Mode::Canvas {
                blocks_to_text(&self.blocks)
            } else {
                self.text.clone()
            };
            match std::fs::write(&path, content.as_bytes()) {
                Ok(()) => {
                    if self.mode == Mode::Canvas {
                        self.text = content;
                    }
                    self.dirty = false;
                    self.status = format!("已保存 {}", display_name(&path));
                }
                Err(error) => self.status = format!("保存失败：{error}"),
            }
        } else {
            self.status = "还没有剧情文件".into();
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

    fn sync_blocks_from_text(&mut self) {
        self.blocks = text_to_blocks(&self.text);
        self.dirty = true;
        self.status = format!("已从文本载入 {} 个模块", self.blocks.len());
    }

    fn sync_text_from_blocks(&mut self) {
        self.text = blocks_to_text(&self.blocks);
        self.dirty = true;
        self.status = "已生成文本，记得保存".into();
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
        self.scroll = 0.0;
        self.status = format!("打开 {}", display_name(&self.files[index]));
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
        let label = name.trim_end_matches(".ng");
        let template = format!("# {name}\n\n[{label}]\n系统:新的剧情开始了。\n");
        if let Err(error) = std::fs::write(&path, template) {
            self.status = format!("创建失败：{error}");
            return;
        }
        self.files.push(path.clone());
        self.files.sort();
        let index = self
            .files
            .iter()
            .position(|file| file == &path)
            .unwrap_or(0);
        self.select_file(index);
        self.status = format!("已创建 {name}");
    }

    fn labels(&self) -> Vec<String> {
        let mut labels: Vec<String> = Vec::new();
        let mut collect = |text: &str| {
            for line in text.lines() {
                let line = line.trim();
                if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                    if !name.is_empty() && !labels.iter().any(|item| item == name) {
                        labels.push(name.to_string());
                    }
                }
            }
        };
        collect(&self.text);
        for file in &self.files {
            if let Ok(content) = std::fs::read_to_string(file) {
                collect(&content);
            }
        }
        labels.sort();
        labels
    }

    fn insert_draft(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        match draft.index {
            Some(index) => {
                if index < self.blocks.len() {
                    self.blocks[index] = draft.block;
                }
            }
            None if self.mode == Mode::Text => {
                self.text.push_str(&draft.block.to_line());
                self.text.push('\n');
            }
            None => self.blocks.push(draft.block),
        }
        self.dirty = true;
        self.status = "已插入模块".into();
    }

    fn open_preview(&mut self, ctx: &egui::Context, folder: &str, name: &str) {
        let path = self.root.join("assets").join(folder).join(name);
        let Ok(bytes) = std::fs::read(&path) else {
            self.status = format!("无法读取 {name}");
            return;
        };
        match image::load_from_memory(&bytes) {
            Ok(decoded) => {
                let rgba = decoded.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                let texture = ctx.load_texture(
                    format!("preview-{folder}-{name}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.preview = Some(Preview {
                    name: name.to_string(),
                    texture,
                });
            }
            Err(_) => self.status = format!("{name} 不是可预览的图片"),
        }
    }
}

impl Drop for EditorApp {
    fn drop(&mut self) {
        if self.dirty {
            self.save();
        }
    }
}

impl eframe::App for EditorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.override_text_color = Some(INK);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = CARD;
        style.spacing.item_spacing = egui::vec2(7.0, 7.0);
        ctx.set_style(style);

        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::S)) {
            self.save();
        }

        egui::TopBottomPanel::top("editor_top")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(8))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ngal-gui").size(18.0).strong().color(ACCENT));
                    ui.label(RichText::new("编辑器").size(12.0).color(MUTED));
                    ui.add_space(6.0);
                    if ui
                        .add(egui::Button::new("文本").selected(self.mode == Mode::Text))
                        .clicked()
                    {
                        self.mode = Mode::Text;
                    }
                    if ui
                        .add(egui::Button::new("拼图").selected(self.mode == Mode::Canvas))
                        .clicked()
                    {
                        self.mode = Mode::Canvas;
                    }
                    if ui
                        .add(egui::Button::new("游戏设置").selected(self.show_settings))
                        .clicked()
                    {
                        self.show_settings = !self.show_settings;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("保存").color(Color32::from_rgb(12, 34, 28)),
                            )
                            .fill(ACCENT),
                        )
                        .clicked()
                    {
                        self.save();
                    }
                    if self.dirty {
                        ui.label(RichText::new("● 未保存").size(11.0).color(DANGER));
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

        let side_panel = egui::SidePanel::left("editor_left")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(8));
        let side_panel = if cfg!(target_os = "android") {
            side_panel.resizable(false).exact_width(196.0)
        } else {
            side_panel.resizable(true).default_width(230.0)
        };
        side_panel.show(ctx, |ui| {
            ui.label(RichText::new("添加模块").strong());
            let mut clicked: Option<Kind> = None;
            for pair in Kind::ALL.chunks(2) {
                ui.horizontal(|ui| {
                    for kind in pair {
                        let label =
                            RichText::new(format!("{} {}", kind.icon(), kind.label())).size(12.0);
                        let response = ui
                            .dnd_drag_source(
                                egui::Id::new(("palette", kind.label())),
                                DropPayload::New(kind.defaults()),
                                |ui| {
                                    ui.add_sized([90.0, 30.0], egui::Button::new(label));
                                },
                            )
                            .response;
                        if response.on_hover_text("拖到右边，或点击添加").clicked() {
                            clicked = Some(*kind);
                        }
                    }
                });
            }
            if let Some(kind) = clicked {
                self.draft = Some(Draft {
                    block: kind.defaults(),
                    index: None,
                });
            }

            ui.separator();
            ui.label(RichText::new("文件管理").strong());
            let mut pick_file: Option<usize> = None;
            for (index, file) in self.files.iter().enumerate() {
                if ui
                    .selectable_label(
                        index == self.selected,
                        RichText::new(format!("▤ {}", display_name(file))).size(12.0),
                    )
                    .clicked()
                {
                    pick_file = Some(index);
                }
            }
            if let Some(index) = pick_file {
                self.select_file(index);
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_file_name)
                        .hint_text("新建.ng")
                        .desired_width(112.0),
                );
                if ui.button("＋").on_hover_text("新建剧情文件").clicked() {
                    self.create_file();
                }
            });

            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("editor_files")
                .show(ui, |ui| {
                    for (folder, label) in [
                        ("portraits", "图片"),
                        ("music", "音乐"),
                        ("voices", "语音"),
                        ("videos", "视频"),
                        ("font", "字体"),
                        ("dialog", "剧情"),
                    ] {
                        let files = list_assets(&self.root, folder);
                        egui::CollapsingHeader::new(format!("{label}（{}）", files.len()))
                            .id_salt(folder)
                            .show(ui, |ui| {
                                if files.is_empty() {
                                    ui.label(RichText::new("空").size(11.0).color(MUTED));
                                }
                                for name in &files {
                                    let response = ui
                                        .dnd_drag_source(
                                            egui::Id::new(("asset", folder, name)),
                                            block_from_asset(folder, name)
                                                .map(DropPayload::New)
                                                .unwrap_or(DropPayload::New(Block::default())),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!("· {name}")).size(11.0),
                                                );
                                            },
                                        )
                                        .response;
                                    if response.clicked() {
                                        if is_image(name) {
                                            self.open_preview(ctx, folder, name);
                                        } else {
                                            ui.ctx().copy_text(format!("{folder}/{name}"));
                                            self.status =
                                                format!("已复制 {folder}/{name}");
                                        }
                                    }
                                }
                            });
                    }
                });
        });

        egui::TopBottomPanel::bottom("editor_status")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(5))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).size(11.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("Ctrl+S 保存")
                                .size(10.0)
                                .color(Color32::from_rgb(96, 112, 126)),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG).inner_margin(8))
            .show(ctx, |ui| match self.mode {
                Mode::Text => self.text_mode(ui),
                Mode::Canvas => self.canvas_mode(ui, ctx),
            });

        self.windows(ctx);
    }
}

impl EditorApp {
    fn text_mode(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("文本模式").strong());
            if ui.button("语法检查").clicked() {
                let parser = StoryParser::parse_content(&self.text);
                let labels = parser.label_map.len();
                let lines = self.text.lines().filter(|line| !line.trim().is_empty()).count();
                self.status = format!("语法检查通过：{labels} 个标签，{lines} 行");
            }
            if ui.button("拼图 → 文本").clicked() {
                self.sync_text_from_blocks();
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("editor_text")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let response = ui.add(
                    egui::TextEdit::multiline(&mut self.text)
                        .code_editor()
                        .desired_width(f32::INFINITY)
                        .desired_rows(30)
                        .hint_text("系统:你好\nbg:bg.png\nchoose:接受:accept|拒绝:refuse"),
                );
                if response.changed() {
                    self.dirty = true;
                }
            });
    }

    fn canvas_mode(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("拼图").strong());
            if ui.button("文本 → 拼图").clicked() {
                self.sync_blocks_from_text();
            }
            ui.label(
                RichText::new("把左边的模块拖到任意位置插入；点模块编辑属性")
                    .size(11.0)
                    .color(MUTED),
            );
        });

        let area = ui.available_rect_before_wrap();
        let scrollbar_width = 14.0;
        let content_width = (area.width() - scrollbar_width).max(160.0);
        let mut pending: Option<(usize, DropPayload)> = None;
        let mut open_index: Option<usize> = None;
        let mut remove_index: Option<usize> = None;

        let output = egui::ScrollArea::vertical()
            .id_salt("canvas_scroll")
            .auto_shrink([false, false])
            .vertical_scroll_offset(self.scroll)
            .show(ui, |ui| {
                ui.set_max_width(content_width);
                // 网格背景：随内容滚动，画在模块下面。
                let top = ui.cursor().top();
                let left = ui.cursor().left();
                let painter = ui.painter().with_clip_rect(ui.clip_rect());
                let grid = Color32::from_rgb(24, 31, 39);
                let mut x = left;
                while x < left + content_width {
                    painter.line_segment(
                        [egui::pos2(x, top), egui::pos2(x, top + 20000.0)],
                        egui::Stroke::new(1.0_f32, grid),
                    );
                    x += 32.0;
                }
                let mut y = top;
                while y < top + 20000.0 {
                    painter.line_segment(
                        [egui::pos2(left, y), egui::pos2(left + content_width, y)],
                        egui::Stroke::new(1.0_f32, grid),
                    );
                    y += 32.0;
                }
                let mut gap = |ui: &mut egui::Ui, index: usize| {
                    let (_, dropped) = ui.dnd_drop_zone::<DropPayload, _>(
                        egui::Frame::NONE,
                        |ui| {
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(content_width, 6.0),
                                egui::Sense::hover(),
                            );
                            if egui::DragAndDrop::has_any_payload(ui.ctx())
                                && ui.rect_contains_pointer(rect)
                            {
                                ui.painter().rect_filled(
                                    egui::Rect::from_center_size(
                                        rect.center(),
                                        egui::vec2(content_width, 3.0),
                                    ),
                                    1.5,
                                    ACCENT,
                                );
                            }
                        },
                    );
                    if let Some(payload) = dropped {
                        pending = Some((index, (*payload).clone()));
                    }
                };

                gap(ui, 0);
                for index in 0..self.blocks.len() {
                    let block = &self.blocks[index];
                    let color = kind_color(block.kind);
                    let frame = egui::Frame::NONE
                        .fill(CARD)
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(10, 8));
                    let touch = cfg!(target_os = "android");
                    let mut action = CardAction::default();
                    if touch {
                        // 手机上只有左侧手柄能拖动，避免滑动时误触排序。
                        frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.dnd_drag_source(
                                    egui::Id::new(("handle", index)),
                                    DropPayload::Move(index),
                                    |ui| {
                                        ui.label(
                                            RichText::new("⠿").size(16.0).color(MUTED),
                                        );
                                    },
                                );
                                ui.vertical(|ui| {
                                    action = card_body(ui, block, color);
                                });
                            });
                        });
                    } else {
                        let inner = ui.dnd_drag_source(
                            egui::Id::new(("block", index)),
                            DropPayload::Move(index),
                            |ui| {
                                frame.show(ui, |ui| {
                                    action = card_body(ui, block, color);
                                });
                            },
                        );
                        if inner.response.clicked() {
                            action.edit = true;
                        }
                    }
                    if action.edit {
                        open_index = Some(index);
                    }
                    if action.remove {
                        remove_index = Some(index);
                    }
                    gap(ui, index + 1);
                }

                if self.blocks.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("把左上角模块拖到这里开始")
                                .size(13.0)
                                .color(MUTED),
                        );
                    });
                }
                ui.add_space(40.0);
            });

        self.scroll = output.state.offset.y;
        let content_height = output.content_size.y;
        let view_height = output.inner_rect.height();
        let max_scroll = (content_height - view_height).max(0.0);

        // 右侧快速滚动条
        if max_scroll > 1.0 {
            let track = egui::Rect::from_min_max(
                egui::pos2(area.right() - scrollbar_width, area.top()),
                area.right_bottom(),
            );
            ui.painter()
                .rect_filled(track, 4.0, Color32::from_rgb(24, 31, 39));
            let ratio = (view_height / content_height).clamp(0.05, 1.0);
            let thumb_height = (view_height * ratio).max(28.0);
            let travel = view_height - thumb_height;
            let progress = if max_scroll > 0.0 {
                (self.scroll / max_scroll).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let thumb = egui::Rect::from_min_size(
                egui::pos2(track.left() + 2.0, track.top() + travel * progress),
                egui::vec2(scrollbar_width - 4.0, thumb_height),
            );
            ui.painter()
                .rect_filled(thumb, 4.0, ACCENT.gamma_multiply(0.75));
            let response = ui.interact(
                track,
                egui::Id::new("canvas_scrollbar"),
                egui::Sense::click_and_drag(),
            );
            if response.dragged() || response.clicked() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    let local = (pointer.y - track.top() - thumb_height * 0.5).clamp(0.0, travel);
                    let new_progress = if travel > 0.0 { local / travel } else { 0.0 };
                    self.scroll = new_progress * max_scroll;
                    ctx.request_repaint();
                }
            }
        }

        if let Some(index) = remove_index {
            if index < self.blocks.len() {
                self.blocks.remove(index);
                self.dirty = true;
                self.status = "已删除模块".into();
            }
        }
        if let Some(index) = open_index {
            if index < self.blocks.len() {
                self.draft = Some(Draft {
                    block: self.blocks[index].clone(),
                    index: Some(index),
                });
            }
        }
        if let Some((gap_index, payload)) = pending {
            match payload {
                DropPayload::Move(from) => {
                    if from < self.blocks.len() {
                        let block = self.blocks.remove(from);
                        let target = if from < gap_index {
                            gap_index.saturating_sub(1).min(self.blocks.len())
                        } else {
                            gap_index.min(self.blocks.len())
                        };
                        self.blocks.insert(target, block);
                        self.dirty = true;
                        self.status = "已调整顺序".into();
                    }
                }
                DropPayload::New(block) => {
                    let target = gap_index.min(self.blocks.len());
                    self.status = format!("已添加{}", block.kind.label());
                    let draft_block = block.clone();
                    self.blocks.insert(target, block);
                    self.dirty = true;
                    // 拖进来后直接打开属性，方便马上选素材。
                    self.draft = Some(Draft {
                        block: draft_block,
                        index: Some(target),
                    });
                }
            }
        }
    }

    fn windows(&mut self, ctx: &egui::Context) {
        if self.show_settings {
            let mut open = true;
            let mut save_game = false;
            egui::Window::new("游戏设置")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |ui| {
                    ui.label("标题");
                    if ui.text_edit_singleline(&mut self.game.title).changed() {
                        self.game_dirty = true;
                    }
                    ui.label("Logo（图片）");
                    if asset_combo(ui, "logo", &self.root, "portraits", &mut self.game.logo) {
                        self.game_dirty = true;
                    }
                    ui.label("菜单背景");
                    if asset_combo(ui, "bg", &self.root, "portraits", &mut self.game.background) {
                        self.game_dirty = true;
                    }
                    ui.label("默认 BGM");
                    if asset_combo(ui, "bgm", &self.root, "music", &mut self.game.bgm) {
                        self.game_dirty = true;
                    }
                    ui.label("入口剧情");
                    if asset_combo(ui, "index", &self.root, "dialog", &mut self.game.index) {
                        self.game_dirty = true;
                    }
                    ui.label("主菜单布局（1-5）");
                    ui.horizontal(|ui| {
                        for layout in 1..=5 {
                            if ui
                                .selectable_label(
                                    self.game.menu_layout == layout,
                                    format!("{layout}"),
                                )
                                .clicked()
                            {
                                self.game.menu_layout = layout;
                                self.game_dirty = true;
                            }
                        }
                    });
                    ui.label("字体（assets/font 文件名，可留空）");
                    if ui.text_edit_singleline(&mut self.game.font).changed() {
                        self.game_dirty = true;
                    }
                    if ui.button("保存游戏设置").clicked() {
                        save_game = true;
                    }
                });
            if save_game {
                self.game_dirty = true;
                self.save();
                self.status = "游戏设置已保存".into();
            }
            self.show_settings = open;
        }

        if self.show_help {
            let mut open = true;
            egui::Window::new("编辑器帮助")
                .open(&mut open)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("拼图：单列排列，拖左边的模块进来，拖卡片调整顺序。");
                    ui.label("点卡片或 ✎ 修改属性：图片、音乐、配音、标签都可以选。");
                    ui.label("文本：点左边模块会追加一行，再直接改文字。");
                    ui.label("右侧细条是快速滚动条，可以直接拖到你想要的位置。");
                });
            self.show_help = open;
        }

        if let Some(preview) = &self.preview {
            let mut open = true;
            egui::Window::new(format!("预览：{}", preview.name))
                .open(&mut open)
                .resizable(true)
                .default_size([520.0, 360.0])
                .show(ctx, |ui| {
                    let size = preview.texture.size_vec2();
                    ui.add(
                        egui::Image::new(&preview.texture)
                            .max_size(egui::vec2(760.0, 520.0)),
                    );
                    ui.label(
                        RichText::new(format!("{} × {}", size.x as u32, size.y as u32))
                            .size(11.0)
                            .color(MUTED),
                    );
                });
            if !open {
                self.preview = None;
            }
        }

        if let Some(mut draft) = self.draft.take() {
            let mut open = true;
            let mut confirm = false;
            let mut cancel = false;
            let mut remove = false;
            let labels = self.labels();
            egui::Window::new(if draft.index.is_some() {
                "模块属性"
            } else {
                "添加模块"
            })
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "{} {}",
                        draft.block.kind.icon(),
                        draft.block.kind.label()
                    ))
                    .strong()
                    .color(kind_color(draft.block.kind)),
                );
                block_props(ui, &mut draft.block, &self.root, &labels);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if draft.index.is_some() {
                                    "保存修改"
                                } else {
                                    "添加"
                                })
                                .color(Color32::from_rgb(12, 34, 28)),
                            )
                            .fill(ACCENT),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                    if ui.button("取消").clicked() {
                        cancel = true;
                    }
                    if draft.index.is_some() && ui.button("删除").clicked() {
                        remove = true;
                    }
                });
            });

            if remove {
                if let Some(index) = draft.index {
                    if index < self.blocks.len() {
                        self.blocks.remove(index);
                        self.dirty = true;
                    }
                }
            } else if confirm {
                self.draft = Some(draft);
                self.insert_draft();
            } else if !cancel && open {
                self.draft = Some(draft);
            }
        }
    }
}

fn block_props(ui: &mut egui::Ui, block: &mut Block, root: &Path, labels: &[String]) {
    match block.kind {
        Kind::Dialogue => {
            ui.label("说话人");
            ui.text_edit_singleline(&mut block.a);
            ui.label("台词");
            ui.add(
                egui::TextEdit::multiline(&mut block.b)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            ui.label("配音（可选）");
            asset_combo(ui, "voice", root, "voices", &mut block.c);
        }
        Kind::Background => {
            ui.label("背景图片");
            asset_combo(ui, "bgp", root, "portraits", &mut block.a);
            ui.label(RichText::new("留空 = 关闭背景").size(11.0).color(MUTED));
        }
        Kind::Portrait => {
            ui.label("立绘图片");
            asset_combo(ui, "img", root, "portraits", &mut block.a);
            ui.label("槽位");
            ui.horizontal(|ui| {
                for slot in 1..=5 {
                    if ui
                        .selectable_label(block.b == slot.to_string(), slot.to_string())
                        .clicked()
                    {
                        block.b = slot.to_string();
                    }
                }
            });
        }
        Kind::Music => {
            ui.label("音乐");
            asset_combo(ui, "music", root, "music", &mut block.a);
            ui.label(RichText::new("留空 = 停止音乐").size(11.0).color(MUTED));
        }
        Kind::Choice => {
            ui.label("每行一个选项：文字:目标标签");
            ui.add(
                egui::TextEdit::multiline(&mut block.c)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("接受:accept\n拒绝:refuse"),
            );
            if !labels.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for label in labels.iter().take(10) {
                        if ui.small_button(label.as_str()).clicked() {
                            let mut line = block.c.clone();
                            if !line.is_empty() && !line.ends_with('|') {
                                line.push('|');
                            }
                            line.push_str(&format!("选项:{}", label));
                            block.c = line;
                        }
                    }
                });
            }
        }
        Kind::Label => {
            ui.label("标签名");
            ui.text_edit_singleline(&mut block.a);
        }
        Kind::Jump => {
            ui.label("跳到的标签");
            ui.add(egui::TextEdit::singleline(&mut block.a).desired_width(150.0));
            ui.horizontal_wrapped(|ui| {
                for label in labels.iter().take(10) {
                    if ui.small_button(label.as_str()).clicked() {
                        block.a = label.clone();
                    }
                }
            });
        }
        Kind::Sleep => {
            let mut seconds: f32 = block.a.trim().parse().unwrap_or(2.0);
            if ui
                .add(egui::DragValue::new(&mut seconds).speed(0.1).range(0.0..=60.0))
                .changed()
            {
                block.a = format!("{seconds}");
            }
        }
        Kind::Raw => {
            ui.label("直接写一行剧本");
            ui.add(
                egui::TextEdit::multiline(&mut block.b)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        }
    }
}

fn asset_combo(ui: &mut egui::Ui, id: &str, root: &Path, folder: &str, value: &mut String) -> bool {
    let files = list_assets(root, folder);
    let mut changed = false;
    let current = if value.trim().is_empty() {
        "（空）".to_string()
    } else {
        value.clone()
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .width(220.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(value.is_empty(), "（空）").clicked() {
                value.clear();
                changed = true;
            }
            for name in &files {
                if ui.selectable_label(value == name, name).clicked() {
                    *value = name.clone();
                    changed = true;
                }
            }
        });
    changed
}

fn block_from_asset(folder: &str, name: &str) -> Option<Block> {
    let mut block = Block::default();
    match folder {
        "portraits" => {
            block.kind = Kind::Portrait;
            block.a = name.to_string();
            block.b = "3".into();
        }
        "music" => {
            block.kind = Kind::Music;
            block.a = name.to_string();
        }
        "videos" => {
            block.kind = Kind::Raw;
            block.b = format!("video:{name}");
        }
        "voices" => {
            block.kind = Kind::Dialogue;
            block.c = name.to_string();
        }
        _ => return None,
    }
    Some(block)
}

fn is_image(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif"]
        .iter()
        .any(|ext| lower.ends_with(ext))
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

fn kind_color(kind: Kind) -> Color32 {
    match kind {
        Kind::Dialogue => Color32::from_rgb(112, 224, 178),
        Kind::Background => Color32::from_rgb(110, 170, 240),
        Kind::Portrait => Color32::from_rgb(200, 150, 240),
        Kind::Music => Color32::from_rgb(240, 190, 110),
        Kind::Choice => Color32::from_rgb(240, 140, 140),
        Kind::Label => Color32::from_rgb(150, 200, 240),
        Kind::Jump => Color32::from_rgb(120, 210, 210),
        Kind::Sleep => Color32::from_rgb(180, 180, 200),
        Kind::Raw => Color32::from_rgb(150, 160, 170),
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("剧情")
        .to_string()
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
    fn dialogue_with_voice_roundtrip() {
        let block = Block::from_line("系统:你好用户:hello.mp3");
        assert_eq!(block.kind, Kind::Dialogue);
        assert_eq!(block.c, "hello.mp3");
        assert_eq!(block.to_line(), "系统:你好用户:hello.mp3");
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
