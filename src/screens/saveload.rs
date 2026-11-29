use crate::app::{NgalApp, Screen};
use crate::save::SaveData;
use crate::texture::load_texture;
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Stroke, Vec2};

const PAPER: Color32 = Color32::from_rgb(255, 250, 247);
const PEACH: Color32 = Color32::from_rgb(250, 219, 207);
const CORAL: Color32 = Color32::from_rgb(179, 74, 56);
const INK: Color32 = Color32::from_rgb(53, 38, 45);
const LINE: Color32 = Color32::from_rgb(220, 176, 165);
const TEAL: Color32 = Color32::from_rgb(28, 103, 90);

impl NgalApp {
    pub(crate) fn draw_saveload(&mut self, ctx: &egui::Context, is_save: bool) {
        if self.saveload_cache_dirty {
            self.save_slots_cache.clear();
            self.save_thumb_cache.clear();
            for slot in std::iter::once(99).chain(1..=80) {
                self.save_slots_cache
                    .insert(slot, SaveData::load_from_slot(slot));
                self.save_thumb_cache.insert(slot, None);
            }
            self.saveload_cache_dirty = false;
        }

        let page_id = egui::Id::new("save_page");
        let mut page = ctx
            .data(|data| data.get_temp::<usize>(page_id))
            .unwrap_or(0)
            .min(9);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(PAPER))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let (accent_r, accent_g, accent_b) = self.config.accent_color();
                let accent = Color32::from_rgb(accent_r, accent_g, accent_b);
                let page_anim = ctx.animate_bool(egui::Id::new(("save_page_anim", page)), true);
                ui.set_opacity(0.82 + 0.18 * page_anim);
                ui.painter().rect_filled(screen, 0.0, PAPER);
                ui.painter().rect_filled(
                    Rect::from_min_size(screen.min, Vec2::new(screen.width(), 12.0)),
                    0.0,
                    accent,
                );

                let narrow = screen.width() < 780.0;
                let margin = (screen.width() * 0.035).clamp(14.0, 42.0);
                let header_h = if narrow { 122.0 } else { 86.0 };
                let header = Rect::from_min_size(
                    screen.min + Vec2::new(margin, 22.0),
                    Vec2::new((screen.width() - margin * 2.0).max(1.0), header_h),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(header), |ui| {
                    if narrow {
                        ui.vertical(|ui| {
                            draw_title(ui, is_save);
                            ui.horizontal_wrapped(|ui| draw_page_tabs(ui, &mut page));
                        });
                    } else {
                        ui.horizontal(|ui| {
                            draw_title(ui, is_save);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| draw_page_tabs(ui, &mut page),
                            );
                        });
                    }
                });
                ctx.data_mut(|data| data.insert_temp(page_id, page));

                let body_top = header.bottom() + 8.0;
                let right_w = if narrow {
                    0.0
                } else {
                    (screen.width() * 0.16).clamp(180.0, 260.0)
                };
                let gap = if narrow { 0.0 } else { 18.0 };
                let body_w = (screen.width() - margin * 2.0 - right_w - gap).max(1.0);
                let body_h = (screen.bottom() - body_top - 20.0).max(120.0);
                let list_rect = Rect::from_min_size(
                    Pos2::new(screen.left() + margin, body_top),
                    Vec2::new(body_w, body_h),
                );
                let side_rect = Rect::from_min_size(
                    Pos2::new(list_rect.right() + gap, body_top + 10.0),
                    Vec2::new(right_w, (body_h * 0.55).min(260.0)),
                );

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("save_slots_list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let slots: Vec<usize> =
                                crate::config::Config::save_slot_range(page + 1).collect();
                            let cols = 2;
                            let gap = 12.0;
                            let card_w = ((ui.available_width() - gap * (cols - 1) as f32)
                                / cols as f32)
                                .max(1.0);
                            for row in slots.chunks(cols) {
                                ui.horizontal(|ui| {
                                    for &slot in row {
                                        draw_slot_card(
                                            self, ctx, ui, slot, card_w, is_save, accent,
                                        );
                                        ui.add_space(gap);
                                    }
                                });
                                ui.add_space(gap);
                            }
                        });
                });

                if !narrow {
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(side_rect), |ui| {
                        egui::Frame::NONE
                            .fill(PEACH)
                            .stroke(Stroke::new(1.0_f32, LINE))
                            .corner_radius(6)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_min_size(side_rect.size() - Vec2::splat(24.0));
                                ui.vertical_centered(|ui| {
                                    ui.add_space(20.0);
                                    ui.label(
                                        RichText::new(&self.game_config.title)
                                            .size(20.0)
                                            .strong()
                                            .color(INK),
                                    );
                                    ui.label(
                                        RichText::new(if is_save {
                                            "保存进度"
                                        } else {
                                            "读取进度"
                                        })
                                        .size(13.0)
                                        .color(CORAL),
                                    );
                                    ui.add_space(28.0);
                                    if ui
                                        .add_sized(
                                            Vec2::new(ui.available_width(), 54.0),
                                            egui::Button::new(
                                                RichText::new("返回标题画面").size(16.0),
                                            )
                                            .fill(PAPER),
                                        )
                                        .clicked()
                                    {
                                        self.screen = Screen::Menu;
                                        self.last_screen = Screen::Menu;
                                        self.video = None;
                                        self.background = load_texture(
                                            ctx,
                                            &self.game_config.get_background_path(),
                                        );
                                    }
                                    ui.add_space(12.0);
                                    if ui
                                        .add_sized(
                                            Vec2::new(ui.available_width(), 54.0),
                                            egui::Button::new(
                                                RichText::new("取消并返回").size(16.0),
                                            )
                                            .fill(Color32::from_rgb(238, 236, 235)),
                                        )
                                        .clicked()
                                    {
                                        self.screen = self.last_screen;
                                        if let Some(video) = &self.video {
                                            video.resume();
                                        }
                                    }
                                });
                            });
                    });
                }
                if let Some((message, seconds)) = &mut self.save_notice {
                    *seconds -= ctx.input(|input| input.stable_dt);
                    ui.painter().text(
                        screen.right_bottom() - Vec2::new(margin, 10.0),
                        egui::Align2::RIGHT_BOTTOM,
                        message,
                        FontId::proportional(14.0),
                        TEAL,
                    );
                    if *seconds > 0.0 {
                        ctx.request_repaint();
                    } else {
                        self.save_notice = None;
                    }
                }
            });
    }
}

