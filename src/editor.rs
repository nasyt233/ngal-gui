//! 内容编辑器：参照 ngal 终端编辑器重写。
//!
//! 布局分区（空间按窗口宽度自动分配）：
//! 顶部工具栏 → 左侧「插入模块 + 项目操作 + 文件」→ 中间编辑区（文本 / 拼图）
//! → 右侧属性面板（屏幕窄时改为浮窗）→ 底部状态栏。

use crate::config::{GameConfig, GAME_CONFIG_PATH};
use crate::defaults;
use crate::fonts;
use crate::ime;
use eframe::egui::{self, Color32, FontId, RichText, Stroke, TextFormat};
use std::path::{Path, PathBuf};

const BG: Color32 = Color32::from_rgb(16, 21, 28);
const CARD: Color32 = Color32::from_rgb(26, 34, 44);
const CARD_DEEP: Color32 = Color32::from_rgb(21, 28, 36);
const INK: Color32 = Color32::from_rgb(232, 238, 243);
const MUTED: Color32 = Color32::from_rgb(138, 154, 168);
const FAINT: Color32 = Color32::from_rgb(96, 112, 126);
const ACCENT: Color32 = Color32::from_rgb(112, 224, 178);
const DANGER: Color32 = Color32::from_rgb(226, 128, 110);
const WARN: Color32 = Color32::from_rgb(240, 196, 110);
const TEXT_SIZE: f32 = 12.5;
const CODE_SIZE: f32 = 12.5;

/// 屏幕窄于这个宽度就用单栏 + 浮窗属性面板。
const COMPACT_WIDTH: f32 = 900.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Text,
    Canvas,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Dialogue,
    Input,
    Music,
    Background,
    Portrait,
    Avatar,
    Choice,
    Label,
    Jump,
    Sleep,
    Video,
    Command,
    End,
}

impl Kind {
    const ALL: [Kind; 13] = [
        Kind::Dialogue,
        Kind::Input,
        Kind::Background,
        Kind::Portrait,
        Kind::Avatar,
        Kind::Music,
        Kind::Choice,
        Kind::Label,
        Kind::Jump,
        Kind::Sleep,
        Kind::Video,
        Kind::Command,
        Kind::End,
    ];

    fn label(self) -> &'static str {
        match self {
            Kind::Dialogue => "对白",
            Kind::Input => "输入",
            Kind::Music => "音乐",
            Kind::Background => "背景",
            Kind::Portrait => "立绘",
            Kind::Avatar => "头像",
            Kind::Choice => "分支",
            Kind::Label => "场景标记",
            Kind::Jump => "加载",
            Kind::Sleep => "等待",
            Kind::Video => "视频",
            Kind::Command => "命令",
            Kind::End => "结束",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Kind::Dialogue => "💬",
            Kind::Input => "⌨",
            Kind::Music => "🎵",
            Kind::Background => "🖼",
            Kind::Portrait => "👤",
            Kind::Avatar => "🙂",
            Kind::Choice => "❓",
            Kind::Label => "🏷",
            Kind::Jump => "↪",
            Kind::Sleep => "⏱",
            Kind::Video => "🎬",
            Kind::Command => "✎",
            Kind::End => "■",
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
            Kind::Input => {
                block.a = "请输入".into();
                block.b = "name".into();
            }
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
    /// 主要参数：说话人 / 图片名 / 标签名 / 秒数。
    a: String,
    /// 次要参数：台词 / 槽位 / 变量名 / 原始命令行。
    b: String,
    /// 第三参数：配音 / 选项列表。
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
            Kind::Input => format!("input:{}:{}", self.a.trim(), self.b.trim()),
            Kind::Music => format!("music:{}", self.a.trim()),
            Kind::Background => format!("bg:{}", self.a.trim()),
            Kind::Portrait => {
                if self.b.trim().is_empty() {
                    format!("img:{}", self.a.trim())
                } else {
                    format!("img:{}:{}", self.a.trim(), self.b.trim())
                }
            }
            Kind::Avatar => {
                let scale = self.b.trim().trim_end_matches('%');
                if scale.is_empty() {
                    format!("head:{}", self.a.trim())
                } else {
                    format!("head:{}:{}%", self.a.trim(), scale)
                }
            }
            Kind::Choice => format!("choose:{}", self.c.trim()),
            Kind::Label => format!("[{}]", self.a.trim()),
            Kind::Jump => format!("load:{}", self.a.trim()),
            Kind::Sleep => format!("sleep:{}", self.a.trim()),
            Kind::Video => format!("video:{}", self.a.trim()),
            Kind::Command => self.b.clone(),
            Kind::End => "end".into(),
        }
    }

    fn from_line(line: &str) -> Self {
        let text = line.trim();
        let mut block = Block::default();
        if text.is_empty() {
            block.kind = Kind::Command;
            return block;
        }
        if text == "end" {
            block.kind = Kind::End;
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
            ("video:", Kind::Video),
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
        if let Some(rest) = text.strip_prefix("input:") {
            block.kind = Kind::Input;
            let mut parts = rest.splitn(2, ':');
            block.a = parts.next().unwrap_or("").to_string();
            block.b = parts.next().unwrap_or("").to_string();
            return block;
        }
        if let Some(rest) = text.strip_prefix("head:") {
            block.kind = Kind::Avatar;
            let mut parts = rest.splitn(2, ':');
            block.a = parts.next().unwrap_or("").to_string();
            block.b = parts
                .next()
                .unwrap_or("")
                .trim_end_matches('%')
                .to_string();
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
            if !speaker.contains(' ')
                && !speaker.contains('=')
                && !speaker.is_empty()
                && speaker.chars().count() < 24
                && !speaker.starts_with("if ")
            {
                let mut parts = rest.splitn(2, ':');
                block.kind = Kind::Dialogue;
                block.a = speaker.to_string();
                block.b = parts.next().unwrap_or("").to_string();
                block.c = parts.next().unwrap_or("").to_string();
                return block;
            }
        }
        block.kind = Kind::Command;
        block.b = text.to_string();
        block
    }

    /// 卡片上显示的完整信息。
    fn summary(&self) -> String {
        match self.kind {
            Kind::Dialogue => {
                let speaker = if self.a.trim().is_empty() {
                    "旁白"
                } else {
                    self.a.trim()
                };
                if self.c.trim().is_empty() {
                    format!("{speaker}：{}", self.b)
                } else {
                    format!("{speaker}：{}\n配音：{}", self.b, self.c)
                }
            }
            Kind::Input => {
                let var = if self.b.trim().is_empty() {
                    "?"
                } else {
                    self.b.trim()
                };
                format!("提示：{}\n存入变量：{}", self.a, var)
            }
            Kind::Music => {
                if self.a.trim().is_empty() {
                    "停止音乐".into()
                } else {
                    format!("音乐：{}", self.a)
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
                    format!(
                        "立绘：{} · 槽位 {}",
                        self.a,
                        if self.b.is_empty() { "?" } else { &self.b }
                    )
                }
            }
            Kind::Avatar => {
                if self.a.trim().is_empty() {
                    "关闭头像".into()
                } else if self.b.trim().is_empty() {
                    format!("头像：{}", self.a)
                } else {
                    format!("头像：{} · {}%", self.a, self.b)
                }
            }
            Kind::Choice => format!("分支：{}", self.c.replace('|', "\n")),
            Kind::Label => format!("场景：[{}]", self.a),
            Kind::Jump => format!("加载到 [{}]", self.a),
            Kind::Sleep => format!("等待 {} 秒", self.a),
            Kind::Video => format!("视频：{}", self.a),
            Kind::Command => self.b.clone(),
            Kind::End => "结束剧情".into(),
        }
    }
}

