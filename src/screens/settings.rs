use crate::app::{NgalApp, Screen};
use crate::config::Config;
use crate::texture::load_texture;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};

const PAPER: Color32 = Color32::from_rgb(255, 250, 247);
const PEACH: Color32 = Color32::from_rgb(250, 219, 207);
const INK: Color32 = Color32::from_rgb(53, 38, 45);
const LINE: Color32 = Color32::from_rgb(220, 176, 165);
const TEAL: Color32 = Color32::from_rgb(28, 103, 90);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    General,
    Display,
    Audio,
    Font,
}

impl NgalApp {
    pub(crate) fn draw_settings(&mut self, ctx: &egui::Context) {
        let tab_id = egui::Id::new("settings_tab");
        let mut tab = ctx
            .data(|d| d.get_temp::<Tab>(tab_id))
            .unwrap_or(Tab::General);
        let (accent_r, accent_g, accent_b) = self.config.accent_color();
        let accent = Color32::from_rgb(accent_r, accent_g, accent_b);
        let frame = || egui::Frame::NONE.fill(PAPER).inner_margin(14);
        egui::TopBottomPanel::top("settings_header")
            .frame(frame())
            .show(ctx, |ui| {
                apply_palette(ui, accent);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("CONFIG").size(28.0).strong().color(accent));
                    ui.label(RichText::new("游戏设置").size(16.0).strong());
                    ui.add_space(14.0);
                    for (item, label) in [
                        (Tab::General, "基本设置"),
                        (Tab::Display, "显示设置"),
                        (Tab::Audio, "音频设置"),
                        (Tab::Font, "字体"),
                    ]
                    {
                        if ui
                            .add(egui::Button::new(label).selected(tab == item))
                            .clicked()
                        {
                            tab = item;
                        }
                    }
                    if ui.button("恢复默认…").clicked() {
                        set_confirmation(ctx, "settings_reset", true);
                    }
                });
            });
        ctx.data_mut(|d| d.insert_temp(tab_id, tab));

        egui::TopBottomPanel::bottom("settings_footer")
            .frame(frame().fill(PEACH))
            .show(ctx, |ui| {
                apply_palette(ui, accent);
                ui.horizontal(|ui| {
                    if self.last_screen == Screen::Game {
                        if ui
                            .add_enabled(self.video.is_none(), egui::Button::new("保存游戏"))
                            .clicked()
                        {
                            save_config(self, ctx);
                            self.screen = Screen::Save;
                            self.saveload_cache_dirty = true;
                        }
                        if ui
                            .add_enabled(self.video.is_none(), egui::Button::new("读取存档"))
                            .clicked()
                        {
                            save_config(self, ctx);
                            self.screen = Screen::Load;
                            self.saveload_cache_dirty = true;
                        }
                        if ui.button("返回主菜单").clicked() {
                            set_confirmation(ctx, "settings_leave", true);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let label = if self.last_screen == Screen::Game {
                            "保存设置并继续"
                        } else {
                            "保存并返回"
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(label).color(Color32::WHITE))
                                    .fill(TEAL),
                            )
                            .clicked()
                        {
                            save_config(self, ctx);
                            self.screen = self.last_screen;
                            if let Some(video) = &self.video {
                                video.resume();
                            }
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(frame())
            .show(ctx, |ui| {
                apply_palette(ui, accent);
                let compact = ui.available_height() < 560.0;
                if compact {
                    ui.spacing_mut().item_spacing.y = 5.0;
                }
                let pane_id = match tab {
                    Tab::General => "general",
                    Tab::Display => "display",
                    Tab::Audio => "audio",
                    Tab::Font => "font",
                };
                egui::ScrollArea::vertical()
                    .id_salt(pane_id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match tab {
                        Tab::General if ui.available_width() >= 820.0 && !compact => ui.columns(2, |cols| {
                            text_settings(&mut cols[0], &mut self.config);
                            preview(&mut cols[1], &self.config, self.background.as_ref());
                        }),
                        Tab::General => {
                            text_settings(ui, &mut self.config);
                            preview(ui, &self.config, self.background.as_ref());
                        }
                        Tab::Display => display_settings(ui, &mut self.config),
                        Tab::Audio => {
                            section(ui, "音量设置");
                            percent_slider(ui, "背景音乐", &mut self.config.bgm_volume, 0.0);
                            percent_slider(ui, "角色语音", &mut self.config.voice_volume, 0.0);
                            section(ui, "操作与外观");
                            ui.checkbox(&mut self.config.click_to_advance, "鼠标点击推进对白");
                            percent_slider(
                                ui,
                                "角色名牌不透明度",
                                &mut self.config.nameplate_opacity,
                                0.1,
                            );
                            ui.horizontal_wrapped(|ui| {
                                ui.label("强调色主题");
                                for (id, label) in [(0, "薄荷"), (1, "珊瑚"), (2, "金色")] {
                                    if ui
                                        .selectable_label(self.config.accent_theme == id, label)
                                        .clicked()
                                    {
                                        self.config.accent_theme = id;
                                    }
                                }
                            });
                        }
                        Tab::Font => font_settings(
                            ui,
                            ctx,
                            &mut self.config,
                            &self.game_config,
                            &mut self.font_notice,
                            &self.config_path,
                        ),
                    });
            });

        if confirm(
            ctx,
            "settings_reset",
            "恢复默认设置",
            "将所有选项恢复为默认值？",
            "恢复默认",
        ) {
            self.config = Config::default();
            self.font_notice =
                crate::fonts::load_fonts(ctx, &self.game_config.font, &self.config.font_choice);
            crate::fonts::refresh_styles(ctx);
            ctx.data_mut(|d| d.insert_temp(tab_id, Tab::General));
        }
        if confirm(
            ctx,
            "settings_leave",
            "返回主菜单",
            "未保存的剧情进度将丢失。",
            "返回主菜单",
        ) {
            save_config(self, ctx);
            self.video = None;
            self.video_skip_confirm = false;
            self.background = load_texture(ctx, &self.game_config.get_background_path());
            self.last_screen = Screen::Menu;
            self.screen = Screen::Menu;
        }
    }
}

fn apply_palette(ui: &mut egui::Ui, accent: Color32) {
    ui.visuals_mut().clone_from(&egui::Visuals::light());
    let visuals = ui.visuals_mut();
    visuals.override_text_color = Some(INK);
    visuals.selection.bg_fill = PEACH;
    visuals.selection.stroke = Stroke::new(1.0_f32, accent);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.hovered.bg_fill = accent.gamma_multiply(0.16);
    ui.style_mut().interaction.selectable_labels = false;
    ui.spacing_mut().slider_width = (ui.available_width() - 102.0).clamp(56.0, 246.0);
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(6.0);
    egui::Frame::NONE
        .fill(PEACH)
        .corner_radius(5)
        .inner_margin(9)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(16.0).strong().color(INK));
        });
    ui.add_space(8.0);
}

fn percent_slider(ui: &mut egui::Ui, label: &str, value: &mut f32, minimum: f32) {
    ui.label(label);
    ui.add(
        egui::Slider::new(value, minimum..=1.0)
            .custom_formatter(|value, _| format!("{:.0}%", value * 100.0))
            .custom_parser(|value| {
                value
                    .trim()
                    .trim_end_matches('%')
                    .parse::<f64>()
                    .ok()
                    .map(|v| v / 100.0)
            }),
    );
    ui.add_space(8.0);
}

fn text_settings(ui: &mut egui::Ui, config: &mut Config) {
    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(56.0, 246.0);
    section(ui, "文字设置");
    for (label, value, range, suffix) in [
        (
            "文字显示速度",
            &mut config.text_speed,
            5.0..=100.0,
            " 字/秒",
        ),
        ("自动播放间隔", &mut config.auto_delay, 0.5..=8.0, " 秒"),
        ("对白字号", &mut config.dialog_font_size, 14.0..=26.0, " pt"),
    ] {
        ui.label(label);
        ui.add(egui::Slider::new(value, range).suffix(suffix));
        ui.add_space(8.0);
    }
    percent_slider(ui, "对白框不透明度", &mut config.dialog_opacity, 0.1);
    ui.label("对白框高度（占屏幕比例）");
    ui.add(
        egui::Slider::new(&mut config.dialog_height, 0.14..=0.6)
            .custom_formatter(|value, _| format!("{:.0}%", value * 100.0)),
    );
    ui.add_space(8.0);
}

fn preview(ui: &mut egui::Ui, config: &Config, background: Option<&egui::TextureHandle>) {
    section(ui, "对白预览");
    let preview_height = if ui.available_height() < 420.0 { 150.0 } else { 260.0 };
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), preview_height), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, TEAL);
    if let Some(texture) = background {
        painter.image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let sample = egui::Rect::from_min_max(
        rect.left_top() + egui::vec2(8.0, rect.height() * 0.42),
        rect.right_bottom() - egui::vec2(8.0, 8.0),
    );
    painter.rect_filled(
        sample,
        5.0,
        Color32::from_rgba_unmultiplied(
            15,
            18,
            28,
            (config.dialog_opacity.clamp(0.1, 1.0) * 255.0) as u8,
        ),
    );
    let id = ui.id().with("preview_time");
    let now = ui.input(|i| i.time);
    let speed = config.text_speed.clamp(5.0, 100.0);
    let (last_speed, start) = ui
        .ctx()
        .data(|d| d.get_temp::<(f32, f64)>(id))
        .unwrap_or((speed, now));
    let start = if last_speed == speed { start } else { now };
    ui.ctx().data_mut(|d| d.insert_temp(id, (speed, start)));
    let line = "雨停了，远处的灯一盏盏亮起来。";
    let elapsed = (now - start) % (line.chars().count() as f64 / f64::from(speed) + 2.0);
    let text: String = line
        .chars()
        .take((elapsed * f64::from(speed)) as usize)
        .collect();
    if ui.is_rect_visible(rect) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
    let galley = painter.layout(
        text,
        egui::FontId::proportional(config.dialog_font_size.clamp(14.0, 26.0)),
        Color32::WHITE,
        (sample.width() - 20.0).max(1.0),
    );
    painter
        .with_clip_rect(sample.intersect(ui.clip_rect()))
        .galley(sample.min + egui::vec2(10.0, 10.0), galley, Color32::WHITE);
    ui.allocate_space(Vec2::new(0.0, preview_height + 8.0));
}

