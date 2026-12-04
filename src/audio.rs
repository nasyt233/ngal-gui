use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink};
use std::io::Cursor;

#[derive(Default)]
pub struct AudioManager {
    bgm: Option<Sink>,
    voice: Option<Sink>,
    stream: Option<OutputStream>,
    tried_device: bool,
    bgm_path: Option<String>,
}

impl AudioManager {
    fn output(&mut self) -> Option<&OutputStream> {
        if !self.tried_device {
            self.tried_device = true;
            match OutputStreamBuilder::open_default_stream() {
                Ok(stream) => self.stream = Some(stream),
                Err(err) => eprintln!("[音频] 无法打开默认输出设备：{err}"),
            }
        }
        self.stream.as_ref()
    }

    pub fn play_bgm(&mut self, path: Option<&str>, volume: f32) {
        let path = path.filter(|path| !path.is_empty());
        if self.bgm_path.as_deref() == path {
            if let Some(sink) = &self.bgm {
                sink.set_volume(volume.clamp(0.0, 1.0));
            }
            return;
        }
        self.bgm = None;
        self.bgm_path = path.map(str::to_owned);
        let Some(path) = path else { return };
        let Some(stream) = self.output() else { return };
        let source = crate::assets::read_bytes(path)
            .ok_or_else(|| format!("无法读取 {path}"))
            .and_then(|bytes| {
                Decoder::new_looped(Cursor::new(bytes)).map_err(|err| err.to_string())
            });
        match source {
            Ok(source) => {
                let sink = Sink::connect_new(stream.mixer());
                sink.set_volume(volume.clamp(0.0, 1.0));
                sink.append(source);
                self.bgm = Some(sink);
            }
            Err(err) => eprintln!("[音频] 无法播放 BGM {path}：{err}"),
        }
    }

    pub fn play_voice(&mut self, path: &str, volume: f32) {
        self.stop_voice();
        let Some(stream) = self.output() else { return };
        let source = crate::assets::read_bytes(path)
            .ok_or_else(|| format!("无法读取 {path}"))
            .and_then(|bytes| Decoder::try_from(Cursor::new(bytes)).map_err(|err| err.to_string()));
        match source {
            Ok(source) => {
                let sink = Sink::connect_new(stream.mixer());
                sink.set_volume(volume.clamp(0.0, 1.0));
                sink.append(source);
                self.voice = Some(sink);
            }
            Err(err) => eprintln!("[音频] 无法播放语音 {path}：{err}"),
        }
    }

    pub fn stop_voice(&mut self) {
        self.voice = None;
    }

    pub fn set_voice_volume(&self, volume: f32) {
        if let Some(sink) = &self.voice {
            sink.set_volume(volume.clamp(0.0, 1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_music_and_voice_decode_without_an_output_device() {
        use std::io::Cursor;
        let music = include_bytes!("../assets/music/bg.mp3");
        let voice = include_bytes!("../assets/voices/hello.mp3");
        assert!(Decoder::new_looped(Cursor::new(music.as_slice()))
            .unwrap()
            .next()
            .is_some());
        assert!(Decoder::new(Cursor::new(voice.as_slice()))
            .unwrap()
            .next()
            .is_some());
    }
}