/// 拖放负载：从模块面板拖入，或在拼图里拖动排序。
#[derive(Clone)]
enum DropPayload {
    New(Block),
    Move(usize),
}

#[derive(Default, Clone, Copy)]
struct CardAction {
    edit: bool,
    remove: bool,
}

struct Preview {
    name: String,
    texture: egui::TextureHandle,
}

/// 检查统计结果。
#[derive(Default, Clone)]
struct Stats {
    story_files: usize,
    lines: usize,
    words: usize,
    labels: usize,
    characters: Vec<String>,
    folders: Vec<(String, usize, u64)>,
    missing: Vec<String>,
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
    selected_block: Option<usize>,
    dirty: bool,
    status: String,
    new_file_name: String,
    show_settings: bool,
    show_help: bool,
    show_stats: bool,
    stats: Option<Stats>,
    camera_pan: egui::Pos2,
    camera_zoom: f32,
    content_rect: egui::Rect,
    follow_bottom: bool,
    preview: Option<Preview>,
    blocks_dirty: bool,
    text_dirty: bool,
    thumb: Option<(String, egui::TextureHandle)>,
    audio: crate::audio::AudioManager,
    show_pack: bool,
    pack_encrypt: bool,
    pack_name: String,
    pack_job: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    undo: Vec<(String, Vec<Block>)>,
    last_text: String,
    last_blocks: Vec<Block>,
    last_snapshot: f64,
    cursor_line: usize,
    cursor_col: usize,
}

impl EditorApp {
    pub fn new(root: PathBuf, ctx: &egui::Context) -> Self {
        Self::new_with_settings(root, ctx, false)
    }

