use crate::app::{NgalApp, Screen};
use crate::save::SaveData;
use crate::texture::load_texture;
use eframe::egui::{
    self, Color32, FontId, Pos2, Rect, RichText, Stroke, StrokeKind, Ui, UiBuilder, Vec2,
};

pub fn dialog_rect(screen: Rect, height_ratio: f32) -> Rect {
    let ratio = height_ratio.clamp(0.14, 0.6);
    let (height, margin) = if cfg!(target_os = "android") {
        (
            (screen.height() * ratio).max(96.0).min(screen.height() * 0.7),
            10.0,
        )
    } else if screen.width() < 640.0 {
        (
            (screen.height() * ratio.max(0.2)).max(160.0).min(screen.height() * 0.7),
            (screen.width() * 0.025).clamp(8.0, 16.0),
        )
    } else {
        ((screen.height() * ratio).max(120.0), 20.0)
    };
    Rect::from_min_max(
        Pos2::new(screen.left() + margin, screen.bottom() - height - margin),
        Pos2::new(screen.right() - margin, screen.bottom() - margin),
    )
}

pub fn draw_dialog(ui: &mut Ui, screen: Rect, app: &mut NgalApp, ctx: &egui::Context) -> bool {
    if app.line_index >= app.parser.nodes.len() {
        app.screen = Screen::Menu;
        app.last_screen = Screen::Menu;
        let default_bg_path = app.game_config.get_background_path();
        app.background = load_texture(ctx, &default_bg_path);
        app.current_bg_path = Some(default_bg_path);
        return false;
    }

    let mut interacted = false;

    // ==========================================
    // 0. 如果开启了历史记录面板（Log / Backlog）
    // ==========================================
    let touch = cfg!(target_os = "android");
    if app.show_log {
        let margin = (screen.width().min(screen.height()) * 0.06).clamp(8.0, 40.0);
        let log_rect = Rect::from_min_max(
            Pos2::new(screen.left() + margin, screen.top() + margin),
            Pos2::new(screen.right() - margin, screen.bottom() - margin),
        );

        // 半透明毛玻璃背景遮罩
        ui.painter()
            .rect_filled(screen, 0.0, Color32::from_black_alpha(180));
        ui.painter().rect_filled(
            log_rect,
            12.0,
            Color32::from_rgba_premultiplied(18, 22, 38, 245),
        );
        ui.painter().rect_stroke(
            log_rect,
            12.0,
            Stroke::new(1.5_f32, Color32::from_rgb(70, 130, 180)),
            StrokeKind::Inside,
        );

        let mut close_log = false;
        let mut jump_target_index: Option<usize> = None;

        ui.allocate_new_ui(UiBuilder::new().max_rect(log_rect.shrink(12.0)), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("对话历史")
                        .size(16.0)
                        .strong()
                        .color(Color32::from_rgb(255, 220, 90)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized(
                            [64.0, if touch { 44.0 } else { 24.0 }],
                            egui::Button::new("关闭"),
                        )
                        .clicked()
                    {
                        close_log = true;
                    }
                });
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            // 滚动区域展示历史记录
            egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .show(ui, |ui| {
                    for (idx, (speaker, text)) in app.history.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let speaker_text = if speaker.is_empty() {
                                "旁白".to_string()
                            } else {
                                speaker.clone()
                            };

                            let item_text = format!("【{}】: {}", speaker_text, text);
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(item_text)
                                            .size(14.0)
                                            .color(Color32::from_rgb(220, 220, 220)),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                jump_target_index = Some(idx);
                            }
                        });
                        ui.add_space(6.0);
                    }
                });
        });

        if close_log {
            app.show_log = false;
        }

        if let Some(history_idx) = jump_target_index {
            if history_idx < app.history.len() {
                let target_text = &app.history[history_idx].1;
                for (n_idx, node) in app.parser.nodes.iter().enumerate() {
                    if let Some(txt) = &node.text {
                        if txt == target_text {
                            app.line_index = n_idx;
                            app.execute_node(ctx);
                            app.show_log = false;
                            break;
                        }
                    }
                }
            }
        }

        // Closing the backlog or jumping from it must not also advance the story.
        return true;
    }

    // ==========================================
    // 1. 底层：对话框与工具菜单
    // ==========================================
    let mut dialog_rect = dialog_rect(screen, app.config.dialog_height);
    let box_height = dialog_rect.height();

    let name_x = dialog_rect.left();
    if let Some((head, texture)) = app
        .head
        .as_ref()
        .and_then(|head| head.texture.as_ref().map(|texture| (&head.image, texture)))
    {
        let diameter = (box_height * 0.75 * head.scale)
            .min(box_height)
            .min(dialog_rect.width() * 0.2);
        if diameter > 0.0 && head.opacity > 0.0 {
            let radius = diameter / 2.0;
            let center = Pos2::new(name_x + radius, dialog_rect.center().y);
            let size = texture.size_vec2();
            let crop = Vec2::splat(size.x.min(size.y)) / size;
            let mut mesh = egui::Mesh::with_texture(texture.id());
            let tint = Color32::WHITE.gamma_multiply(head.opacity);
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center,
                uv: Pos2::new(0.5, 0.5),
                color: tint,
            });
            for index in 0..=48 {
                let angle = std::f32::consts::TAU * index as f32 / 48.0;
                let direction = Vec2::angled(angle);
                let x = if head.flip { -direction.x } else { direction.x };
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: center + direction * radius,
                    uv: Pos2::new(0.5 + x * crop.x / 2.0, 0.5 + direction.y * crop.y / 2.0),
                    color: tint,
                });
                if index > 0 {
                    mesh.add_triangle(0, index, index + 1);
                }
            }
            ui.painter().add(egui::Shape::mesh(mesh));
            dialog_rect.min.x += diameter + 10.0;
        }
    }

    // 角色名字
    let (accent_r, accent_g, accent_b) = app.config.accent_color();
    let accent = Color32::from_rgb(accent_r, accent_g, accent_b);
    if !app.speaker.is_empty() {
        let font_id = FontId::proportional(16.0);
        let galley = ui.painter().layout_no_wrap(
            app.speaker.clone(),
            font_id,
            Color32::from_rgb(250, 250, 245),
        );
        let padding = 16.0;
        let name_size = Vec2::new(galley.size().x + padding * 2.0, galley.size().y + 10.0);
        let name_pos = Pos2::new(name_x, dialog_rect.top() - name_size.y - 6.0);
        let name_rect = Rect::from_min_size(name_pos, name_size);

        let name_alpha = (app.config.nameplate_opacity.clamp(0.1, 1.0) * 255.0) as u8;
        ui.painter().rect_filled(
            name_rect,
            7.0,
            Color32::from_rgba_premultiplied(
                (accent_r as f32 * 0.22) as u8,
                (accent_g as f32 * 0.22) as u8,
                (accent_b as f32 * 0.22) as u8,
                name_alpha,
            ),
        );
        ui.painter().rect_stroke(
            name_rect,
            7.0,
            Stroke::new(1.0_f32, accent.gamma_multiply(0.75)),
            StrokeKind::Inside,
        );

        let text_pos = name_rect.min + Vec2::new(padding, 5.0);
        ui.painter()
            .galley(text_pos, galley, Color32::from_rgb(250, 250, 245));
    }

    // 对话框背景与边框
    let alpha = (app.config.dialog_opacity * 255.0).clamp(0.0, 255.0) as u8;
    let bg_color = Color32::from_rgba_premultiplied(15, 18, 28, alpha);
    let border_color = accent.gamma_multiply(0.55).linear_multiply(alpha as f32 / 255.0);

    ui.painter().rect_filled(dialog_rect, 10.0, bg_color);
    ui.painter().rect_stroke(
        dialog_rect,
        10.0,
        Stroke::new(1.5_f32, border_color),
        StrokeKind::Inside,
    );

    // Keep dialogue full-width and anchor the persistent toolbar to its lower-right.
    let content_rect = dialog_rect.shrink(if touch { 8.0 } else { 18.0 });
    let toolbar_height = if touch {
        let columns = ((content_rect.width() + 4.0) / 64.0).floor().max(1.0) as usize;
        40.0 * 9_usize.div_ceil(columns) as f32
    } else if content_rect.width() < 520.0 {
        56.0
    } else {
        28.0
    };
    let text_rect = Rect::from_min_max(
        content_rect.min,
        Pos2::new(
            content_rect.right(),
            (content_rect.bottom() - toolbar_height).max(content_rect.top()),
        ),
    );
    ui.allocate_new_ui(UiBuilder::new().max_rect(text_rect), |ui| {
        let Some(current_node) = app.parser.nodes.get(app.line_index) else {
            return;
        };
        let display_text = if app.waiting_input {
            app.input_prompt.clone()
        } else if !current_node.choices.is_empty() {
            current_node
                .text
                .clone()
                .unwrap_or_else(|| "请选择分支".to_string())
        } else {
            app.typewriter.visible_text().to_string()
        };
        let label = egui::Label::new(
            RichText::new(display_text)
                .size(app.config.dialog_font_size)
                .color(Color32::from_rgb(240, 240, 240)),
        )
        .wrap();
        if touch {
            egui::ScrollArea::vertical()
                .id_salt(app.line_index)
                .max_height(text_rect.height())
                .show(ui, |ui| {
                    ui.add(label.selectable(false));
                });
        } else {
            ui.add(label);
        }
    });

    let toolbar_rect = Rect::from_min_max(
        Pos2::new(
            content_rect.left(),
            (content_rect.bottom() - toolbar_height).max(content_rect.top()),
        ),
        content_rect.max,
    );
    let toolbar_builder = UiBuilder::new().max_rect(toolbar_rect);
    let modal_open = app.waiting_input || !app.parser.nodes[app.line_index].choices.is_empty();
    let toolbar_builder = if touch && modal_open {
        toolbar_builder.disabled()
    } else {
        toolbar_builder
    };
    ui.allocate_new_ui(toolbar_builder, |ui| {
        let mut draw_controls = |ui: &mut Ui| {
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
                |ui| {
                    let accent = app.config.accent_color();
                    let hover_time = ctx.input(|input| input.time) as f32;
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(40));
                    let toolbar_btn = |ui: &mut Ui, label: &str, active: bool| -> bool {
                        let text = if active {
                            format!("{label} ·")
                        } else {
                            label.to_owned()
                        };
                        if touch {
                            let text = RichText::new(text).size(12.0).color(if active {
                                Color32::from_rgb(accent.0, accent.1, accent.2)
                            } else {
                                Color32::WHITE
                            });
                            return ui
                                .add_sized(
                                    [60.0, 36.0],
                                    egui::Button::new(text).wrap_mode(egui::TextWrapMode::Truncate),
                                )
                                .clicked();
                        }
                        let response = ui
                            .add(
                                egui::Label::new(RichText::new(text).size(12.0).strong().color(
                                    if active {
                                        Color32::from_rgb(accent.0, accent.1, accent.2)
                                    } else {
                                        Color32::from_rgb(235, 240, 238)
                                            .gamma_multiply(0.92 + 0.08 * (hover_time.sin().abs()))
                                    },
                                ))
                                .selectable(false)
                                .sense(egui::Sense::click()),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(if active {
                                format!("{label}（已开启）")
                            } else {
                                label.to_owned()
                            });
                        response.clicked()
                    };

                    if toolbar_btn(ui, "设置", false) {
                        interacted = true;
                        app.last_screen = Screen::Game;
                        app.screen = Screen::Settings;
                    }
                    if toolbar_btn(ui, "存档", false) {
                        interacted = true;
                        app.last_screen = Screen::Game;
                        app.screen = Screen::Save;
                        app.saveload_cache_dirty = true;
                    }
                    if toolbar_btn(ui, "快存", false) {
                        interacted = true;
                        let data = app.create_save_data();
                        if SaveData::save_to_slot(99, &data).is_ok() {
                            app.save_slots_cache.insert(99, Some(data));
                            app.save_thumb_cache.insert(99, None);
                            app.save_notice = Some(("快速存档已保存".into(), 2.0));
                        } else {
                            app.save_notice = Some(("快速存档失败".into(), 4.0));
                        }
                    }
                    if toolbar_btn(ui, "快读", false) {
                        interacted = true;
                        match SaveData::load_from_slot(99) {
                            Some(data) => app.load_save_data(data, ctx),
                            None => app.save_notice = Some(("没有可读取的快速存档".into(), 3.0)),
                        }
                    }
                    if toolbar_btn(ui, "读档", false) {
                        interacted = true;
                        app.last_screen = Screen::Game;
                        app.screen = Screen::Load;
                        app.saveload_cache_dirty = true;
                    }
                    if toolbar_btn(ui, "历史", false) {
                        interacted = true;
                        app.show_log = !app.show_log;
                    }
                    if toolbar_btn(ui, "跳过", app.is_skipping) {
                        interacted = true;
                        app.is_skipping = !app.is_skipping;
                    }
                    if toolbar_btn(ui, "自动", app.auto_play) {
                        interacted = true;
                        app.auto_play = !app.auto_play;
                    }
                    if touch && toolbar_btn(ui, "隐藏", false) {
                        interacted = true;
                        app.hide_ui = true;
                    }
                },
            );
        };
        if touch {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            draw_controls(ui);
        } else {
            ui.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), draw_controls);
        }
    });

    // ==========================================
    // 2. Choose 选择支或 Input 输入状态
    // ==========================================
    let Some(current_node) = app.parser.nodes.get(app.line_index) else {
        return interacted;
    };
    if !current_node.choices.is_empty() {
        let choices = current_node.choices.clone();
        let row_height = if touch { 44.0 } else { 38.0 };
        let box_height = (choices.len() as f32 * (row_height + 8.0)) + 76.0;
        let center_rect = Rect::from_center_size(
            screen.center(),
            Vec2::new(
                480.0_f32.min(screen.width() - 16.0),
                box_height.min(screen.height() - 16.0),
            ),
        );

        ui.painter()
            .rect_filled(screen, 0.0, Color32::from_black_alpha(100));

        ui.painter().rect_filled(
            center_rect,
            12.0,
            Color32::from_rgba_premultiplied(18, 22, 38, 245),
        );
        ui.painter().rect_stroke(
            center_rect,
            12.0,
            Stroke::new(1.5_f32, Color32::from_rgb(70, 130, 180)),
            StrokeKind::Inside,
        );

        ui.allocate_new_ui(UiBuilder::new().max_rect(center_rect.shrink(20.0)), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("请做出你的选择")
                        .size(18.0)
                        .strong()
                        .color(Color32::from_rgb(255, 220, 90)),
                );
                ui.add_space(14.0);
                egui::ScrollArea::vertical()
                    .id_salt(app.line_index)
                    .show(ui, |ui| {
                        for (text, target) in choices {
                            let btn = ui.add_sized(
                                Vec2::new(ui.available_width().min(400.0), row_height),
                                egui::Button::new(
                                    RichText::new(&text).size(16.0).color(Color32::WHITE),
                                )
                                .wrap(),
                            );
                            if btn.clicked() {
                                app.jump_to_label(&target, ctx);
                            }
                            ui.add_space(6.0);
                        }
                    });
            });
        });
        return true;
    }

    if app.waiting_input {
        let dialog_size = Vec2::new(
            440.0_f32.min(screen.width() - 16.0),
            if touch {
                (screen.height() * 0.42).clamp(150.0, 260.0)
            } else {
                200.0_f32.min(screen.height() - 16.0)
            },
        );
        let dialog_center = Pos2::new(
            screen.center().x,
            if touch {
                screen.top() + dialog_size.y * 0.6
            } else {
                screen.center().y
            },
        );
        let center_rect = Rect::from_center_size(dialog_center, dialog_size);

        ui.painter()
            .rect_filled(screen, 0.0, Color32::from_black_alpha(100));

        ui.painter().rect_filled(
            center_rect,
            12.0,
            Color32::from_rgba_premultiplied(18, 22, 38, 245),
        );
        ui.painter().rect_stroke(
            center_rect,
            12.0,
            Stroke::new(1.5_f32, Color32::from_rgb(70, 130, 180)),
            StrokeKind::Inside,
        );

        ui.allocate_new_ui(UiBuilder::new().max_rect(center_rect.shrink(20.0)), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let prompt_title = if app.input_prompt.is_empty() {
                        "请输入内容"
                    } else {
                        &app.input_prompt
                    };
                    ui.label(
                        RichText::new(prompt_title)
                            .size(18.0)
                            .strong()
                            .color(Color32::from_rgb(255, 220, 90)),
                    );
                    ui.add_space(16.0);
                    #[cfg(target_os = "android")]
                    let enter = {
                        let label = if app.input_buffer.is_empty() {
                            "点击输入"
                        } else {
                            &app.input_buffer
                        };
                        if ui.button(label).clicked() {
                            if let Some(request) = &app.android_ime_request {
                                if !request.swap(true, std::sync::atomic::Ordering::AcqRel) {
                                    crate::android_request_ime(&app.input_buffer);
                                }
                            }
                        }
                        false
                    };
                    #[cfg(not(target_os = "android"))]
                    let enter = ui
                        .add(
                            egui::TextEdit::singleline(&mut app.input_buffer)
                                .desired_width(ui.available_width().min(360.0)),
                        )
                        .lost_focus()
                        && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(16.0);
                    if ui
                        .add_sized(
                            Vec2::new(120.0, if touch { 44.0 } else { 32.0 }),
                            egui::Button::new(RichText::new("确定").size(15.0)),
                        )
                        .clicked()
                        || enter
                    {
                        if !app.input_buffer.is_empty() {
                            app.parser
                                .variables
                                .insert(app.input_var_name.clone(), app.input_buffer.clone());
                        }
                        app.waiting_input = false;
                        app.advance(ctx);
                    }
                });
            });
        });
        return true;
    }
    interacted
}
