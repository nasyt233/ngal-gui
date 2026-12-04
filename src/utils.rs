use crate::app::NgalApp;
use crate::texture::load_texture;
use eframe::egui::{self, Color32, Pos2, RichText, Stroke};
use std::path::Path;

impl NgalApp {
    /// 向后预加载未来剧情将要出现的最多 3 张图片
    pub fn preload_upcoming_images(&mut self, ctx: &egui::Context) {
        let start = self.line_index.saturating_add(1);
        let end = (start + 40).min(self.parser.nodes.len());
        let mut preloaded_count = 0;
        let max_preload = 3;

        for i in start..end {
            if preloaded_count >= max_preload {
                break;
            }
            let node = &self.parser.nodes[i];
            let mut paths_to_check = Vec::new();

            if let Some(crate::parser::CommandAction::Portrait { image, .. }) =
                node.command_action.as_ref()
            {
                if let Some(image) = image {
                    paths_to_check.push(image.path.clone());
                }
            }
            if let Some(crate::parser::CommandAction::Head(Some(image))) =
                node.command_action.as_ref()
            {
                paths_to_check.push(image.path.clone());
            }

            for path in paths_to_check {
                if !self.texture_cache.contains_key(&path) && crate::assets::exists(&path) {
                    if let Some(tex) = load_texture(ctx, &path) {
                        self.texture_cache.insert(path, tex);
                        preloaded_count += 1;
                        if preloaded_count >= max_preload {
                            break;
                        }
                    }
                }
            }
        }
    }

    pub fn get_memory_usage_mb() -> f32 {
        #[cfg(target_os = "linux")]
        {
            if let Ok(content) = std::fs::read_to_string("/proc/self/statm") {
                let parts: Vec<&str> = content.split_whitespace().collect();
                if parts.len() >= 2 {
                    if let Ok(pages) = parts[1].parse::<u64>() {
                        return (pages * 4096) as f32 / (1024.0 * 1024.0);
                    }
                }
            }
        }

        #[cfg(windows)]
        {
            return windows_memory_usage_mb().unwrap_or(0.0);
        }

        #[allow(unreachable_code)]
        0.0
    }

    pub fn draw_performance_overlay(&self, ctx: &egui::Context) {
        let dt = ctx.input(|i| i.unstable_dt);
        let fps = if dt > 0.0 { 1.0 / dt } else { 0.0 };
        let frame_time = dt * 1000.0;
        let mem_mb = Self::get_memory_usage_mb();

        egui::Area::new(egui::Id::new("perf_overlay"))
            .fixed_pos(Pos2::new(12.0, 12.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_premultiplied(15, 18, 28, 210))
                    .corner_radius(6.0)
                    .inner_margin(10.0)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(70, 130, 180)))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            let fps_color = if fps >= 55.0 {
                                Color32::from_rgb(100, 255, 100)
                            } else if fps >= 30.0 {
                                Color32::from_rgb(255, 255, 100)
                            } else {
                                Color32::from_rgb(255, 100, 100)
                            };

                            ui.label(
                                RichText::new(format!("FPS: {:.1} ({:.1} ms)", fps, frame_time))
                                    .size(13.0)
                                    .strong()
                                    .color(fps_color),
                            );

                            if mem_mb > 0.0 {
                                ui.label(
                                    RichText::new(format!("内存 (RAM): {:.1} MB", mem_mb))
                                        .size(12.0)
                                        .color(Color32::from_rgb(200, 220, 250)),
                                );
                            }

                            ui.label(
                                RichText::new(format!(
                                    "显存纹理缓存: {} 项",
                                    self.texture_cache.len()
                                ))
                                .size(12.0)
                                .color(Color32::from_rgb(200, 220, 250)),
                            );
                        });
                    });
            });
    }
}

pub fn ensure_asset_structure(game_config_path: &str) {
    if crate::assets::is_memory() {
        let _ = std::fs::create_dir_all("save");
        return;
    }
    for d in [
        "assets/dialog",
        "assets/music",
        "assets/videos",
        "assets/portraits",
        "assets/voices",
        "assets/font",
        "save",
    ] {
        let _ = std::fs::create_dir_all(d);
    }

    if !Path::new(game_config_path).exists() {
        let _ = std::fs::write(
            game_config_path,
            crate::defaults::default_game_json(crate::defaults::DEFAULT_TITLE),
        );
    }

    let dialogue_ng_path = "assets/dialog/dialogue.ng";
    if !Path::new(dialogue_ng_path).exists()
        || std::fs::metadata(dialogue_ng_path)
            .map(|m| m.len() == 0)
            .unwrap_or(true)
    {
        let _ = std::fs::write(
            dialogue_ng_path,
            crate::defaults::default_story(crate::defaults::DEFAULT_TITLE),
        );
    }
}

#[cfg(windows)]
fn windows_memory_usage_mb() -> Option<f32> {
    use std::ffi::c_void;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut counters = ProcessMemoryCounters {
        cb: 0,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };
    counters.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;

    // SAFETY: 传入的进程句柄与结构体均为本函数内的有效指针。
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) };
    if ok != 0 {
        Some(counters.WorkingSetSize as f32 / (1024.0 * 1024.0))
    } else {
        None
    }
}