    /// `open_settings=true` 时直接打开游戏设置（主界面的「游戏设置」入口）。
    pub fn new_with_settings(root: PathBuf, ctx: &egui::Context, open_settings: bool) -> Self {
        #[cfg(target_os = "android")]
        ctx.set_zoom_factor(0.78);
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
            last_text: text.clone(),
            last_blocks: blocks.clone(),
            text,
            blocks,
            selected_block: None,
            dirty: false,
            status: "就绪：左栏插入模块，点卡片改属性".into(),
            new_file_name: String::new(),
            show_settings: open_settings,
            show_help: false,
            show_stats: false,
            stats: None,
            camera_pan: egui::Pos2::ZERO,
            camera_zoom: 1.0,
            content_rect: egui::Rect::NOTHING,
            follow_bottom: false,
            preview: None,
            blocks_dirty: false,
            text_dirty: false,
            thumb: None,
            audio: crate::audio::AudioManager::default(),
            show_pack: false,
            pack_encrypt: true,
            pack_name: String::new(),
            pack_job: None,
            undo: Vec::new(),
            last_snapshot: 0.0,
            cursor_line: 1,
            cursor_col: 1,
        }
    }

    fn file_path(&self) -> Option<PathBuf> {
        self.files.get(self.selected).cloned()
    }

    fn save(&mut self) {
        if let Some(path) = self.file_path() {
            let from_blocks = self.mode == Mode::Canvas || self.blocks_dirty;
            let content = if from_blocks {
                blocks_to_text(&self.blocks)
            } else {
                self.text.clone()
            };
            match std::fs::write(&path, content.as_bytes()) {
                Ok(()) => {
                    if from_blocks {
                        self.text = content;
                        self.blocks_dirty = false;
                    }
                    self.text_dirty = false;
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
        self.last_text = self.text.clone();
        self.last_blocks = self.blocks.clone();
        self.selected_block = None;
        self.blocks_dirty = false;
        self.text_dirty = false;
        self.dirty = false;
        self.camera_pan = egui::Pos2::ZERO;
        self.camera_zoom = 1.0;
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
        self.new_file_name.clear();
        self.select_file(index);
        self.status = format!("已创建 {name}");
    }

    fn characters(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for file in &self.files {
            let Ok(content) = std::fs::read_to_string(file) else {
                continue;
            };
            for line in content.lines() {
                let block = Block::from_line(line);
                if block.kind == Kind::Dialogue {
                    let name = block.a.trim().to_string();
                    if !name.is_empty() && !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
        names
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

    fn sync_blocks_from_text(&mut self) {
        self.blocks = text_to_blocks(&self.text);
        self.selected_block = None;
        self.blocks_dirty = false;
        self.text_dirty = false;
        self.dirty = true;
        self.status = format!("已从文本载入 {} 个模块", self.blocks.len());
    }

    fn sync_text_from_blocks(&mut self) {
        self.text = blocks_to_text(&self.blocks);
        self.blocks_dirty = false;
        self.text_dirty = false;
        self.dirty = true;
        self.status = "已生成文本，记得保存".into();
    }

    /// 每帧末尾记录可撤销状态（打字时按时间合并，避免每个字符一份）。
    fn record_history(&mut self, now: f64) {
        let text_changed = self.text != self.last_text;
        let blocks_changed = blocks_to_text(&self.blocks) != blocks_to_text(&self.last_blocks);
        if !text_changed && !blocks_changed {
            self.last_text = self.text.clone();
            self.last_blocks = self.blocks.clone();
            return;
        }
        if now - self.last_snapshot > 1.2 {
            self.undo.push((self.last_text.clone(), self.last_blocks.clone()));
            if self.undo.len() > 80 {
                self.undo.remove(0);
            }
            self.last_snapshot = now;
        }
        self.last_text = self.text.clone();
        self.last_blocks = self.blocks.clone();
    }

    fn undo(&mut self) {
        if let Some((text, blocks)) = self.undo.pop() {
            self.text = text;
            self.blocks = blocks;
            self.last_text = self.text.clone();
            self.last_blocks = self.blocks.clone();
            self.selected_block = None;
            self.dirty = true;
            self.blocks_dirty = false;
            self.text_dirty = false;
            self.status = "已撤销".into();
        } else {
            self.status = "没有可撤销的操作".into();
        }
    }

    fn insert_block(&mut self, block: Block, at: Option<usize>) {
        let index = at.unwrap_or(self.blocks.len()).min(self.blocks.len());
        self.blocks.insert(index, block);
        self.selected_block = Some(index);
        self.dirty = true;
        self.blocks_dirty = true;
        self.follow_bottom = true;
        self.status = "已添加模块，右边可以改属性".into();
        if self.mode == Mode::Text {
            self.sync_text_from_blocks();
        }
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

    fn check_project(&mut self) {
        let stats = compute_stats(&self.root, &self.files);
        let message = if stats.missing.is_empty() {
            format!(
                "检查通过：{} 个文件，{} 行，{} 个标签",
                stats.story_files, stats.lines, stats.labels
            )
        } else {
            format!("发现 {} 个问题，见统计窗口", stats.missing.len())
        };
        self.stats = Some(stats);
        self.show_stats = true;
        self.status = message;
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
        style.visuals.extreme_bg_color = CARD_DEEP;
        style.spacing.item_spacing = egui::vec2(7.0, 7.0);
        style.spacing.button_padding = egui::vec2(7.0, 4.0);
        ctx.set_style(style);

        ime::poll(ctx);

        #[cfg(target_os = "android")]
        if crate::android_exit_requested() {
            if self.dirty {
                self.save();
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let packed = self
            .pack_job
            .as_ref()
            .map(|job| job.try_recv())
            .unwrap_or(Err(std::sync::mpsc::TryRecvError::Disconnected));
        match packed {
            Ok(Ok(message)) => {
                self.status = format!("打包完成：{message}");
                self.pack_job = None;
            }
            Ok(Err(error)) => {
                self.status = format!("打包失败：{error}");
                self.pack_job = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
        }

        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::S)) {
            self.save();
        }
        if ctx.input(|input| input.modifiers.command && input.key_pressed(egui::Key::Z)) {
            self.undo();
        }

        let compact = ctx.screen_rect().width() < COMPACT_WIDTH;

        self.top_bar(ctx, compact);
        self.status_bar(ctx);
        self.side_bar(ctx, compact);
        if !compact && self.selected_block.is_some() {
            self.inspector_panel(ctx);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(BG).inner_margin(8))
            .show(ctx, |ui| match self.mode {
                Mode::Text => self.text_mode(ui),
                Mode::Canvas => self.canvas_mode(ui),
            });

        self.windows(ctx, compact);

        let now = ctx.input(|input| input.time);
        self.record_history(now);
    }
}

impl EditorApp {
    fn top_bar(&mut self, ctx: &egui::Context, compact: bool) {
        egui::TopBottomPanel::top("editor_top")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(egui::Margin::symmetric(8, 6)))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ngal").size(15.0).strong().color(ACCENT));
                    ui.label(RichText::new("编辑器").size(11.0).color(MUTED));
                    ui.label(RichText::new("·").size(11.0).color(FAINT));
                    let name = self
                        .file_path()
                        .map(|path| display_name(&path))
                        .unwrap_or_else(|| "（无文件）".into());
                    ui.label(RichText::new(name).size(12.0).color(INK));
                    if self.dirty {
                        ui.label(RichText::new("●").size(10.0).color(DANGER));
                    }
                    ui.add_space(4.0);
                    if ui
                        .add(egui::Button::new("文本").selected(self.mode == Mode::Text))
                        .clicked()
                    {
                        if self.mode != Mode::Text {
                            if self.blocks_dirty {
                                self.text = blocks_to_text(&self.blocks);
                                self.blocks_dirty = false;
                            }
                            self.text_dirty = false;
                            self.mode = Mode::Text;
                            self.status = "文本模式：直接改剧本，# 注释和空行会保留".into();
                        }
                    }
                    if ui
                        .add(egui::Button::new("拼图").selected(self.mode == Mode::Canvas))
                        .clicked()
                    {
                        if self.mode != Mode::Canvas {
                            if self.text_dirty {
                                self.sync_blocks_from_text();
                                self.blocks_dirty = false;
                            }
                            self.mode = Mode::Canvas;
                            self.status = "拼图模式：点卡片改属性".into();
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(RichText::new("退出").color(DANGER)))
                            .on_hover_text("保存后退出编辑器")
                            .clicked()
                        {
                            if self.dirty {
                                self.save();
                            }
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("帮助").clicked() {
                            self.show_help = true;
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
                        if compact && ui.button("属性").clicked() {
                            self.status = "点画布里的卡片即可改属性".into();
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("editor_status")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(egui::Margin::symmetric(8, 4)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.status).size(11.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let words = self.text.chars().filter(|c| !c.is_whitespace()).count();
                        ui.label(
                            RichText::new(format!(
                                "{} 模块 · {} 字 · 行 {}/{}",
                                self.blocks.len(),
                                words,
                                self.cursor_line,
                                self.cursor_col
                            ))
                            .size(10.0)
                            .color(FAINT),
                        );
                    });
                });
            });
    }

    fn side_bar(&mut self, ctx: &egui::Context, compact: bool) {
        let panel = egui::SidePanel::left("editor_left")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(8));
        let panel = if compact {
            panel
                .resizable(true)
                .default_width(168.0)
                .width_range(132.0..=280.0)
        } else {
            panel
                .resizable(true)
                .default_width(212.0)
                .width_range(160.0..=320.0)
        };
        panel.show(ctx, |ui| {
            let height = ui.available_height();
            let files_height = (height * 0.34).clamp(96.0, 260.0);
            let top_height = (height - files_height - 14.0).max(120.0);

            egui::ScrollArea::vertical()
                .id_salt("side_top")
                .max_height(top_height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.palette(ui);
                    ui.add_space(4.0);
                    ui.separator();
                    self.project_actions(ui);
                });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("剧情文件").size(12.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("＋").on_hover_text("新建 .ng").clicked() {
                        self.create_file();
                    }
                });
            });
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 30.0).max(70.0);
                ime::line_sized(ui, "new-file", &mut self.new_file_name, "新文件名.ng", width);
                if ui.small_button("＋").on_hover_text("新建剧本").clicked() {
                    self.create_file();
                }
            });

            egui::ScrollArea::vertical()
                .id_salt("side_files")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut pick_file: Option<usize> = None;
                    for (index, file) in self.files.iter().enumerate() {
                        let name = display_name(file);
                        let label = if index == self.selected && self.dirty {
                            format!("● {name}")
                        } else {
                            format!("▤ {name}")
                        };
                        let text = RichText::new(label).size(12.0).color(if index == self.selected {
                            ACCENT
                        } else {
                            INK
                        });
                        if ui
                            .add(egui::Button::new(text).selected(index == self.selected))
                            .clicked()
                        {
                            pick_file = Some(index);
                        }
                    }
                    if let Some(index) = pick_file {
                        self.select_file(index);
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    self.assets(ui);
                });
        });
    }

    fn palette(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("插入模块").size(12.0).strong());
        let width = ui.available_width();
        let button_width = ((width - 8.0) / 2.0).max(74.0);
        let mut clicked: Option<Kind> = None;
        for pair in Kind::ALL.chunks(2) {
            ui.horizontal(|ui| {
                for kind in pair {
                    let label =
                        RichText::new(format!("{} {}", kind.icon(), kind.label())).size(11.0);
                    let response = ui
                        .dnd_drag_source(
                            egui::Id::new(("palette", kind.label())),
                            DropPayload::New(kind.defaults()),
                            |ui| {
                                ui.add_sized(
                                    [button_width, 26.0],
                                    egui::Button::new(label).wrap(),
                                );
                            },
                        )
                        .response;
                    if response.on_hover_text("拖到画布，或点一下添加").clicked() {
                        clicked = Some(*kind);
                    }
                }
            });
        }
        if let Some(kind) = clicked {
            self.insert_block(kind.defaults(), None);
        }
    }

    fn project_actions(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("项目").size(12.0).strong());
        let width = ui.available_width();
        let button_width = ((width - 8.0) / 2.0).max(74.0);
        ui.horizontal(|ui| {
            if ui
                .add_sized([button_width, 26.0], egui::Button::new("⚙ 游戏设置"))
                .clicked()
            {
                self.show_settings = true;
            }
            if ui
                .add_sized([button_width, 26.0], egui::Button::new("📊 统计检查"))
                .clicked()
            {
                self.check_project();
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add_sized([button_width, 26.0], egui::Button::new("↶ 撤销"))
                .clicked()
            {
                self.undo();
            }
            if ui
                .add_sized([button_width, 26.0], egui::Button::new("💾 保存"))
                .clicked()
            {
                self.save();
            }
        });
        if ui
            .add_sized([ui.available_width(), 26.0], egui::Button::new("📦 打包游戏"))
            .clicked()
        {
            self.pack_encrypt = true;
            self.pack_name = crate::pack::default_output(&self.root, &self.game.title, true)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| "game.ngal".into());
            self.show_pack = true;
        }
    }

    fn assets(&mut self, ui: &mut egui::Ui) {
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
                        ui.label(RichText::new("空").size(11.0).color(FAINT));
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
                                        RichText::new(format!("· {name}"))
                                            .size(11.0)
                                            .color(MUTED),
                                    );
                                },
                            )
                            .response;
                        if response.clicked() {
                            if is_image(name) {
                                self.open_preview(ui.ctx(), folder, name);
                            } else {
                                ui.ctx().copy_text(format!("{folder}/{name}"));
                                self.status = format!("已复制 {folder}/{name}");
                            }
                        }
                    }
                });
        }
    }

    fn text_mode(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("拼图 → 文本").clicked() {
                self.sync_text_from_blocks();
            }
            if ui.button("提取标签").clicked() {
                let labels = self.labels();
                self.status = format!("共 {} 个标签：{}", labels.len(), labels.join("、"));
            }
            if ui.button("检查").clicked() {
                self.check_project();
            }
            #[cfg(target_os = "android")]
            if ui
                .button("⌨ 系统输入法")
                .on_hover_text("用系统输入法编辑整篇剧情")
                .clicked()
            {
                ime::begin(ui, egui::Id::new("story-text"), &self.text, "编辑剧情文本", true);
            }
            ui.label(
                RichText::new("# 开头是注释，Ctrl+S 保存")
                    .size(10.0)
                    .color(FAINT),
            );
        });

        #[cfg(target_os = "android")]
        if let Some(result) = ime::take(ui, egui::Id::new("story-text")) {
            if let Some(text) = result {
                if text != self.text {
                    self.text = text;
                    self.dirty = true;
                    self.text_dirty = true;
                    self.blocks_dirty = false;
                    self.status = "已用系统输入法更新剧情".into();
                }
            }
        }

        ui.separator();

        let mut layouter = |ui: &egui::Ui, text: &str, wrap_width: f32| {
            let job = highlight_job(ui, text, wrap_width);
            ui.fonts(|fonts| fonts.layout_job(job))
        };

        egui::ScrollArea::vertical()
            .id_salt("editor_text")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let output = egui::TextEdit::multiline(&mut self.text)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(28)
                    .hint_text("系统:你好\nbg:bg.png\nchoose:接受:accept|拒绝:refuse")
                    .layouter(&mut layouter)
                    .show(ui);
                if output.response.changed() {
                    self.dirty = true;
                    self.text_dirty = true;
                    self.blocks_dirty = false;
                }
                if let Some(range) = output.cursor_range {
                    let index = range.primary.ccursor.index;
                    let before: String = self.text.chars().take(index).collect();
                    self.cursor_line = before.matches('\n').count() + 1;
                    self.cursor_col = before
                        .rsplit('\n')
                        .next()
                        .map(|line| line.chars().count() + 1)
                        .unwrap_or(1);
                }
            });
    }

    fn canvas_mode(&mut self, ui: &mut egui::Ui) {
        let mut zoom_factor = 1.0_f32;
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("文本 → 拼图").clicked() {
                self.sync_blocks_from_text();
            }
            if ui.button("检查").clicked() {
                self.check_project();
            }
            ui.separator();
            if ui.button("－").on_hover_text("缩小").clicked() {
                zoom_factor = 0.85;
            }
            if ui.button("＋").on_hover_text("放大").clicked() {
                zoom_factor = 1.18;
            }
            if ui.button("1:1").on_hover_text("恢复原始大小").clicked() {
                reset = true;
            }
            ui.label(
                RichText::new(format!("{:.0}%", self.camera_zoom * 100.0))
                    .size(11.0)
                    .color(MUTED),
            );
            ui.separator();
            ui.label(
                RichText::new("拖空白处平移 · 滚轮/捏合缩放")
                    .size(10.0)
                    .color(FAINT),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} 块", self.blocks.len()))
                        .size(10.0)
                        .color(FAINT),
                );
            });
        });
        ui.separator();

        let area = ui.available_rect_before_wrap();
        // 窗口还没真正布局好时不要初始化相机，否则会记住一个错误尺寸，
        // 之后画布看起来是空的，必须点 1:1 才恢复。
        if area.width() < 64.0 || area.height() < 64.0 {
            return;
        }
        let view = area.size();
        let content_width = view.x.max(320.0);

        if reset {
            self.camera_pan = egui::Pos2::ZERO;
            self.camera_zoom = 1.0;
        }
        if zoom_factor != 1.0 {
            // 以视口中心为锚点缩放，保持当前的平移位置。
            let center = self.camera_pan + view / self.camera_zoom * 0.5;
            self.camera_zoom = (self.camera_zoom * zoom_factor).clamp(0.25, 3.0);
            self.camera_pan = center - view / self.camera_zoom * 0.5;
        }
        self.camera_zoom = self.camera_zoom.clamp(0.25, 3.0);
        let mut scene_rect =
            egui::Rect::from_min_size(self.camera_pan, view / self.camera_zoom);

        let mut pending: Option<(usize, DropPayload)> = None;
        let mut open_index: Option<usize> = None;
        let mut remove_index: Option<usize> = None;

        let mut content_rect = egui::Rect::NOTHING;
        let scene = egui::Scene::new()
            .zoom_range(0.15..=4.0)
            .max_inner_size(egui::vec2(content_width, 40_000.0));
        scene.show(ui, &mut scene_rect, |ui| {
            ui.set_width(content_width);

            // 网格跟着画布一起平移缩放。
            let grid_color = Color32::from_rgb(24, 31, 39);
            let grid_height = 6000.0;
            let painter = ui.painter().with_clip_rect(ui.clip_rect());
            let mut x = 0.0;
            while x <= content_width {
                painter.line_segment(
                    [
                        egui::pos2(x, 0.0),
                        egui::pos2(x, grid_height),
                    ],
                    Stroke::new(1.0_f32, grid_color),
                );
                x += 32.0;
            }
            let mut y = 0.0;
            while y <= grid_height {
                painter.line_segment(
                    [egui::pos2(0.0, y), egui::pos2(content_width, y)],
                    Stroke::new(1.0_f32, grid_color),
                );
                y += 32.0;
            }

            let dragging = egui::DragAndDrop::has_any_payload(ui.ctx());
            // 块与块之间的放置条固定加长，拖放时更好命中。
            let gap_height = 26.0;
            let mut gap = |ui: &mut egui::Ui, index: usize| {
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(content_width, gap_height),
                    egui::Sense::hover(),
                );
                let hovering = response.contains_pointer();
                if dragging && hovering {
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(
                            rect.center(),
                            egui::vec2(content_width, 6.0),
                        ),
                        3.0,
                        ACCENT,
                    );
                }
                if hovering && ui.input(|input| input.pointer.any_released()) {
                    if let Some(payload) = egui::DragAndDrop::take_payload::<DropPayload>(ui.ctx()) {
                        pending = Some((index, (*payload).clone()));
                    }
                }
            };

            gap(ui, 0);
            for index in 0..self.blocks.len() {
                let block = &self.blocks[index];
                let color = kind_color(block.kind);
                let selected = self.selected_block == Some(index);
                let stroke = if selected {
                    Stroke::new(1.4_f32, ACCENT)
                } else {
                    Stroke::new(1.0_f32, Color32::from_rgb(38, 48, 60))
                };
                let frame = egui::Frame::NONE
                    .fill(CARD)
                    .stroke(stroke)
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(9, 7));
                let touch = cfg!(target_os = "android");
                let mut action = CardAction::default();
                let card_rect = if touch {
                    // 手机上只有左侧手柄能拖动，避免滑动时误触排序。
                    let inner = frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.dnd_drag_source(
                                egui::Id::new(("handle", index)),
                                DropPayload::Move(index),
                                |ui| {
                                    ui.label(RichText::new("⠿").size(16.0).color(MUTED));
                                },
                            );
                            ui.vertical(|ui| {
                                action = card_body(ui, index, block, color);
                            });
                        });
                    });
                    inner.response.rect
                } else {
                    let inner = ui.dnd_drag_source(
                        egui::Id::new(("block", index)),
                        DropPayload::Move(index),
                        |ui| {
                            frame.show(ui, |ui| {
                                action = card_body(ui, index, block, color);
                            });
                        },
                    );
                    inner.response.rect
                };
                // 卡片下半部分整块都能点选（避开顶部按钮那一行）。
                let body_rect = egui::Rect::from_min_max(
                    card_rect.min + egui::vec2(0.0, 30.0),
                    card_rect.max,
                );
                let click = ui.interact(
                    body_rect,
                    egui::Id::new(("card-select", index)),
                    egui::Sense::click(),
                );
                if click.clicked() {
                    action.edit = true;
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
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("把左边「插入模块」拖到这里开始")
                            .size(13.0)
                            .color(MUTED),
                    );
                });
            }
            content_rect = ui.min_rect();
        });

        self.content_rect = content_rect;
        // 新插入的块在视口下方时，把画布跟到底部，不用手动平移。
        if self.follow_bottom {
            self.follow_bottom = false;
            if content_rect.bottom() > scene_rect.bottom() {
                let delta = content_rect.bottom() - scene_rect.bottom() + 40.0;
                scene_rect = scene_rect.translate(egui::vec2(0.0, delta));
            }
        }
        self.camera_pan = scene_rect.min;
        let scale = (view.x / scene_rect.width().max(1.0))
            .min(view.y / scene_rect.height().max(1.0));
        self.camera_zoom = scale.clamp(0.2, 4.0);

        if let Some(index) = remove_index {
            if index < self.blocks.len() {
                self.blocks.remove(index);
                self.selected_block = None;
                self.dirty = true;
                self.blocks_dirty = true;
                self.status = "已删除模块".into();
            }
        }
        if let Some(index) = open_index {
            if index < self.blocks.len() {
                self.selected_block = Some(index);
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
                        self.selected_block = Some(target);
                        self.dirty = true;
                        self.blocks_dirty = true;
                        self.status = "已调整顺序".into();
                    }
                }
                DropPayload::New(block) => {
                    let target = gap_index.min(self.blocks.len());
                    let label = block.kind.label();
                    self.insert_block(block, Some(target));
                    self.status = format!("已添加{label}，右边可以改属性");
                }
            }
        }
    }

    /// 右侧属性面板（宽屏）。
    fn inspector_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("editor_inspector")
            .frame(egui::Frame::NONE.fill(CARD).inner_margin(8))
            .resizable(true)
            .default_width(288.0)
            .width_range(240.0..=420.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("inspector_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.inspector(ui, ctx));
            });
    }

    fn inspector(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(index) = self.selected_block else {
            ui.label(RichText::new("没有选中模块").color(MUTED));
            return;
        };
        if index >= self.blocks.len() {
            self.selected_block = None;
            return;
        }
        let mut block = self.blocks[index].clone();
        let labels = self.labels();
        let characters = self.characters();
        let mut remove = false;
        let mut preview_asset: Option<(String, String)> = None;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{} {}", block.kind.icon(), block.kind.label()))
                    .strong()
                    .color(kind_color(block.kind)),
            );
            ui.label(RichText::new(format!("#{}", index + 1)).size(10.0).color(FAINT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("删除").size(11.0).color(DANGER)))
                    .clicked()
                {
                    remove = true;
                }
                if ui
                    .add(egui::Button::new(RichText::new("关闭").size(11.0).color(MUTED)))
                    .clicked()
                {
                    self.selected_block = None;
                }
            });
        });
        ui.separator();
        block_props(
            ui,
            index,
            &mut block,
            &self.root,
            &labels,
            &characters,
            &mut preview_asset,
        );
        match block.kind {
            Kind::Background | Kind::Portrait | Kind::Avatar => {
                let name = block.a.trim().to_string();
                if !name.is_empty() {
                    ui.add_space(4.0);
                    self.thumbnail(ui, ctx, &name);
                }
            }
            Kind::Music => {
                if !block.a.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button("▶ 试听").clicked() {
                            let path = format!("assets/music/{}", block.a.trim());
                            self.audio.play_bgm(Some(&path), 0.8);
                            self.status = format!("试听 {}", block.a.trim());
                        }
                        if ui.button("■ 停止").clicked() {
                            self.audio.play_bgm(None, 0.0);
                            self.status = "已停止试听".into();
                        }
                    });
                }
            }
            Kind::Dialogue => {
                if !block.c.trim().is_empty() {
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.button("▶ 试听配音").clicked() {
                            let path = format!("assets/voices/{}", block.c.trim());
                            self.audio.play_voice(&path, 1.0);
                            self.status = format!("试听 {}", block.c.trim());
                        }
                        if ui.button("■ 停止").clicked() {
                            self.audio.stop_voice();
                        }
                    });
                }
            }
            _ => {}
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new("改动即时生效，保存后才写入文件")
                .size(10.0)
                .color(FAINT),
        );

        if let Some((folder, name)) = preview_asset {
            self.open_preview(ctx, &folder, &name);
        }
        if remove {
            self.blocks.remove(index);
            self.selected_block = None;
            self.dirty = true;
            self.blocks_dirty = true;
            self.status = "已删除模块".into();
            return;
        }
        if block.to_line() != self.blocks[index].to_line() {
            self.blocks[index] = block;
            self.dirty = true;
            self.blocks_dirty = true;
        }
    }

    /// 属性面板里的图片小预览（按文件名缓存纹理）。
    fn thumbnail(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, name: &str) {
        let key = format!("portraits/{name}");
        let stale = self.thumb.as_ref().map(|(k, _)| k != &key).unwrap_or(true);
        if stale {
            self.thumb = None;
            if let Ok(bytes) = std::fs::read(self.root.join("assets/portraits").join(name)) {
                if let Ok(decoded) = image::load_from_memory(&bytes) {
                    let rgba = decoded.to_rgba8();
                    let texture = ctx.load_texture(
                        key.clone(),
                        egui::ColorImage::from_rgba_unmultiplied(
                            [rgba.width() as usize, rgba.height() as usize],
                            rgba.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    );
                    self.thumb = Some((key, texture));
                }
            }
        }
        if let Some((_, texture)) = &self.thumb {
            let width = ui.available_width().min(260.0);
            ui.add(
                egui::Image::new(texture)
                    .max_width(width)
                    .max_height(170.0),
            );
        } else {
            ui.label(RichText::new("无法预览这张图片").size(10.0).color(FAINT));
        }
    }

    fn windows(&mut self, ctx: &egui::Context, compact: bool) {
        if compact && self.selected_block.is_some() {
            egui::Window::new("模块属性")
                .collapsible(false)
                .resizable(true)
                .default_width(330.0)
                .anchor(egui::Align2::RIGHT_TOP, [-6.0, 52.0])
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("inspector_phone")
                        .max_height(300.0)
                        .show(ui, |ui| self.inspector(ui, ctx));
                });
        }

        if self.show_pack {
            let mut open = true;
            let mut start = false;
            let busy = self.pack_job.is_some();
            egui::Window::new("打包游戏")
                .open(&mut open)
                .collapsible(false)
                .default_width(380.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("打包会把 assets/ 压成一个文件，可直接分享给别人。")
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.add_space(4.0);
                    if ui
                        .selectable_label(self.pack_encrypt, "加密包（.ngal，推荐）")
                        .clicked()
                    {
                        self.pack_encrypt = true;
                        self.pack_name =
                            crate::pack::default_output(&self.root, &self.game.title, true)
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "game.ngal".into());
                    }
                    if ui
                        .selectable_label(!self.pack_encrypt, "普通 zip（.zip，解压也能看）")
                        .clicked()
                    {
                        self.pack_encrypt = false;
                        self.pack_name =
                            crate::pack::default_output(&self.root, &self.game.title, false)
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "game.zip".into());
                    }
                    ui.add_space(4.0);
                    ui.label(RichText::new("文件名").size(11.0).color(MUTED));
                    ime::line(ui, "pack-name", &mut self.pack_name, "game.ngal");
                    let mut output = self.root.clone();
                    output.push(self.pack_name.trim());
                    ui.label(
                        RichText::new(format!("输出：{}", output.display()))
                            .size(10.0)
                            .color(FAINT),
                    );
                    ui.add_space(4.0);
                    if busy {
                        ui.label(RichText::new("正在打包…").color(WARN));
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new("开始打包").color(Color32::from_rgb(12, 34, 28)),
                            )
                            .fill(ACCENT),
                        )
                        .clicked()
                    {
                        start = true;
                    }
                });
            if start && self.pack_job.is_none() {
                let mut name = self.pack_name.trim().to_string();
                if name.is_empty() {
                    name = if self.pack_encrypt { "game.ngal" } else { "game.zip" }.into();
                }
                if !name.ends_with(".ngal") && !name.ends_with(".zip") {
                    name.push_str(if self.pack_encrypt { ".ngal" } else { ".zip" });
                }
                self.pack_name = name.clone();
                let base = self.root.clone();
                let output = self.root.join(&name);
                let encrypted = self.pack_encrypt;
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let result = crate::pack::pack(&base, &output, encrypted).map(|size| {
                        format!("{}（{:.1} MB）", output.display(), size as f64 / 1048576.0)
                    });
                    let _ = tx.send(result);
                });
                self.pack_job = Some(rx);
                self.status = "正在打包…".into();
            }
            self.show_pack = open;
        }

        if self.show_settings {
            let mut open = true;
            let mut save_game = false;
            let mut title = self.game.title.clone();
            let mut font = self.game.font.clone();
            let mut logo = self.game.logo.clone();
            let mut background = self.game.background.clone();
            let mut bgm = self.game.bgm.clone();
            let mut index = self.game.index.clone();
            let mut layout = self.game.menu_layout;
            egui::Window::new("游戏设置")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(380.0)
                .show(ctx, |ui| {
                    ui.label(RichText::new("标题").size(11.0).color(MUTED));
                    if ime::line(ui, "set-title", &mut title, "标题").changed() {
                        self.game.title = title.clone();
                        self.game_dirty = true;
                    }
                    ui.label(RichText::new("Logo（图片）").size(11.0).color(MUTED));
                    if asset_combo(ui, "logo", &self.root, "portraits", &mut logo) {
                        self.game.logo = logo.clone();
                        self.game_dirty = true;
                    }
                    ui.label(RichText::new("菜单背景").size(11.0).color(MUTED));
                    if asset_combo(ui, "bg", &self.root, "portraits", &mut background) {
                        self.game.background = background.clone();
                        self.game_dirty = true;
                    }
                    ui.label(RichText::new("默认 BGM（music 目录）").size(11.0).color(MUTED));
                    if asset_combo(ui, "bgm", &self.root, "music", &mut bgm) {
                        self.game.bgm = bgm.clone();
                        self.game_dirty = true;
                    }
                    ui.label(RichText::new("入口剧情").size(11.0).color(MUTED));
                    if asset_combo(ui, "index", &self.root, "dialog", &mut index) {
                        self.game.index = index.clone();
                        self.game_dirty = true;
                    }
                    ui.label(RichText::new("主菜单布局（1-5）").size(11.0).color(MUTED));
                    ui.horizontal(|ui| {
                        for option in 1..=5 {
                            if ui
                                .selectable_label(layout == option, format!("{option}"))
                                .clicked()
                            {
                                layout = option;
                                self.game.menu_layout = option;
                                self.game_dirty = true;
                            }
                        }
                    });
                    ui.label(RichText::new("字体（assets/font 文件名，可留空）").size(11.0).color(MUTED));
                    if ime::line(ui, "set-font", &mut font, "留空 = 自动").changed() {
                        self.game.font = font.clone();
                        self.game_dirty = true;
                    }
                    ui.add_space(4.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("保存游戏设置").color(Color32::from_rgb(12, 34, 28)),
                            )
                            .fill(ACCENT),
                        )
                        .clicked()
                    {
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

        if self.show_stats {
            let mut open = true;
            let stats = self.stats.clone().unwrap_or_default();
            egui::Window::new("检查统计")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(420.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(&self.game.title)
                            .size(15.0)
                            .strong()
                            .color(ACCENT),
                    );
                    ui.horizontal_wrapped(|ui| {
                        metric(ui, "剧本", &stats.story_files.to_string());
                        metric(ui, "行数", &stats.lines.to_string());
                        metric(ui, "字数", &stats.words.to_string());
                        metric(ui, "标签", &stats.labels.to_string());
                        metric(ui, "角色", &stats.characters.len().to_string());
                    });
                    ui.separator();
                    for (name, count, size) in &stats.folders {
                        ui.label(
                            RichText::new(format!("{name}：{count} 个文件，{:.1} MB", *size as f64 / 1048576.0))
                                .size(11.0)
                                .color(MUTED),
                        );
                    }
                    if !stats.characters.is_empty() {
                        ui.label(
                            RichText::new(format!("角色：{}", stats.characters.join("、")))
                                .size(11.0)
                                .color(MUTED),
                        );
                    }
                    ui.separator();
                    if stats.missing.is_empty() {
                        ui.label(RichText::new("没有发现缺失资源").color(ACCENT));
                    } else {
                        ui.label(
                            RichText::new(format!("缺失资源（{}）", stats.missing.len()))
                                .color(DANGER)
                                .strong(),
                        );
                        egui::ScrollArea::vertical()
                            .id_salt("stats_missing")
                            .max_height(220.0)
                            .show(ui, |ui| {
                                for line in &stats.missing {
                                    ui.label(RichText::new(line).size(11.0).color(WARN));
                                }
                            });
                    }
                    ui.add_space(4.0);
                    if ui.button("重新检查").clicked() {
                        self.stats = Some(compute_stats(&self.root, &self.files));
                    }
                });
            self.show_stats = open;
        }

        if self.show_help {
            let mut open = true;
            egui::Window::new("编辑器帮助")
                .open(&mut open)
                .collapsible(false)
                .default_width(400.0)
                .show(ctx, |ui| {
                    for line in [
                        "插入：拖左栏模块到画布，或点一下追加到末尾。",
                        "画布：拖空白处平移，滚轮/双指捏合缩放，工具栏可 ± 和 1:1。",
                        "属性：点卡片，右侧面板即时修改；手机上是浮窗。",
                        "排序：电脑拖整张卡片，手机拖左侧 ⠿ 手柄。",
                        "文本：直接编辑剧本，# 开头是注释，Ctrl+S 保存。",
                        "撤销：Ctrl+Z，或左栏「撤销」（打字会按时间合并）。",
                        "检查：统计文件、字数、标签、角色和缺失资源。",
                        "输入：手机端点任意输入框，用系统输入法输入中文。",
                        "手机端文本模式可点「⌨ 系统输入法」编辑整篇剧情。",
                    ] {
                        ui.label(RichText::new(line).size(12.0).color(INK));
                    }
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
                    ui.add(egui::Image::new(&preview.texture).max_size(egui::vec2(760.0, 520.0)));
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
    }
}

fn metric(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.label(RichText::new(value).size(16.0).strong().color(INK));
        ui.label(RichText::new(label).size(10.0).color(MUTED));
    });
    ui.add_space(8.0);
}

