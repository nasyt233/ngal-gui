use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::fs::File;
use std::io::{BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;

const WIDTH: usize = 1280;
const HEIGHT: usize = 720;
const FRAME_BYTES: usize = WIDTH * HEIGHT * 4;

/// 定位 ffmpeg 可执行文件：优先程序目录与 assets 目录下的 ffmpeg，
/// 便携版 Windows 发行包可以把 ffmpeg.exe 放在程序旁边。
fn ffmpeg_binary() -> String {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("ffmpeg"));
        }
    }
    candidates.push(std::path::Path::new("ffmpeg").to_path_buf());

    for candidate in &candidates {
        let direct = candidate.exists();
        if direct {
            return candidate.to_string_lossy().into_owned();
        }
        #[cfg(windows)]
        {
            let with_ext = candidate.with_extension("exe");
            if with_ext.exists() {
                return with_ext.to_string_lossy().into_owned();
            }
        }
    }

    "ffmpeg".to_string()
}

#[cfg(windows)]
fn new_ffmpeg_command() -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new(ffmpeg_binary());
    // CREATE_NO_WINDOW：避免 Windows 弹出控制台窗口
    command.creation_flags(0x08000000);
    command
}

#[cfg(not(windows))]
fn new_ffmpeg_command() -> Command {
    Command::new(ffmpeg_binary())
}

pub struct VideoPlayer {
    receiver: Receiver<Option<Vec<u8>>>,
    cancel: Arc<AtomicBool>,
    pub texture: Option<TextureHandle>,
    pub finished: bool,
    child: Child,
    _stream: Option<OutputStream>,
    audio: Option<Sink>,
    audio_path: Option<std::path::PathBuf>,
    elapsed: f32,
}

impl VideoPlayer {
    pub fn start(path: &str) -> Result<Self, String> {
        if !crate::assets::exists(path) {
            return Err(format!("找不到视频文件：{path}"));
        }
        let real_path =
            crate::assets::materialize(path).ok_or_else(|| format!("无法读取视频文件：{path}"))?;
        let path = real_path.to_string_lossy().into_owned();
        let path = path.as_str();
        let mut command = new_ffmpeg_command();
        command
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-i",
                path,
                "-map",
                "0:v:0",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-vf",
                "scale=1280:720",
                "-an",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = command
            .spawn()
            .map_err(|err| format!("无法启动 ffmpeg：{err}"))?;
        let mut stdout = child.stdout.take().ok_or("无法读取视频输出")?;
        let (sender, receiver) = mpsc::sync_channel(2);
        let cancel = Arc::new(AtomicBool::new(false));
        let thread_cancel = Arc::clone(&cancel);
        thread::spawn(move || {
            while !thread_cancel.load(Ordering::Relaxed) {
                let mut frame = vec![0; FRAME_BYTES];
                match stdout.read_exact(&mut frame) {
                    Ok(()) if sender.send(Some(frame)).is_ok() => {}
                    _ => {
                        let _ = sender.send(None);
                        break;
                    }
                }
            }
        });

        let mut audio_path = None;
        let (stream, audio) = match OutputStreamBuilder::open_default_stream() {
            Ok(stream) => {
                let temp_audio = std::env::temp_dir().join(format!(
                    "ngal-video-audio-{}-{}.wav",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                ));
                let extract = new_ffmpeg_command()
                    .args([
                        "-hide_banner",
                        "-loglevel",
                        "error",
                        "-y",
                        "-i",
                        path,
                        "-vn",
                        "-ac",
                        "2",
                        "-ar",
                        "44100",
                    ])
                    .arg(&temp_audio)
                    .output();
                match extract
                    .and_then(|output| {
                        if output.status.success() {
                            Ok(())
                        } else {
                            Err(std::io::Error::other("音轨提取失败"))
                        }
                    })
                    .ok()
                    .and_then(|_| File::open(&temp_audio).ok())
                    .and_then(|file| Decoder::try_from(BufReader::new(file)).ok())
                {
                    Some(source) => {
                        let sink = Sink::connect_new(stream.mixer());
                        sink.set_volume(1.0);
                        sink.append(source);
                        audio_path = Some(temp_audio);
                        (Some(stream), Some(sink))
                    }
                    None => {
                        let _ = std::fs::remove_file(&temp_audio);
                        eprintln!("[视频] 无法解码视频音轨：{path}");
                        (Some(stream), None)
                    }
                }
            }
            Err(err) => {
                eprintln!("[视频] 无法打开默认音频输出：{err}");
                (None, None)
            }
        };
        Ok(Self {
            receiver,
            cancel,
            texture: None,
            finished: false,
            child,
            _stream: stream,
            audio,
            audio_path,
            elapsed: 0.0,
        })
    }

    pub fn update(&mut self, ctx: &Context, dt: f32) {
        self.elapsed += dt;
        if self.elapsed < 1.0 / 30.0 {
            return;
        }
        self.elapsed = 0.0;
        let latest = match self.receiver.try_recv() {
            Ok(Some(frame)) => Some(frame),
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                self.finished = true;
                None
            }
            Err(mpsc::TryRecvError::Empty) => None,
        };
        if let Some(pixels) = latest {
            let image = ColorImage::from_rgba_unmultiplied([WIDTH, HEIGHT], &pixels);
            if let Some(texture) = &mut self.texture {
                texture.set(image, TextureOptions::LINEAR);
            } else {
                self.texture = Some(ctx.load_texture("ngal_video", image, TextureOptions::LINEAR));
            }
        }
    }

    pub fn pause(&self) {
        if let Some(audio) = &self.audio {
            audio.pause();
        }
    }
    pub fn resume(&self) {
        if let Some(audio) = &self.audio {
            audio.play();
        }
    }

    pub fn stop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(audio) = self.audio.take() {
            audio.stop();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(path) = self.audio_path.take() {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}