fn draw_title(ui: &mut egui::Ui, is_save: bool) {
    ui.vertical(|ui| {
        ui.label(
            RichText::new(if is_save { "SAVE" } else { "LOAD" })
                .size(30.0)
                .strong()
                .color(CORAL),
        );
        ui.label(
            RichText::new(if is_save {
                "保存进度"
            } else {
                "读取存档"
            })
            .size(14.0)
            .strong()
            .color(INK),
        );
    });
}

fn draw_page_tabs(ui: &mut egui::Ui, page: &mut usize) {
    for index in 0..10 {
        let label = (index + 1).to_string();
        let selected = *page == index;
        if ui
            .add(
                egui::Button::new(RichText::new(label).size(12.0).strong())
                    .fill(if selected { PEACH } else { PAPER })
                    .stroke(Stroke::new(1.0_f32, if selected { CORAL } else { LINE })),
            )
            .clicked()
        {
            *page = index;
        }
    }
}

fn draw_slot_card(
    app: &mut NgalApp,
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    slot: usize,
    width: f32,
    is_save: bool,
    accent: Color32,
) {
    let save_data = app.save_slots_cache.get(&slot).cloned().flatten();
    let thumb = if let Some(Some(texture)) = app.save_thumb_cache.get(&slot) {
        Some(texture.clone())
    } else if let Some(path) = save_data
        .as_ref()
        .and_then(|data| data.background_path.as_deref())
    {
        let texture = load_texture(ctx, path);
        app.save_thumb_cache.insert(slot, texture.clone());
        texture
    } else {
        None
    };
    let compact = width < 520.0;
    egui::Frame::NONE
        .fill(PEACH)
        .stroke(Stroke::new(1.0_f32, accent))
        .corner_radius(5)
        .inner_margin(6)
        .show(ui, |ui| {
            ui.set_width((width - 12.0).max(1.0));
            ui.horizontal(|ui| {
                let thumb_w = if compact {
                    88.0
                } else {
                    (width * 0.42).clamp(150.0, 300.0)
                };
                let thumb_h = if compact { 104.0 } else { 118.0 };
                let (image_rect, _) =
                    ui.allocate_exact_size(Vec2::new(thumb_w, thumb_h), egui::Sense::hover());
                ui.painter()
                    .rect_filled(image_rect, 2.0, Color32::from_rgb(245, 241, 239));
                if let Some(texture) = &thumb {
                    ui.painter().image(
                        texture.id(),
                        image_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter().text(
                        image_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if save_data.is_some() {
                            "无预览图"
                        } else {
                            "NO DATA"
                        },
                        FontId::proportional(14.0),
                        Color32::from_gray(145),
                    );
                }
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.set_width((width - thumb_w - 30.0).max(110.0));
                    let slot_title = if slot == 99 {
                        "快速存档".to_string()
                    } else {
                        format!("存档 {:02}", slot)
                    };
                    let preview = save_data
                        .as_ref()
                        .map(|data| data.preview_text.chars().take(24).collect::<String>())
                        .filter(|text| !text.is_empty())
                        .unwrap_or(slot_title);
                    ui.add_sized(
                        Vec2::new(ui.available_width(), 26.0),
                        egui::Label::new(RichText::new(preview).size(15.0).strong().color(INK))
                            .truncate(),
                    );
                    let date = save_data
                        .as_ref()
                        .map(|data| data.timestamp.as_str())
                        .unwrap_or("空槽位");
                    ui.label(RichText::new(date).size(11.0).color(Color32::from_gray(90)));
                    let mut note = save_data
                        .as_ref()
                        .map(|data| data.note.clone())
                        .unwrap_or_default();
                    let note_response = ui.add_enabled(
                        save_data.is_some(),
                        egui::TextEdit::singleline(&mut note)
                            .hint_text("添加备注")
                            .desired_width(ui.available_width()),
                    );
                    if note_response.changed() {
                        if let Some(mut data) = save_data.clone() {
                            data.note = note.clone();
                            match SaveData::save_to_slot(slot, &data) {
                                Ok(()) => {
                                    app.save_slots_cache.insert(slot, Some(data));
                                }
                                Err(err) => {
                                    app.save_notice = Some((format!("备注保存失败：{err}"), 4.0))
                                }
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let action = if is_save { "保存" } else { "读取" };
                        let action_button = ui.add_enabled(
                            save_data.is_some() || is_save,
                            egui::Button::new(action).fill(accent),
                        );
                        if action_button.clicked() {
                            if is_save {
                                let mut data = app.create_save_data();
                                data.note = note.clone();
                                match SaveData::save_to_slot(slot, &data) {
                                    Ok(()) => {
                                        app.save_slots_cache.insert(slot, Some(data));
                                        app.save_thumb_cache.insert(slot, None);
                                        app.save_notice = Some(("存档已保存".into(), 2.0));
                                    }
                                    Err(err) => {
                                        app.save_notice = Some((format!("保存失败：{err}"), 4.0))
                                    }
                                }
                            } else {
                                match SaveData::load_from_slot(slot) {
                                    Some(data) => {
                                        app.load_save_data(data, ctx);
                                        app.screen = Screen::Game;
                                        app.last_screen = Screen::Game;
                                    }
                                    None => {
                                        app.save_notice = Some(("存档不存在或已损坏".into(), 4.0));
                                        app.saveload_cache_dirty = true;
                                    }
                                }
                            }
                        }
                        if save_data.is_some() && ui.button("删除").clicked() {
                            set_delete_confirmation(ctx, slot);
                        }
                    });
                    if confirm_slot_delete(ctx, slot) {
                        match SaveData::delete_slot(slot) {
                            Ok(()) => {
                                app.save_slots_cache.insert(slot, None);
                                app.save_thumb_cache.insert(slot, None);
                                app.save_notice = Some(("存档已删除".into(), 2.0));
                            }
                            Err(err) => app.save_notice = Some((format!("删除失败：{err}"), 4.0)),
                        }
                    }
                });
            });
        });
}

fn set_delete_confirmation(ctx: &egui::Context, slot: usize) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new(("delete_save", slot)), true));
}

fn confirm_slot_delete(ctx: &egui::Context, slot: usize) -> bool {
    let id = egui::Id::new(("delete_save", slot));
    if !ctx.data(|data| data.get_temp::<bool>(id)).unwrap_or(false) {
        return false;
    }
    let mut confirmed = false;
    egui::Modal::new(id.with("modal")).show(ctx, |ui| {
        ui.heading("删除存档？");
        ui.label("此操作无法撤销。");
        ui.horizontal(|ui| {
            if ui.button("取消").clicked() {
                ctx.data_mut(|data| data.insert_temp(id, false));
            }
            if ui.button("删除").clicked() {
                ctx.data_mut(|data| data.insert_temp(id, false));
                confirmed = true;
            }
        });
    });
    confirmed
}