fn font_settings(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    config: &mut Config,
    game: &crate::config::GameConfig,
    notice: &mut String,
    config_path: &str,
) {
    section(ui, "字体");
    ui.label(RichText::new(notice.as_str()).color(INK));
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "把 .ttf / .otf / .ttc 放进 assets/font，并在 assets/game.json 的 \"font\" 填入文件名（可留空）。",
        )
        .size(13.0)
        .color(INK),
    );
    ui.add_space(8.0);

    let fonts = crate::fonts::available_fonts();
    let current = if config.font_choice.trim().is_empty() {
        "自动（game.json / 系统字体）".to_string()
    } else {
        crate::fonts::font_name(&config.font_choice).to_string()
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("使用字体");
        egui::ComboBox::from_id_salt("font_choice")
            .selected_text(current)
            .width(240.0)
            .show_ui(ui, |ui| {
                let mut changed = false;
                if ui
                    .selectable_label(config.font_choice.is_empty(), "自动（game.json / 系统字体）")
                    .clicked()
                {
                    config.font_choice.clear();
                    changed = true;
                }
                for path in &fonts {
                    let name = crate::fonts::font_name(path);
                    if ui
                        .selectable_label(config.font_choice == *path, name)
                        .clicked()
                    {
                        config.font_choice = path.clone();
                        changed = true;
                    }
                }
                if changed {
                    *notice = crate::fonts::load_fonts(ctx, &game.font, &config.font_choice);
                    crate::fonts::refresh_styles(ctx);
                }
            });
    });

    ui.add_space(8.0);
    if fonts.is_empty() {
        ui.label(
            RichText::new("assets/font 里还没有字体文件。放入字体后返回本页即可看到。")
                .size(13.0)
                .color(Color32::from_rgb(150, 96, 78)),
        );
    } else {
        ui.label(RichText::new("可用字体").strong());
        for path in &fonts {
            ui.label(
                RichText::new(format!("· {}", crate::fonts::font_name(path)))
                    .size(13.0)
                    .color(INK),
            );
        }
    }

    ui.add_space(10.0);
    section(ui, "文件位置");
    ui.label(RichText::new(format!("设置文件：{config_path}")).size(13.0));
    ui.label(RichText::new("存档目录：save/").size(13.0));
    if ui.button("重新读取字体列表").clicked() {
        *notice = crate::fonts::load_fonts(ctx, &game.font, &config.font_choice);
        crate::fonts::refresh_styles(ctx);
    }
}

