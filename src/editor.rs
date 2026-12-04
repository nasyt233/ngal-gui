//! 内容编辑器：文本编辑 + 画布拼图。
//!
//! 布局：顶部是模式切换与游戏设置；左上模块面板，左下文件管理；
//! 右侧是画布（可缩放）或文本编辑区。模块属性在弹窗里选图片/音乐/语音/标签。

use crate::config::{GameConfig, GAME_CONFIG_PATH};
use crate::defaults;
use crate::fonts;
use crate::parser::StoryParser;
use eframe::egui::{self, Color32, RichText, Stroke};
use std::path::{Path, PathBuf};

const BG: Color32 = Color32::from_rgb(16, 21, 28);
const CARD: Color32 = Color32::from_rgb(26, 34, 44);
const INK: Color32 = Color32::from_rgb(232, 238, 243);
const MUTED: Color32 = Color32::from_rgb(138, 154, 168);
const ACCENT: Color32 = Color32::from_rgb(112, 224, 178);
const DANGER: Color32 = Color32::from_rgb(226, 128, 110);

const CARD_W: f32 = 250.0;
const CARD_H: f32 = 86.0;
const CANVAS_W: f32 = 1600.0;
const CANVAS_H: f32 = 1200.0;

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
    /// 说话人 / 文件名 / 标签 / 秒数
    a: String,
    /// 台词 / 槽位
    b: String,
    /// 语音 / 选项串
    c: String,
    /// 画布坐标
    pos: egui::Pos2,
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
}