/// 卡片内容：序号、类型、摘要、原始行、操作按钮。
fn card_body(ui: &mut egui::Ui, index: usize, block: &Block, color: Color32) -> CardAction {
    let mut action = CardAction::default();
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{:02}", index + 1)).size(10.0).color(FAINT));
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
    ui.label(RichText::new(block.to_line()).size(9.5).color(FAINT));
    action
}

fn block_props(
    ui: &mut egui::Ui,
    index: usize,
    block: &mut Block,
    root: &Path,
    labels: &[String],
    characters: &[String],
    preview: &mut Option<(String, String)>,
) {
    let id = |field: &str| egui::Id::new(("prop", index, field));
    match block.kind {
        Kind::Dialogue => {
            ui.label(RichText::new("说话人").size(11.0).color(MUTED));
            ime::line_sized(ui, id("speaker"), &mut block.a, "系统", ui.available_width());
            if !characters.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for name in characters.iter().take(8) {
                        if ui
                            .add(egui::Button::new(RichText::new(name).size(10.0)).small())
                            .clicked()
                        {
                            block.a = name.clone();
                        }
                    }
                });
            }
            ui.label(RichText::new("台词").size(11.0).color(MUTED));
            ime::multiline(ui, id("text"), &mut block.b, 3, "台词内容", "编辑台词");
            ui.label(RichText::new("配音（可选）").size(11.0).color(MUTED));
            asset_combo(ui, "voice", root, "voices", &mut block.c);
        }
        Kind::Input => {
            ui.label(RichText::new("提示文字").size(11.0).color(MUTED));
            ime::line(ui, id("prompt"), &mut block.a, "请输入");
            ui.label(RichText::new("存入变量名").size(11.0).color(MUTED));
            ime::line(ui, id("var"), &mut block.b, "name");
        }
        Kind::Background => {
            ui.label(RichText::new("背景图片").size(11.0).color(MUTED));
            asset_combo(ui, "bgp", root, "portraits", &mut block.a);
            ui.horizontal(|ui| {
                if !block.a.trim().is_empty() && ui.button("预览").clicked() {
                    *preview = Some(("portraits".into(), block.a.trim().to_string()));
                }
                ui.label(RichText::new("留空 = 关闭背景").size(10.0).color(FAINT));
            });
        }
        Kind::Portrait => {
            ui.label(RichText::new("立绘图片").size(11.0).color(MUTED));
            asset_combo(ui, "img", root, "portraits", &mut block.a);
            ui.label(RichText::new("槽位").size(11.0).color(MUTED));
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
            if !block.a.trim().is_empty() && ui.button("预览").clicked() {
                *preview = Some(("portraits".into(), block.a.trim().to_string()));
            }
        }
        Kind::Avatar => {
            ui.label(RichText::new("头像图片（assets/portraits）").size(11.0).color(MUTED));
            asset_combo(ui, "head", root, "portraits", &mut block.a);
            ui.label(RichText::new("缩放（%，留空为原比例）").size(11.0).color(MUTED));
            ime::line(ui, id("head-scale"), &mut block.b, "例如 60");
            ui.label(RichText::new("留空图片 = 关闭头像").size(10.0).color(FAINT));
        }
        Kind::Music => {
            ui.label(RichText::new("音乐文件").size(11.0).color(MUTED));
            asset_combo(ui, "music", root, "music", &mut block.a);
            ui.label(RichText::new("留空 = 停止音乐").size(10.0).color(FAINT));
        }
        Kind::Choice => {
            ui.label(RichText::new("每行一个选项：文字:目标标签").size(11.0).color(MUTED));
            ime::multiline(
                ui,
                id("choices"),
                &mut block.c,
                3,
                "接受:accept\n拒绝:refuse",
                "编辑选项",
            );
            if !labels.is_empty() {
                ui.label(RichText::new("插入标签").size(10.0).color(FAINT));
                ui.horizontal_wrapped(|ui| {
                    for label in labels.iter().take(10) {
                        if ui
                            .add(egui::Button::new(RichText::new(label).size(10.0)).small())
                            .clicked()
                        {
                            let mut line = block.c.clone();
                            if !line.is_empty() && !line.ends_with('|') && !line.ends_with('\n') {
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
            ui.label(RichText::new("标签名").size(11.0).color(MUTED));
            ime::line(ui, id("label"), &mut block.a, "chapter2");
        }
        Kind::Jump => {
            ui.label(RichText::new("要加载的场景标签").size(11.0).color(MUTED));
            ime::line(ui, id("jump"), &mut block.a, "index");
            if !labels.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for label in labels.iter().take(10) {
                        if ui
                            .add(egui::Button::new(RichText::new(label).size(10.0)).small())
                            .clicked()
                        {
                            block.a = label.clone();
                        }
                    }
                });
            }
        }
        Kind::Sleep => {
            ui.label(RichText::new("等待秒数").size(11.0).color(MUTED));
            let mut seconds: f32 = block.a.trim().parse().unwrap_or(2.0);
            if ui
                .add(
                    egui::DragValue::new(&mut seconds)
                        .speed(0.1)
                        .range(0.0..=60.0)
                        .suffix(" 秒"),
                )
                .changed()
            {
                block.a = format!("{seconds}");
            }
        }
        Kind::Video => {
            ui.label(RichText::new("视频文件").size(11.0).color(MUTED));
            asset_combo(ui, "video", root, "videos", &mut block.a);
        }
        Kind::Command => {
            ui.label(RichText::new("原始命令行").size(11.0).color(MUTED));
            ime::multiline(
                ui,
                id("raw"),
                &mut block.b,
                3,
                "if score >= 10: good_end",
                "编辑命令",
            );
        }
        Kind::End => {
            ui.label(
                RichText::new("这一行会结束当前剧情，返回主菜单。")
                    .size(11.0)
                    .color(MUTED),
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
        .width(ui.available_width().min(240.0))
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
            block.kind = Kind::Video;
            block.a = name.to_string();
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
        Kind::Input => Color32::from_rgb(140, 220, 140),
        Kind::Music => Color32::from_rgb(240, 190, 110),
        Kind::Background => Color32::from_rgb(110, 170, 240),
        Kind::Portrait => Color32::from_rgb(200, 150, 240),
        Kind::Avatar => Color32::from_rgb(160, 210, 200),
        Kind::Choice => Color32::from_rgb(240, 140, 160),
        Kind::Label => Color32::from_rgb(240, 220, 120),
        Kind::Jump => Color32::from_rgb(120, 210, 210),
        Kind::Sleep => Color32::from_rgb(180, 180, 200),
        Kind::Video => Color32::from_rgb(170, 160, 240),
        Kind::Command => Color32::from_rgb(150, 160, 170),
        Kind::End => Color32::from_rgb(226, 128, 110),
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("剧情")
        .to_string()
}

/// 文本模式的整篇高亮排版。
fn highlight_job(_ui: &egui::Ui, text: &str, wrap_width: f32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let font = FontId::monospace(CODE_SIZE);
    let mut first = true;
    for line in text.split_inclusive('\n') {
        let broken = line.ends_with('\n');
        let content = line.trim_end_matches('\n');
        if first {
            first = false;
        }
        for (chunk, color) in highlight_line(content) {
            job.append(
                &chunk,
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color,
                    ..Default::default()
                },
            );
        }
        if broken {
            job.append(
                "\n",
                0.0,
                TextFormat {
                    font_id: font.clone(),
                    color: INK,
                    ..Default::default()
                },
            );
        }
    }
    job
}

/// 单行语法着色（对应 ngal 终端编辑器的规则）。
fn highlight_line(line: &str) -> Vec<(String, Color32)> {
    if let Some(hash) = line.find('#') {
        let (code, comment) = line.split_at(hash);
        let mut spans = highlight_code(code);
        spans.push((comment.to_string(), FAINT));
        return spans;
    }
    highlight_code(line)
}

fn highlight_code(code: &str) -> Vec<(String, Color32)> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return vec![(code.to_string(), INK)];
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') && !trimmed.contains(':') {
        return vec![(code.to_string(), WARN)];
    }
    if trimmed == "end" {
        return vec![(code.to_string(), DANGER)];
    }
    for (keyword, color) in [
        ("music:", Color32::from_rgb(110, 170, 240)),
        ("bg:", Color32::from_rgb(110, 170, 240)),
        ("img:", Color32::from_rgb(200, 150, 240)),
        ("head:", Color32::from_rgb(160, 210, 200)),
        ("video:", Color32::from_rgb(170, 160, 240)),
        ("choose:", Color32::from_rgb(240, 140, 160)),
        ("load:", DANGER),
        ("input:", ACCENT),
        ("sleep:", MUTED),
        ("if ", Color32::from_rgb(240, 196, 110)),
    ] {
        if trimmed.starts_with(keyword) {
            let start = code.find(keyword).unwrap_or(0);
            let (head, tail) = code.split_at(start + keyword.len());
            return vec![
                (head.to_string(), color),
                (tail.to_string(), Color32::from_rgb(220, 220, 230)),
            ];
        }
    }
    if trimmed.contains("$(") {
        return vec![(code.to_string(), Color32::from_rgb(180, 130, 255))];
    }
    if let Some((speaker, _rest)) = trimmed.split_once(':') {
        if !speaker.contains('=')
            && !speaker.contains(' ')
            && !speaker.is_empty()
            && speaker.chars().count() < 24
        {
            let start = code.find(speaker).unwrap_or(0);
            let (head, tail) = code.split_at(start + speaker.len());
            return vec![
                (head.to_string(), Color32::from_rgb(255, 196, 130)),
                (tail.to_string(), Color32::from_rgb(220, 220, 230)),
            ];
        }
    }
    vec![(code.to_string(), Color32::from_rgb(220, 220, 230))]
}

fn compute_stats(root: &Path, files: &[PathBuf]) -> Stats {
    let mut stats = Stats::default();
    for (folder, label) in [
        ("portraits", "图片"),
        ("music", "音乐"),
        ("voices", "语音"),
        ("videos", "视频"),
        ("font", "字体"),
        ("dialog", "剧情"),
    ] {
        let dir = root.join("assets").join(folder);
        let mut count = 0;
        let mut size = 0u64;
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        count += 1;
                        size += meta.len();
                    }
                }
            }
        }
        stats.folders.push((label.to_string(), count, size));
    }

    for file in files {
        let Ok(content) = std::fs::read_to_string(file) else {
            continue;
        };
        stats.story_files += 1;
        let name = display_name(file);
        for (number, line) in content.lines().enumerate() {
            let block = Block::from_line(line);
            match block.kind {
                Kind::Dialogue => {
                    stats.lines += 1;
                    stats.words += block.b.chars().filter(|c| !c.is_whitespace()).count();
                    let speaker = block.a.trim().to_string();
                    if !speaker.is_empty() && !stats.characters.contains(&speaker) {
                        stats.characters.push(speaker);
                    }
                    if !block.c.trim().is_empty() {
                        let voice = block.c.trim();
                        if !root.join("assets/voices").join(voice).exists() {
                            stats.missing.push(format!(
                                "{name}:{} 语音 {} 不存在",
                                number + 1,
                                voice
                            ));
                        }
                    }
                }
                Kind::Label => {
                    stats.lines += 1;
                    stats.labels += 1;
                }
                Kind::Background => {
                    stats.lines += 1;
                    check_asset(root, "portraits", block.a.trim(), &name, number + 1, "背景", &mut stats.missing);
                }
                Kind::Portrait => {
                    stats.lines += 1;
                    check_asset(root, "portraits", block.a.trim(), &name, number + 1, "立绘", &mut stats.missing);
                }
                Kind::Music => {
                    stats.lines += 1;
                    check_asset(root, "music", block.a.trim(), &name, number + 1, "音乐", &mut stats.missing);
                }
                Kind::Video => {
                    stats.lines += 1;
                    check_asset(root, "videos", block.a.trim(), &name, number + 1, "视频", &mut stats.missing);
                }
                Kind::Choice => {
                    stats.lines += 1;
                    stats.words += block.c.chars().filter(|c| !c.is_whitespace()).count();
                }
                _ => stats.lines += 1,
            }
        }
    }
    stats
}

fn check_asset(
    root: &Path,
    folder: &str,
    name: &str,
    file: &str,
    line: usize,
    kind: &str,
    missing: &mut Vec<String>,
) {
    if name.is_empty() {
        return;
    }
    if !root.join("assets").join(folder).join(name).exists() {
        missing.push(format!("{file}:{line} {kind} {name} 不存在"));
    }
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
            "video:op.mp4",
            "input:你的名字:name",
            "[chapter2]",
            "end",
            "choose:接受:accept|拒绝:refuse",
        ] {
            assert_eq!(Block::from_line(line).to_line(), line, "{line}");
        }
    }

    #[test]
    fn raw_lines_are_preserved() {
        let line = "if score >= 10: good_end";
        let block = Block::from_line(line);
        assert_eq!(block.kind, Kind::Command);
        assert_eq!(block.to_line(), line);
    }

    #[test]
    fn blocks_text_roundtrip_keeps_order() {
        let text = "bg:bg.png\n系统:第一句\nload:index\n";
        assert_eq!(blocks_to_text(&text_to_blocks(text)), text);
    }

    #[test]
    fn highlight_marks_commands() {
        let spans = highlight_line("bg:room.png");
        assert_eq!(spans[0].0, "bg:");
    }
}
