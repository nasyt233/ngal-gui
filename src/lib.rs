mod app;
mod assets;
mod audio;
#[cfg(not(target_os = "android"))]
mod cli;
#[cfg(not(target_os = "android"))]
mod commands;
mod config;
mod crypto;
mod defaults;
mod editor;
#[cfg(not(target_os = "android"))]
mod library;
mod fonts;
mod game_logic;
mod ime;
mod package;
mod pack;
mod parser;
mod save;
mod texture;
mod typewriter;
mod ui;
mod utils;
#[cfg(not(target_os = "android"))]
mod video;
#[cfg(target_os = "android")]
mod video {
    pub struct VideoPlayer {
        pub texture: Option<egui::TextureHandle>,
        pub finished: bool,
    }

    impl VideoPlayer {
        pub fn start(_: &str) -> Result<Self, String> {
            Err("Android 版暂未支持视频播放".into())
        }
        pub fn update(&mut self, _: &egui::Context, _: f32) {}
        pub fn pause(&self) {}
        pub fn resume(&self) {}
    }
}

mod screens {
    pub mod game;
    pub mod menu;
    pub mod saveload;
    pub mod settings;
    pub mod splash;
}

use app::NgalApp;
#[cfg(not(target_os = "android"))]
use cli::{Args, Command};
use config::{Config, GameConfig, GAME_CONFIG_PATH};
use eframe::NativeOptions;
#[cfg(target_os = "android")]
use sha2::Digest;
#[cfg(target_os = "android")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(target_os = "android")]
use std::sync::OnceLock;

#[cfg(not(target_os = "android"))]
pub fn desktop_main() -> Result<(), eframe::Error> {
    let args = Args::parse();

    match args.command {
        Command::Help => {
            Args::print_help();
            return Ok(());
        }
        Command::Version => {
            Args::print_version();
            return Ok(());
        }
        Command::New { dir } => {
            commands::new_project(dir);
            return Ok(());
        }
        Command::Status { dir, json } => {
            commands::show_status(dir, json);
            return Ok(());
        }
        Command::Build { dir, output, plain } => {
            commands::build_project(dir, output, plain);
            return Ok(());
        }
        Command::Info { file } => {
            commands::show_info(file);
            return Ok(());
        }
        Command::Edit { dir } => {
            hide_console_in_gui_mode();
            return run_editor(dir);
        }
        Command::Run { target, debug } => {
            if target.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("ngal") || ext.eq_ignore_ascii_case("zip")
            }) {
                commands::prepare_packed(&target, debug);
            } else if target.join(GAME_CONFIG_PATH).is_file() {
                commands::prepare_project(&target);
            } else if target == std::path::Path::new(".") {
                // 当前目录没有游戏：打开游戏管理器，而不是凭空创建一个空项目。
                hide_console_in_gui_mode();
                return library::run(std::env::current_dir().unwrap_or_default());
            } else {
                commands::prepare_project(&target);
            }
        }
    }

    hide_console_in_gui_mode();

    run_gui(NativeOptions::default())
}

#[cfg(not(target_os = "android"))]
fn run_gui(options: NativeOptions) -> Result<(), eframe::Error> {
    run_gui_inner(options, None)
}

#[cfg(not(target_os = "android"))]
fn run_editor(root: std::path::PathBuf) -> Result<(), eframe::Error> {
    let mut options = NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ngal-gui 编辑器")
            .with_inner_size([1180.0, 780.0]),
        ..Default::default()
    };
    options.viewport = options.viewport.with_min_inner_size([720.0, 520.0]);
    eframe::run_native(
        "ngal-gui 编辑器",
        options,
        Box::new(move |cc| {
            Ok(Box::new(editor::EditorApp::new(root.clone(), &cc.egui_ctx)))
        }),
    )
}

#[cfg(target_os = "android")]
fn run_gui_android(options: NativeOptions) -> Result<(), eframe::Error> {
    let in_game = ANDROID_IN_GAME
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone();
    let back_state = ANDROID_BACK
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone();
    let exit_state = ANDROID_EXIT
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone();
    run_gui_inner(
        options,
        Some((
            back_state,
            exit_state,
            in_game,
            ANDROID_IME_REQUEST.get_or_init(Default::default).clone(),
        )),
    )
}