/// 正在编辑/新建的模块，对应属性弹窗。
struct Draft {
    block: Block,
    /// Some = 修改已有模块；None = 新增。
    index: Option<usize>,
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
    zoom: f32,
    draft: Option<Draft>,
    show_settings: bool,
    show_help: bool,
    canvas_pointer: egui::Pos2,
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
            status: "就绪：点左上角模块添加，或直接写文本".into(),
            new_file_name: String::new(),
            zoom: 0.9,
            draft: None,
            show_settings: false,
            show_help: false,
            canvas_pointer: egui::Pos2::ZERO,
        }
    }

    fn file_path(&self) -> Option<PathBuf> {
        self.files.get(self.selected).cloned()
    }

    fn save(&mut self) {
        if let Some(path) = self.file_path() {
            let content = if self.mode == Mode::Canvas {
                blocks_to_text(&self.ordered_blocks())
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

    fn ordered_blocks(&self) -> Vec<Block> {
        let mut blocks = self.blocks.clone();
        blocks.sort_by(|a, b| {
            a.pos
                .y
                .total_cmp(&b.pos.y)
                .then(a.pos.x.total_cmp(&b.pos.x))
        });
        blocks
    }

    fn sync_blocks_from_text(&mut self) {
        self.blocks = text_to_blocks(&self.text);
        self.dirty = true;
        self.status = format!("已从文本载入 {} 个模块", self.blocks.len());
    }

    fn sync_text_from_blocks(&mut self) {
        self.text = blocks_to_text(&self.ordered_blocks());
        self.dirty = true;
        self.status = "已按画布顺序生成文本，记得保存".into();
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
        let mut push_text = |text: &str| {
            for line in text.lines() {
                let line = line.trim();
                if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                    if !name.is_empty() && !labels.iter().any(|item| item == name) {
                        labels.push(name.to_string());
                    }
                }
            }
        };
        push_text(&self.text);
        for file in &self.files {
            if let Ok(content) = std::fs::read_to_string(file) {
                push_text(&content);
            }
        }
        labels.sort();
        labels
    }

    fn insert_draft(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let mut block = draft.block;
        match draft.index {
            Some(index) => {
                if index < self.blocks.len() {
                    block.pos = self.blocks[index].pos;
                    self.blocks[index] = block;
                }
            }
            None if self.mode == Mode::Text => {
                self.text.push_str(&block.to_line());
                self.text.push('\n');
            }
            None => {
                block.pos = self.next_position();
                self.blocks.push(block);
            }
        }
        self.dirty = true;
        self.status = "已插入模块".into();
    }

    fn next_position(&self) -> egui::Pos2 {
        if self.canvas_pointer != egui::Pos2::ZERO {
            return egui::pos2(
                (self.canvas_pointer.x - 60.0).max(0.0),
                (self.canvas_pointer.y - 30.0).max(0.0),
            );
        }
        let count = self.blocks.len();
        egui::pos2(40.0 + (count % 3) as f32 * 280.0, 40.0 + (count / 3) as f32 * 120.0)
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
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        ctx.set_style(style);

        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::S)) {
            self.save();
        }

        egui::TopBottomPanel::top("editor_top")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(10))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ngal-gui").size(20.0).strong().color(ACCENT));
                    ui.label(RichText::new("编辑器").size(13.0).color(MUTED));
                    ui.add_space(8.0);
                    if ui
                        .add(egui::Button::new("文本编辑").selected(self.mode == Mode::Text))
                        .clicked()
                    {
                        self.mode = Mode::Text;
                    }
                    if ui
                        .add(egui::Button::new("画布").selected(self.mode == Mode::Canvas))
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
                    ui.add_space(6.0);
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

        let side_panel = egui::SidePanel::left("editor_left")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(10));
        let side_panel = if cfg!(target_os = "android") {
            side_panel.resizable(false).exact_width(228.0)
        } else {
            side_panel.resizable(true).default_width(250.0)
        };
        side_panel.show(ctx, |ui| {
                ui.label(RichText::new("添加模块").strong());
                ui.label(
                    RichText::new("点一下就会放到画布或插入文本")
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add_space(4.0);
                let mut picked: Option<Kind> = None;
                for pair in Kind::ALL.chunks(2) {
                    ui.horizontal(|ui| {
                        for kind in pair {
                            let label = RichText::new(format!("{} {}", kind.icon(), kind.label()))
                                .size(13.0);
                            if ui
                                .add_sized([102.0, 34.0], egui::Button::new(label))
                                .clicked()
                            {
                                picked = Some(*kind);
                            }
                        }
                    });
                }
                if let Some(kind) = picked {
                    self.draft = Some(Draft {
                        block: kind.defaults(),
                        index: None,
                    });
                }

                ui.separator();
                ui.label(RichText::new("文件管理").strong());

                ui.horizontal(|ui| {
                    ui.label(RichText::new("标题").size(11.0).color(MUTED));
                });
                if ui.text_edit_singleline(&mut self.game.title).changed() {
                    self.game_dirty = true;
                }

                let mut pick_file: Option<usize> = None;
                for (index, file) in self.files.iter().enumerate() {
                    if ui
                        .selectable_label(
                            index == self.selected,
                            RichText::new(format!("▤ {}", display_name(file))).size(13.0),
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
                            .hint_text("新建剧情.ng")
                            .desired_width(130.0),
                    );
                    if ui.button("＋").on_hover_text("新建剧情文件").clicked() {
                        self.create_file();
                    }
                });

                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("editor_files")
                    .max_height(ui.available_height() - 6.0)
                    .show(ui, |ui| {
                        for (folder, label) in [
                            ("portraits", "图片 / 立绘"),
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
                                        let text =
                                            RichText::new(format!("· {name}")).size(12.0);
                                        let response = ui
                                            .dnd_drag_source(
                                                egui::Id::new(("asset", folder, name)),
                                                AssetPayload {
                                                    folder: folder.to_string(),
                                                    name: name.clone(),
                                                },
                                                |ui| {
                                                    ui.label(text);
                                                },
                                            )
                                            .response;
                                        if response.on_hover_text("拖到画布添加模块").clicked()
                                        {
                                            ui.ctx()
                                                .copy_text(format!("{folder}/{name}"));
                                            self.status =
                                                format!("已复制 {folder}/{name}");
                                        }
                                    }
                                });
                        }
                    });
            });

        egui::TopBottomPanel::bottom("editor_status")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(6))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} · Ctrl+S 保存",
                                display_name(
                                    self.files.get(self.selected).map(PathBuf::as_path).unwrap_or(Path::new(""))
                                )
                            ))
                            .size(11.0)
                            .color(Color32::from_rgb(96, 112, 126)),
                        );
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG).inner_margin(10))
            .show(ctx, |ui| match self.mode {
                Mode::Text => self.text_mode(ui),
                Mode::Canvas => self.canvas_mode(ui),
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
            if ui.button("画布 → 文本").clicked() {
                self.sync_text_from_blocks();
            }
            ui.label(
                RichText::new("点左上角模块，会按你的选择追加一行")
                    .size(12.0)
                    .color(MUTED),
            );
        });
        ui.add_space(4.0);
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

    fn canvas_mode(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("画布").strong());
            ui.label(RichText::new("拖动卡片；滚轮/双指缩放").size(12.0).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋").on_hover_text("放大").clicked() {
                    self.zoom = (self.zoom * 1.15).min(2.0);
                }
                ui.label(
                    RichText::new(format!("{:.0}%", self.zoom * 100.0))
                        .size(12.0)
                        .color(MUTED),
                );
                if ui.button("－").on_hover_text("缩小").clicked() {
                    self.zoom = (self.zoom / 1.15).max(0.4);
                }
                if ui.button("适应").clicked() {
                    self.zoom = 0.9;
                }
                if ui.button("文本 → 画布").clicked() {
                    self.sync_blocks_from_text();
                }
            });
        });
        ui.add_space(4.0);

        let mut dragged: Option<(usize, egui::Vec2)> = None;
        let mut opened: Option<usize> = None;
        let mut dropped_asset: Option<(AssetPayload, egui::Pos2)> = None;
        let zoom = self.zoom;

        egui::ScrollArea::both()
            .id_salt("canvas_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let size = egui::vec2(CANVAS_W * zoom, CANVAS_H * zoom);
                let (inner, dropped) =
                    ui.dnd_drop_zone::<AssetPayload, _>(egui::Frame::NONE, |ui| {
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        let painter = ui.painter().with_clip_rect(rect);
                        painter.rect_filled(rect, 0.0, Color32::from_rgb(13, 17, 23));
                        let grid = Color32::from_rgb(24, 31, 39);
                        let step = 40.0 * zoom;
                        let mut x = rect.left();
                        while x < rect.right() {
                            painter.line_segment(
                                [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
                                Stroke::new(1.0_f32, grid),
                            );
                            x += step;
                        }
                        let mut y = rect.top();
                        while y < rect.bottom() {
                            painter.line_segment(
                                [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
                                Stroke::new(1.0_f32, grid),
                            );
                            y += step;
                        }

                        // 连线：按脚本顺序连起来，方便看懂流程。
                        let order = {
                            let mut indices: Vec<usize> = (0..self.blocks.len()).collect();
                            indices.sort_by(|a, b| {
                                self.blocks[*a]
                                    .pos
                                    .y
                                    .total_cmp(&self.blocks[*b].pos.y)
                                    .then(self.blocks[*a].pos.x.total_cmp(&self.blocks[*b].pos.x))
                            });
                            indices
                        };
                        for pair in order.windows(2) {
                            let from = self.blocks[pair[0]].pos;
                            let to = self.blocks[pair[1]].pos;
                            let start =
                                rect.min + (from.to_vec2() + egui::vec2(CARD_W * 0.5, CARD_H)) * zoom;
                            let end =
                                rect.min + (to.to_vec2() + egui::vec2(CARD_W * 0.5, 0.0)) * zoom;
                            painter.line_segment(
                                [start, end],
                                Stroke::new(1.5_f32, Color32::from_rgb(52, 72, 66)),
                            );
                        }

                        for index in 0..self.blocks.len() {
                            let block = &self.blocks[index];
                            let position = block.pos;
                            let card = egui::Rect::from_min_size(
                                rect.min + position.to_vec2() * zoom,
                                egui::vec2(CARD_W, CARD_H) * zoom,
                            );
                            let response = ui.interact(
                                card,
                                egui::Id::new(("canvas_card", index)),
                                egui::Sense::click_and_drag(),
                            );
                            if response.dragged() {
                                dragged = Some((index, response.drag_delta() / zoom));
                            }
                            if response.clicked() {
                                opened = Some(index);
                            }
                            let color = kind_color(block.kind);
                            painter.rect_filled(card, 10.0, CARD);
                            painter.rect_stroke(
                                card,
                                10.0,
                                Stroke::new(1.5_f32, color.gamma_multiply(0.8)),
                                egui::StrokeKind::Inside,
                            );
                            painter.rect_filled(
                                egui::Rect::from_min_size(
                                    card.min,
                                    egui::vec2(5.0, card.height()),
                                ),
                                3.0,
                                color,
                            );
                            let title_size = (14.0 * zoom).clamp(10.0, 22.0);
                            painter.text(
                                card.min + egui::vec2(14.0, 9.0) * zoom,
                                egui::Align2::LEFT_TOP,
                                format!("{} {}", block.kind.icon(), block.kind.label()),
                                egui::FontId::proportional(title_size),
                                color,
                            );
                            painter.text(
                                card.min + egui::vec2(14.0, 34.0) * zoom,
                                egui::Align2::LEFT_TOP,
                                summarize(block),
                                egui::FontId::proportional((12.0 * zoom).clamp(9.0, 18.0)),
                                MUTED,
                            );
                        }

                        let pointer = ui
                            .input(|input| input.pointer.hover_pos())
                            .map(|position| (position - rect.min.to_vec2()) / zoom)
                            .unwrap_or(egui::Pos2::ZERO);
                        (rect, pointer)
                    });
                if let Some(payload) = dropped {
                    dropped_asset = Some(((*payload).clone(), inner.inner.1));
                }
                if ui.input(|input| input.zoom_delta()) != 1.0
                    && ui.rect_contains_pointer(ui.max_rect())
                {
                    let delta = ui.input(|input| input.zoom_delta());
                    self.zoom = (self.zoom * delta).clamp(0.4, 2.0);
                }
            });

        if let Some((index, delta)) = dragged {
            if let Some(block) = self.blocks.get_mut(index) {
                block.pos += delta;
                block.pos.x = block.pos.x.clamp(0.0, CANVAS_W - CARD_W);
                block.pos.y = block.pos.y.clamp(0.0, CANVAS_H - CARD_H);
                self.dirty = true;
            }
        }
        if let Some(index) = opened {
            self.draft = Some(Draft {
                block: self.blocks[index].clone(),
                index: Some(index),
            });
        }
        if let Some((asset, position)) = dropped_asset {
            if let Some(block) = block_from_asset(&asset.folder, &asset.name) {
                self.draft = Some(Draft {
                    block: Block {
                        pos: position,
                        ..block
                    },
                    index: None,
                });
                self.canvas_pointer = position;
            } else {
                self.status = "这个素材不能直接生成模块".into();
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
                .show(ctx, |ui| {
                    ui.label("标题");
                    if ui.text_edit_singleline(&mut self.game.title).changed() {
                        self.game_dirty = true;
                    }
                    ui.label("Logo（assets/portraits）");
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
                    ui.add_space(6.0);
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
                    ui.label("画布：点左上角模块，在弹窗里选图片/音乐/语音/标签，确定后会放到画布。");
                    ui.label("拖动卡片摆位置，滚轮或双指缩放；保存时按从上到下、从左到右生成剧情。");
                    ui.label("文本：点模块会按你的选择追加一行，然后可以直接改文字。");
                    ui.label("左下文件管理：列出 assets 里的素材，拖到画布也能生成模块。");
                });
            self.show_help = open;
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
            .default_width(360.0)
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
                ui.add_space(4.0);
                block_props(ui, &mut draft.block, &self.root, &labels);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if draft.index.is_some() { "保存修改" } else { "添加到剧情" })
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

/// 属性编辑：按模块类型给出素材选择。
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
            ui.label("配音（可选，assets/voices）");
            asset_combo(ui, "voice", root, "voices", &mut block.c);
        }
        Kind::Background => {
            ui.label("背景图片（assets/portraits）");
            asset_combo(ui, "bgp", root, "portraits", &mut block.a);
            ui.label("留空并确定 = 关闭背景");
        }
        Kind::Portrait => {
            ui.label("立绘图片（assets/portraits）");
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
            ui.label("音乐（assets/music）");
            asset_combo(ui, "music", root, "music", &mut block.a);
            ui.label("留空并确定 = 停止音乐");
        }
        Kind::Choice => {
            ui.label("每行一个选项：显示文字:目标标签");
            ui.add(
                egui::TextEdit::multiline(&mut block.c)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("接受:accept\n拒绝:refuse"),
            );
            if !labels.is_empty() {
                ui.label(RichText::new("可用标签").size(11.0).color(MUTED));
                ui.horizontal_wrapped(|ui| {
                    for label in labels.iter().take(12) {
                        if ui.small_button(label).clicked() {
                            let text = block.c.trim();
                            let mut lines: Vec<String> = text
                                .split('|')
                                .filter(|line| !line.trim().is_empty())
                                .map(|line| line.to_string())
                                .collect();
                            lines.push(format!("选项:{}", label));
                            block.c = lines.join("|");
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
            ui.add(egui::TextEdit::singleline(&mut block.a).desired_width(160.0));
            if !labels.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for label in labels.iter().take(12) {
                        if ui.small_button(label).clicked() {
                            block.a = label.clone();
                        }
                    }
                });
            }
        }
        Kind::Sleep => {
            ui.label("等待秒数");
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

fn asset_combo(
    ui: &mut egui::Ui,
    id: &str,
    root: &Path,
    folder: &str,
    value: &mut String,
) -> bool {
    let files = list_assets(root, folder);
    let mut changed = false;
    let current = if value.trim().is_empty() {
        "（空）".to_string()
    } else {
        value.clone()
    };
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .width(240.0)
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

#[derive(Clone)]
struct AssetPayload {
    folder: String,
    name: String,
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

fn text_to_blocks(text: &str) -> Vec<Block> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter(|line| !line.trim().is_empty())
        .map(Block::from_line)
        .enumerate()
        .map(|(index, mut block)| {
            block.pos = egui::pos2(
                40.0 + (index % 3) as f32 * 280.0,
                40.0 + (index / 3) as f32 * 120.0,
            );
            block
        })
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

fn summarize(block: &Block) -> String {
    let line = block.to_line();
    let mut text: String = line.chars().take(30).collect();
    if line.chars().count() > 30 {
        text.push('…');
    }
    text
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