fn display_settings(ui: &mut egui::Ui, config: &mut Config) {
    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(56.0, 246.0);
    section(ui, "显示设置");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut config.fullscreen, false, "窗口");
        ui.selectable_value(&mut config.fullscreen, true, "全屏");
    });
    ui.add_enabled_ui(!config.fullscreen, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, width, height) in [
                ("16:9", 1280, 720),
                ("16:10", 1280, 800),
                ("4:3", 1024, 768),
            ] {
                if ui
                    .selectable_label(
                        config.window_width == width && config.window_height == height,
                        label,
                    )
                    .clicked()
                {
                    config.window_width = width;
                    config.window_height = height;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut config.window_width)
                    .range(800..=3840)
                    .prefix("宽 "),
            );
            ui.add(
                egui::DragValue::new(&mut config.window_height)
                    .range(600..=2160)
                    .prefix("高 "),
            );
        });
    });
    ui.add_space(8.0);
    percent_slider(ui, "主菜单不透明度", &mut config.menu_opacity, 0.1);
    ui.checkbox(&mut config.show_fps, "性能监视器");
}

fn save_config(app: &NgalApp, ctx: &egui::Context) {
    app.config.save(&app.config_path);
    ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(app.config.fullscreen));
    if !app.config.fullscreen {
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
            app.config.window_width as f32,
            app.config.window_height as f32,
        )));
    }
}

fn set_confirmation(ctx: &egui::Context, id: &str, open: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(id), open));
}

fn confirm(ctx: &egui::Context, id: &str, title: &str, message: &str, action: &str) -> bool {
    if !ctx
        .data(|d| d.get_temp::<bool>(egui::Id::new(id)))
        .unwrap_or(false)
    {
        return false;
    }
    let mut accepted = false;
    egui::Modal::new(egui::Id::new((id, "modal"))).show(ctx, |ui| {
        ui.heading(title);
        ui.label(message);
        ui.horizontal_wrapped(|ui| {
            if ui.button("取消").clicked() {
                set_confirmation(ctx, id, false);
            }
            if ui.button(action).clicked() {
                set_confirmation(ctx, id, false);
                accepted = true;
            }
        });
    });
    accepted
}