#[cfg(target_os = "android")]
type BackHook = (
    Arc<AtomicBool>,
    Arc<AtomicBool>,
    Arc<AtomicBool>,
    Arc<AtomicBool>,
);
#[cfg(not(target_os = "android"))]
type BackHook = ();

fn run_gui_inner(mut options: NativeOptions, back: Option<BackHook>) -> Result<(), eframe::Error> {
    let game_config = GameConfig::load_or_default(GAME_CONFIG_PATH);
    let icon = load_icon(&game_config.get_logo_path());

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(&game_config.title)
        .with_inner_size([1280.0, 720.0]);

    if let Some(icon_data) = icon {
        viewport = viewport.with_icon(Arc::new(icon_data));
    }

    options.viewport = viewport;

    let config_path = config::config_path().to_string();
    let config = Config::load_or_default(&config_path);

    let result = eframe::run_native(
        &game_config.title,
        options,
        Box::new(move |cc| {
            let app = NgalApp::new(cc, config, config_path);
            #[cfg(target_os = "android")]
            let app = {
                let mut app = app;
                if let Some((back, exit, in_game, ime_request)) = back {
                    app.set_android_back_flags(back, exit, in_game, ime_request);
                }
                app
            };
            #[cfg(not(target_os = "android"))]
            let _ = back;
            Ok(Box::new(app))
        }),
    );

    #[cfg(not(target_os = "android"))]
    assets::cleanup_cache();
    result
}

/// GUI 模式不需要控制台窗口；CLI 子命令则保留控制台以输出信息。
#[cfg(windows)]
fn hide_console_in_gui_mode() {
    #[link(name = "kernel32")]
    extern "system" {
        fn FreeConsole() -> i32;
    }
    // SAFETY: FreeConsole 仅解除控制台关联，无参数、无内存风险。
    unsafe {
        let _ = FreeConsole();
    }
}

#[cfg(all(not(windows), not(target_os = "android")))]
fn hide_console_in_gui_mode() {}

