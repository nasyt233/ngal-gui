//! 统一的文字输入。
//!
//! 桌面端直接用 egui 输入框；Android 上 egui/winit 收不到输入法的中文组合事件，
//! 所以所有输入框都走同一个原生对话框（系统输入法），确认后把整段文字回填。
//!
//! 编辑器、游戏里的 input: 输入、设置页都调用这里，避免每个输入框各写一套。

use eframe::egui::{self, Color32, Id, Response, RichText, Vec2};

pub const NATIVE: bool = cfg!(target_os = "android");

const INK: Color32 = Color32::from_rgb(232, 238, 243);
const MUTED: Color32 = Color32::from_rgb(138, 154, 168);

fn next_request() -> i32 {
    use std::sync::atomic::{AtomicI32, Ordering};
    static NEXT: AtomicI32 = AtomicI32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn pending_key(widget: Id) -> Id {
    Id::new(("ime_pending", widget))
}

fn result_key(request: i32) -> Id {
    Id::new(("ime_result", request))
}

/// 每帧调用一次：把原生输入框的结果挂到对应请求编号上。
pub fn poll(ctx: &egui::Context) {
    #[cfg(target_os = "android")]
    {
        // 输入框在系统对话框里打开时窗口会失去焦点，持续请求重绘才能及时收结果。
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
        if let Some((request, text)) = crate::poll_pending_input() {
            ctx.data_mut(|data| data.insert_temp(result_key(request), text));
            ctx.request_repaint();
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = ctx;
}

/// 打开系统输入法。`multiline=true` 时是换行文本框。
pub fn begin(ui: &egui::Ui, widget: Id, text: &str, title: &str, multiline: bool) {
    let request = next_request();
    ui.ctx()
        .data_mut(|data| data.insert_temp(pending_key(widget), request));
    #[cfg(target_os = "android")]
    crate::android_request_ime_full(text, request, title, multiline);
    #[cfg(not(target_os = "android"))]
    let _ = (text, title, multiline);
}

/// 取走输入框结果。`Some(None)` 表示用户取消。
pub fn take(ui: &egui::Ui, widget: Id) -> Option<Option<String>> {
    let ctx = ui.ctx();
    let request: Option<i32> = ctx.data(|data| data.get_temp(pending_key(widget)));
    let request = request?;
    let result: Option<Option<String>> = ctx.data(|data| data.get_temp(result_key(request)));
    let result = result?;
    ctx.data_mut(|data| {
        data.remove::<i32>(pending_key(widget));
        data.remove::<Option<String>>(result_key(request));
    });
    Some(result)
}

/// 单行输入框（宽度占满可用空间）。
pub fn line(ui: &mut egui::Ui, id_salt: impl std::hash::Hash, value: &mut String, hint: &str) -> Response {
    line_sized(ui, id_salt, value, hint, ui.available_width())
}

/// 单行输入框，指定宽度。
pub fn line_sized(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    value: &mut String,
    hint: &str,
    width: f32,
) -> Response {
    if !NATIVE {
        return ui.add(
            egui::TextEdit::singleline(value)
                .id_salt(id_salt)
                .hint_text(hint)
                .desired_width(width),
        );
    }
    let widget = ui.make_persistent_id(id_salt);
    let mut changed = false;
    if let Some(result) = take(ui, widget) {
        if let Some(text) = result {
            if &text != value {
                *value = text;
                changed = true;
            }
        }
    }
    let label = if value.trim().is_empty() {
        RichText::new(hint).color(MUTED)
    } else {
        RichText::new(value.as_str()).color(INK)
    };
    let mut response = ui.add(
        egui::Button::new(label)
            .wrap()
            .min_size(Vec2::new(width, 30.0)),
    );
    response = response.on_hover_text("点按用系统输入法编辑");
    if response.clicked() {
        begin(ui, widget, value, hint, false);
    }
    if changed {
        response.mark_changed();
    }
    response
}

/// 多行输入框。
pub fn multiline(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash,
    value: &mut String,
    rows: usize,
    hint: &str,
    title: &str,
) -> Response {
    let width = ui.available_width();
    if !NATIVE {
        return ui.add(
            egui::TextEdit::multiline(value)
                .id_salt(id_salt)
                .hint_text(hint)
                .desired_rows(rows)
                .desired_width(width),
        );
    }
    let widget = ui.make_persistent_id(id_salt);
    let mut changed = false;
    if let Some(result) = take(ui, widget) {
        if let Some(text) = result {
            if &text != value {
                *value = text;
                changed = true;
            }
        }
    }
    let label = if value.trim().is_empty() {
        RichText::new(hint).color(MUTED)
    } else {
        RichText::new(value.as_str()).color(INK)
    };
    let height = rows as f32 * 19.0 + 14.0;
    let mut response = ui.add(
        egui::Button::new(label)
            .wrap()
            .min_size(Vec2::new(width, height)),
    );
    response = response.on_hover_text("点按用系统输入法编辑");
    if response.clicked() {
        begin(ui, widget, value, title, true);
    }
    if changed {
        response.mark_changed();
    }
    response
}