fn load_icon(path: &str) -> Option<egui::IconData> {
    let img = assets::read_bytes(path)
        .and_then(|bytes| image::load_from_memory(&bytes).ok())
        .or_else(|| image::load_from_memory(include_bytes!("../assets/icons/ngal-gui.png")).ok())?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

#[cfg(target_os = "android")]
static ANDROID_BACK: OnceLock<Arc<AtomicBool>> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_EXIT: OnceLock<Arc<AtomicBool>> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_IN_GAME: OnceLock<Arc<AtomicBool>> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_EDITOR: OnceLock<Arc<AtomicBool>> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_FILES_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
#[cfg(target_os = "android")]
#[cfg(target_os = "android")]
static ANDROID_IME_REQUEST: OnceLock<Arc<AtomicBool>> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_JAVA_VM: OnceLock<usize> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_ACTIVITY: OnceLock<usize> = OnceLock::new();
#[cfg(target_os = "android")]
static ANDROID_PACKAGE_BYTES: OnceLock<std::sync::Mutex<Option<Vec<u8>>>> = OnceLock::new();

#[cfg(target_os = "android")]
fn android_read_uri(uri: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let (Some(vm), Some(activity)) = (ANDROID_JAVA_VM.get(), ANDROID_ACTIVITY.get()) else {
        return Err("Android Activity 不可用".into());
    };
    let vm = unsafe { jni::JavaVM::from_raw(*vm as *mut jni::sys::JavaVM)? };
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { env.new_local_ref(jni::objects::JObject::from_raw(*activity as _))? };
    let uri = env.new_string(uri)?;
    let bytes = env
        .call_method(
            &activity,
            "readPackageBytes",
            "(Ljava/lang/String;)[B",
            &[(&uri).into()],
        )?
        .l()?;
    if bytes.is_null() {
        let detail: Option<String> = env
            .call_method(&activity, "lastReadError", "()Ljava/lang/String;", &[])
            .ok()
            .and_then(|value| value.l().ok())
            .filter(|value| !value.is_null())
            .and_then(|value| {
                let text = jni::objects::JString::from(value);
                env.get_string(&text).ok().map(Into::into)
            });
        return Err(match detail {
            Some(detail) if !detail.is_empty() => format!(
                "无法读取共享文件：{detail}\n请重新授权 ngal 目录，或改用「所有文件访问」直接运行。"
            )
            .into(),
            _ => "共享包不可读取，请重新授权 ngal 目录".into(),
        });
    }
    Ok(env.convert_byte_array(&jni::objects::JByteArray::from(bytes))?)
}

/// 读取原生输入框的结果：`(请求编号, 文本)`，取消时文本为 `None`。
#[cfg(target_os = "android")]
pub(crate) fn poll_pending_input() -> Option<(i32, Option<String>)> {
    let path = ANDROID_FILES_DIR.get()?.join("pending-input.txt");
    let bytes = std::fs::read(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let marker = *bytes.first()?;
    let rest = &bytes[1..];
    let split = rest.iter().position(|byte| *byte == b'|')?;
    let id = std::str::from_utf8(&rest[..split]).ok()?.parse().ok()?;
    if marker == b'C' {
        Some((
            id,
            Some(String::from_utf8_lossy(&rest[split + 1..]).into_owned()),
        ))
    } else {
        Some((id, None))
    }
}

/// 编辑器里按返回键 / 点「退出」后由原生层置位，编辑器据此关闭窗口并结束进程。
#[cfg(target_os = "android")]
pub(crate) fn android_exit_requested() -> bool {
    ANDROID_EXIT
        .get()
        .is_some_and(|flag| flag.swap(false, Ordering::AcqRel))
}

#[cfg(target_os = "android")]
pub(crate) fn android_request_ime(initial: &str) {
    android_request_ime_id(initial, 0);
}

#[cfg(target_os = "android")]
pub(crate) fn android_request_ime_id(initial: &str, request_id: i32) {
    android_request_ime_full(initial, request_id, "请输入内容", false);
}

/// 带标题和换行开关的系统输入框，编辑器里的所有文本框都走这里。
#[cfg(target_os = "android")]
pub(crate) fn android_request_ime_full(
    initial: &str,
    request_id: i32,
    title: &str,
    multiline: bool,
) {
    let (Some(vm), Some(activity)) = (ANDROID_JAVA_VM.get(), ANDROID_ACTIVITY.get()) else {
        return;
    };
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(*vm as *mut jni::sys::JavaVM) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };
    let Ok(activity) = (unsafe {
        env.new_local_ref(jni::objects::JObject::from_raw(
            *activity as jni::sys::jobject,
        ))
    }) else {
        return;
    };
    let (Ok(text), Ok(title)) = (env.new_string(initial), env.new_string(title)) else {
        return;
    };
    let _ = env.call_method(
        activity,
        "showNativeInput",
        "(Ljava/lang/String;ILjava/lang/String;Z)V",
        &[
            (&text).into(),
            jni::sys::jint::from(request_id).into(),
            (&title).into(),
            jni::sys::jboolean::from(multiline).into(),
        ],
    );
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_top_nasyt_ngal_GameActivity_readPackageUri(
    mut env: jni::JNIEnv<'_>,
    _activity: jni::objects::JObject<'_>,
    uri: jni::objects::JString<'_>,
) -> jni::sys::jboolean {
    let result = (|| -> Result<(), jni::errors::Error> {
        let uri_text: String = env.get_string(&uri)?.into();
        let (Some(vm), Some(activity)) = (ANDROID_JAVA_VM.get(), ANDROID_ACTIVITY.get()) else {
            return Err(jni::errors::Error::NullPtr("Android activity unavailable"));
        };
        let vm = unsafe { jni::JavaVM::from_raw(*vm as *mut jni::sys::JavaVM)? };
        let mut env = vm.attach_current_thread()?;
        let activity =
            unsafe { env.new_local_ref(jni::objects::JObject::from_raw(*activity as _)) }?;
        let uri = env.new_string(uri_text)?;
        let bytes = env
            .call_method(
                activity,
                "readPackageBytes",
                "(Ljava/lang/String;)[B",
                &[(&uri).into()],
            )?
            .l()?;
        if bytes.is_null() {
            return Err(jni::errors::Error::NullPtr("package bytes unavailable"));
        }
        let array = jni::objects::JByteArray::from(bytes);
        let bytes = env.convert_byte_array(&array)?;
        if let Some(slot) = ANDROID_PACKAGE_BYTES.get() {
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(bytes);
                return Ok(());
            }
        }
        Err(jni::errors::Error::NullPtr("package buffer unavailable"))
    })();
    if result.is_ok() {
        jni::sys::JNI_TRUE
    } else {
        jni::sys::JNI_FALSE
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_top_nasyt_ngal_GameActivity_nativeBackPressed(
    _env: *mut jni::sys::JNIEnv,
    _activity: jni::sys::jobject,
) -> jni::sys::jboolean {
    let editor = ANDROID_EDITOR
        .get()
        .is_some_and(|state| state.load(Ordering::Acquire));
    if editor {
        if let Some(exit) = ANDROID_EXIT.get() {
            exit.store(true, Ordering::Release);
        }
        return jni::sys::JNI_TRUE;
    }
    let in_game = ANDROID_IN_GAME
        .get()
        .is_some_and(|state| state.load(Ordering::Acquire));
    if in_game {
        if let Some(back) = ANDROID_BACK.get() {
            back.store(true, Ordering::Release);
        }
        jni::sys::JNI_TRUE
    } else {
        if let Some(exit) = ANDROID_EXIT.get() {
            exit.store(true, Ordering::Release);
        }
        jni::sys::JNI_FALSE
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let options = NativeOptions {
        android_app: Some(app.clone()),
        ..Default::default()
    };
    let vm_ptr = app.vm_as_ptr() as usize;
    let activity_ptr = app.activity_as_ptr() as usize;
    let _ = ANDROID_JAVA_VM.set(vm_ptr);
    let _ = ANDROID_ACTIVITY.set(activity_ptr);
    let root = app.internal_data_path();
    if let Some(root) = &root {
        let _ = ANDROID_FILES_DIR.set(root.clone());
    }
    let log_path = root.as_ref().map(|root| root.join("launch.log"));
    if let Some(path) = &log_path {
        let _ = std::fs::remove_file(path);
    }
    let log = |message: &str| {
        if let Some(path) = &log_path {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(file, "{message}");
            }
        }
    };
    log(&format!("start root={root:?}"));
    // edit-request.txt：第一行是项目目录，第二行可写 settings 直接打开游戏设置。
    let editing = root.as_ref().and_then(|root| {
        let request = root.join("edit-request.txt");
        let text = std::fs::read_to_string(&request).ok()?;
        let _ = std::fs::remove_file(&request);
        let mut lines = text.lines();
        let directory = lines.next()?.trim().to_string();
        let settings = lines.any(|line| line.trim() == "settings");
        Some((std::path::PathBuf::from(directory), settings))
    });
    log(&format!("editing={editing:?}"));
    if let Some((directory, open_settings)) = editing {
        let _ = ANDROID_EDITOR.get_or_init(|| Arc::new(AtomicBool::new(true)));
        let _ = ANDROID_EXIT.get_or_init(|| Arc::new(AtomicBool::new(false)));
        let result = eframe::run_native(
            "ngal-gui 编辑器",
            options,
            Box::new(move |cc| {
                Ok(Box::new(editor::EditorApp::new_with_settings(
                    directory.clone(),
                    &cc.egui_ctx,
                    open_settings,
                )))
            }),
        );
        log(&format!("editor run_native={result:?}"));
        std::process::exit(0);
    }

    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let root = root.clone().ok_or("无法访问应用私有目录")?;
        launch_game(&root)
    })();
    log(&format!("launch_game={:?}", result.as_ref().err().map(|e| e.to_string())));
    if let Err(error) = result {
        let message = format!("无法打开游戏：{error}");
        if let Some(root) = &root {
            let _ = std::fs::write(root.join(STARTUP_ERROR), &message);
        }
        let _ = eframe::run_native(
            "ngal-gui",
            options,
            Box::new(move |cc| {
                crate::fonts::load_fonts(&cc.egui_ctx, "", "");
                crate::fonts::refresh_styles(&cc.egui_ctx);
                Ok(Box::new(LaunchError(message)))
            }),
        );
    } else {
        let _ = run_gui_android(options);
    }
    // The launcher lives in a separate process; winit cannot recreate its event loop here.
    std::process::exit(0);
}

#[cfg(target_os = "android")]
const STARTUP_ERROR: &str = "startup-error.txt";

/// 启动时确定工作目录与资源来源：
/// 1. `selected-directory.txt`：外部真实目录（需要“所有文件访问”权限），
///    直接以该目录为工作目录，资源和存档都在用户自己的目录里；
/// 2. `pending-uri.txt`：系统文件选择器授权的共享文件，内存解密运行，
///    存档写在应用私有目录（SAF 只给了读取权限）；
/// 3. `selected-package.txt`：`.ngal`/`.zip` 的真实路径，存档写在包旁边。
#[cfg(target_os = "android")]
fn launch_game(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let directory_file = root.join("selected-directory.txt");
    if let Ok(text) = std::fs::read_to_string(&directory_file) {
        let _ = std::fs::remove_file(&directory_file);
        let directory = std::path::PathBuf::from(text.trim());
        if !directory.is_dir() {
            return Err(format!(
                "游戏目录不存在或无权访问：{}\n请在游戏库设置里重新授予“所有文件访问”权限。",
                directory.display()
            )
            .into());
        }
        std::env::set_current_dir(&directory)?;
        crate::assets::set_filesystem();
        let config = std::fs::read("assets/game.json").map_err(|error| {
            format!("{} 不是有效的游戏目录：缺少 assets/game.json（{error}）", directory.display())
        })?;
        let config: GameConfig = serde_json::from_slice(&config)?;
        let index = config.get_index_path();
        if !std::path::Path::new(&index).exists() {
            return Err(format!(
                "缺少入口剧情：{}\n（game.json 里的 index 是 {}，已尝试：{}）",
                index,
                config.index,
                config.index_candidates().join("、")
            )
            .into());
        }
        std::fs::create_dir_all("save").map_err(|error| {
            format!("无法在游戏目录写入 save（请确认存储权限）：{error}")
        })?;
        return Ok(());
    }

    let pending = root.join("pending-uri.txt");
    let uri = std::fs::read_to_string(&pending)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let _ = std::fs::remove_file(&pending);
    let files = if let Some(uri) = uri {
        let bytes = android_read_uri(&uri)?;
        let (_, files) = package::try_read_packed_bytes(&bytes)?;
        let hash = format!("{:x}", sha2::Sha256::digest(uri.as_bytes()));
        let directory = root.join("games").join(hash);
        std::fs::create_dir_all(&directory)?;
        std::env::set_current_dir(directory)?;
        files
    } else {
        let selector = root.join("selected-package.txt");
        let text = std::fs::read_to_string(&selector).map_err(|_| {
            "没有找到要打开的游戏。请回到游戏库重新点开一次；如果一直这样，请在设置 → 错误日志查看。"
        })?;
        let file = std::path::PathBuf::from(text.trim());
        let directory = file.parent().ok_or("无效的游戏路径")?;
        let (_, files) = package::try_read_packed(&file)?;
        std::fs::create_dir_all(directory.join("save"))?;
        std::env::set_current_dir(directory)?;
        files
    };
    let config: GameConfig = serde_json::from_slice(
        files
            .get(GAME_CONFIG_PATH)
            .ok_or("包内缺少 assets/game.json")?,
    )?;
    crate::assets::set_memory(files);
    let index = config.get_index_path();
    if !crate::assets::exists(&index) {
        return Err(format!("包内缺少入口剧情：{index}").into());
    }
    std::fs::create_dir_all("save")?;
    Ok(())
}

#[cfg(target_os = "android")]
struct LaunchError(String);

#[cfg(target_os = "android")]
impl eframe::App for LaunchError {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("ngal-gui");
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(ui.available_height() - 96.0)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(&self.0).size(16.0));
                });
            ui.add_space(8.0);
            ui.label(
                "完整信息已写入应用私有目录的 startup-error.txt，可在「游戏库 → 设置 → 错误日志」查看。",
            );
            ui.horizontal(|ui| {
                if ui.button("复制错误信息").clicked() {
                    ctx.copy_text(self.0.clone());
                }
                if ui.button("返回游戏库").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}
