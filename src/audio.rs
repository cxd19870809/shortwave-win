//! Streaming audio engine.
//!
//! `Engine` is a small, thread-safe façade over one dedicated audio worker.
//! The worker owns the output device and sink (rodio types are not `Sync`),
//! while HTTP loading and decoding happen on a separate short-lived loader
//! thread so that stop / volume / pause stay responsive while a slow radio
//! server is connecting.

use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::process::{Child, Command as ProcessCommand, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Keep a small sliding window of the stream in memory. Decoders may seek
/// back to the beginning while probing a format, so the first few megabytes
/// remain addressable; after that only a short tail is retained.
const MAX_BUFFER_BYTES: usize = 4 * 1024 * 1024;
const RETAIN_BYTES: usize = 256 * 1024;
const FFMPEG_VERSION_PREFIX: &str = "ffmpeg version 9.1";
const FFMPEG_SHA256: &str = "ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07";
const FFMPEG_PCM_BUFFER_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaybackState {
    Stopped,
    Loading,
    Playing,
    Paused,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordingMode {
    Stream,
    Track,
}

impl Default for RecordingMode {
    fn default() -> Self {
        RecordingMode::Track
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
}

enum Command {
    Play { generation: u64, url: String },
    Pause,
    Resume,
    Stop { generation: u64 },
    SetVolume(f32),
    StartRecording {
        path: String,
        reply: mpsc::SyncSender<Result<(), String>>,
    },
    StopRecording {
        reply: mpsc::SyncSender<Option<String>>,
    },
    Shutdown,
}

struct LoadResult {
    generation: u64,
    result: Result<AudioSource, String>,
}

type AudioSource = Box<dyn Source<Item = i16> + Send>;

struct Shared {
    state: AtomicU32,
    error: Mutex<Option<String>>,
    recording_path: Mutex<Option<String>>,
    track: Mutex<(u64, Option<String>)>,
}

/// Thread-safe handle to the audio worker.
pub struct Engine {
    tx: mpsc::Sender<Command>,
    shared: Arc<Shared>,
    volume_bits: AtomicU32,
    muted: AtomicBool,
    generation: AtomicU64,
}

impl Engine {
    pub fn new(initial_volume: f32) -> Self {
        let (tx, rx) = mpsc::channel::<Command>();
        let (load_tx, load_rx) = mpsc::channel::<LoadResult>();
        let shared = Arc::new(Shared {
            state: AtomicU32::new(PlaybackState::Stopped as u32),
            error: Mutex::new(None),
            recording_path: Mutex::new(None),
            track: Mutex::new((0, None)),
        });
        let volume = initial_volume.clamp(0.0, 1.0);
        let worker_shared = Arc::clone(&shared);
        let spawned = thread::Builder::new()
            .name("shortwave-audio".into())
            .spawn(move || {
                let mut worker = Worker::new(worker_shared, volume);
                worker.run(rx, load_rx, load_tx);
            });
        if let Err(error) = spawned {
            tracing::error!("Unable to start the audio worker: {error}");
            shared
                .error
                .lock()
                .unwrap()
                .replace(format!("无法启动音频线程：{error}"));
        }

        Self {
            tx,
            shared,
            volume_bits: AtomicU32::new(volume.to_bits()),
            muted: AtomicBool::new(false),
            generation: AtomicU64::new(0),
        }
    }

    pub fn play(&self, url: &str) -> Result<(), String> {
        let parsed = url::Url::parse(url).map_err(|_| "电台的流媒体地址无效".to_string())?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err("仅支持 HTTP 或 HTTPS 音频流".to_string());
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *self.shared.track.lock().unwrap() = (generation, None);
        *self.shared.error.lock().unwrap() = None;
        self.set_state(PlaybackState::Loading);
        self.tx
            .send(Command::Play {
                generation,
                url: url.to_string(),
            })
            .map_err(|_| "音频引擎已停止".to_string())
    }

    pub fn pause(&self) {
        if self.state() == PlaybackState::Playing {
            let _ = self.tx.send(Command::Pause);
        }
    }

    pub fn resume(&self) {
        if self.state() == PlaybackState::Paused {
            let _ = self.tx.send(Command::Resume);
        }
    }

    pub fn stop(&self) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        *self.shared.track.lock().unwrap() = (generation, None);
        self.set_state(PlaybackState::Stopped);
        *self.shared.error.lock().unwrap() = None;
        let _ = self.tx.send(Command::Stop { generation });
    }

    pub fn state(&self) -> PlaybackState {
        state_from_u32(self.shared.state.load(Ordering::SeqCst))
    }

    fn set_state(&self, state: PlaybackState) {
        self.shared.state.store(state as u32, Ordering::SeqCst);
    }

    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().unwrap().clone()
    }

    pub fn track_title(&self) -> Option<String> {
        if !matches!(self.state(), PlaybackState::Playing | PlaybackState::Paused) { return None; }
        self.shared.track.lock().unwrap().1.clone()
    }

    pub fn set_volume(&self, volume: f64) {
        let volume = volume.clamp(0.0, 1.0);
        self.volume_bits.store((volume as f32).to_bits(), Ordering::SeqCst);
        self.apply_volume();
    }

    pub fn get_volume(&self) -> f64 {
        f32::from_bits(self.volume_bits.load(Ordering::SeqCst)) as f64
    }

    pub fn is_muted(&self) -> bool {
        self.muted.load(Ordering::SeqCst)
    }

    /// Toggle mute and return the new muted state.
    pub fn toggle_mute(&self) -> bool {
        let muted = !self.muted.fetch_xor(true, Ordering::SeqCst);
        self.apply_volume();
        muted
    }

    fn apply_volume(&self) {
        let effective = if self.is_muted() {
            0.0
        } else {
            self.get_volume() as f32
        };
        let _ = self.tx.send(Command::SetVolume(effective));
    }

    pub fn start_recording(&self, path: &str) -> Result<(), String> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(Command::StartRecording {
                path: path.to_string(),
                reply: reply_tx,
            })
            .map_err(|_| "音频引擎已停止".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| "录制请求超时".to_string())?
    }

    pub fn stop_recording(&self) -> Result<Option<String>, String> {
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        self.tx
            .send(Command::StopRecording { reply: reply_tx })
            .map_err(|_| "音频引擎已停止".to_string())?;
        reply_rx
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| "停止录制请求超时".to_string())
    }

    pub fn recording_path(&self) -> Option<String> {
        self.shared.recording_path.lock().unwrap().clone()
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
    }
}

pub fn state_to_u32(state: PlaybackState) -> u32 {
    state as u32
}

pub fn state_from_u32(n: u32) -> PlaybackState {
    match n {
        1 => PlaybackState::Loading,
        2 => PlaybackState::Playing,
        3 => PlaybackState::Paused,
        4 => PlaybackState::Error,
        _ => PlaybackState::Stopped,
    }
}

/// State owned exclusively by the audio worker thread.
struct Worker {
    stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    sink: Option<Sink>,
    generation: u64,
    volume: f32,
    shared: Arc<Shared>,
    recorder: Arc<RecorderControl>,
}

impl Worker {
    fn new(shared: Arc<Shared>, volume: f32) -> Self {
        Self {
            stream: None,
            handle: None,
            sink: None,
            generation: 0,
            volume,
            shared,
            recorder: Arc::new(RecorderControl::new()),
        }
    }

    fn run(
        &mut self,
        commands: mpsc::Receiver<Command>,
        loads: mpsc::Receiver<LoadResult>,
        load_tx: mpsc::Sender<LoadResult>,
    ) {
        loop {
            while let Ok(result) = loads.try_recv() {
                self.handle_load(result);
            }
            match commands.recv_timeout(Duration::from_millis(50)) {
                Ok(Command::Play { generation, url }) => {
                    self.generation = generation;
                    self.stop_sink();
                    *self.shared.error.lock().unwrap() = None;
                    self.set_state(PlaybackState::Loading);
                    let tx = load_tx.clone();
                    let shared = Arc::clone(&self.shared);
                    let spawned = thread::Builder::new()
                        .name("shortwave-loader".into())
                        .spawn(move || {
                            let on_track: crate::icy::TrackCallback = Arc::new(move |title| {
                                let mut track = shared.track.lock().unwrap();
                                if track.0 == generation { track.1 = title; }
                            });
                            let result = open_stream(&url, on_track);
                            let _ = tx.send(LoadResult { generation, result });
                        });
                    if let Err(error) = spawned {
                        self.fail(format!("无法启动流加载线程：{error}"));
                    }
                }
                Ok(Command::Pause) => {
                    if self.state() == PlaybackState::Playing {
                        if let Some(sink) = &self.sink {
                            sink.pause();
                            self.set_state(PlaybackState::Paused);
                        }
                    }
                }
                Ok(Command::Resume) => {
                    if self.state() == PlaybackState::Paused {
                        if let Some(sink) = &self.sink {
                            sink.play();
                            self.set_state(PlaybackState::Playing);
                        }
                    }
                }
                Ok(Command::Stop { generation }) => {
                    self.generation = generation;
                    self.stop_sink();
                    *self.shared.error.lock().unwrap() = None;
                    self.set_state(PlaybackState::Stopped);
                }
                Ok(Command::SetVolume(volume)) => {
                    self.volume = volume;
                    if let Some(sink) = &self.sink {
                        sink.set_volume(volume);
                    }
                }
                Ok(Command::StartRecording { path, reply }) => {
                    let result = if self.sink.is_none()
                        || !matches!(
                            self.state(),
                            PlaybackState::Playing | PlaybackState::Paused
                        ) {
                        Err("请先播放一个电台，再开始录制".to_string())
                    } else {
                        self.recorder.start(&path)
                    };
                    if result.is_ok() {
                        *self.shared.recording_path.lock().unwrap() = Some(path);
                    }
                    let _ = reply.send(result);
                }
                Ok(Command::StopRecording { reply }) => {
                    self.recorder.stop();
                    let path = self.shared.recording_path.lock().unwrap().take();
                    let _ = reply.send(path);
                }
                Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.stop_sink();
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }

            if self.state() == PlaybackState::Playing
                && self.sink.as_ref().is_some_and(Sink::empty)
            {
                // A live stream normally never ends; when it does, return to
                // an idle state instead of leaving a spinner running forever.
                self.stop_sink();
                self.set_state(PlaybackState::Stopped);
            }
        }
    }

    fn state(&self) -> PlaybackState {
        state_from_u32(self.shared.state.load(Ordering::SeqCst))
    }

    fn set_state(&self, state: PlaybackState) {
        self.shared.state.store(state as u32, Ordering::SeqCst);
    }

    fn stop_sink(&mut self) {
        self.recorder.stop();
        self.shared.recording_path.lock().unwrap().take();
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
    }

    fn fail(&mut self, message: String) {
        self.stop_sink();
        tracing::warn!("Playback failed: {message}");
        *self.shared.error.lock().unwrap() = Some(message);
        self.set_state(PlaybackState::Error);
    }

    fn ensure_handle(&mut self) -> Result<OutputStreamHandle, String> {
        if let Some(handle) = &self.handle {
            return Ok(handle.clone());
        }
        let (stream, handle) = OutputStream::try_default()
            .map_err(|error| format!("无法打开音频输出设备：{error}"))?;
        self.stream = Some(stream);
        self.handle = Some(handle.clone());
        Ok(handle)
    }

    fn handle_load(&mut self, loaded: LoadResult) {
        if loaded.generation != self.generation || loaded.generation != self.shared.track.lock().unwrap().0 {
            return; // A newer play/stop request superseded this load.
        }
        match loaded.result {
            Err(error) => self.fail(error),
            Ok(decoder) => match self.ensure_handle() {
                Err(error) => self.fail(error),
                Ok(handle) => match Sink::try_new(&handle) {
                    Err(error) => self.fail(format!("无法初始化音频输出：{error}")),
                    Ok(sink) => {
                        sink.set_volume(self.volume);
                        self.recorder.set_format(decoder.sample_rate(), decoder.channels());
                        sink.append(RecordingSource::new(decoder, Arc::clone(&self.recorder)));
                        sink.play();
                        self.sink = Some(sink);
                        *self.shared.error.lock().unwrap() = None;
                        self.set_state(PlaybackState::Playing);
                    }
                },
            },
        }
    }
}

/// Blocking HTTP open + decoder probe. Runs on a loader thread only.
fn open_stream(url: &str, on_track: crate::icy::TrackCallback) -> Result<AudioSource, String> {
    if url.to_ascii_lowercase().contains(".m3u8") { return open_ffmpeg_stream(url, on_track); }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(8))
        .user_agent("Shortwave/0.1 (Windows)")
        .build()
        .map_err(|error| format!("无法创建网络客户端：{error}"))?;

    let response = client
        .get(url)
        .header("Accept", "audio/mpeg, audio/aac, audio/ogg, audio/flac, audio/wav, */*")
        .header("Icy-MetaData", "1")
        .send()
        .map_err(|error| {
            if error.is_timeout() {
                "连接电台超时，请检查网络或换一个电台".to_string()
            } else {
                format!("无法连接电台：{error}")
            }
        })?;

    if !response.status().is_success() {
        return Err(format!("电台服务器返回 HTTP {}", response.status().as_u16()));
    }

    let interval = response.headers().get("icy-metaint")
        .and_then(|value| value.to_str().ok()).and_then(|value| value.parse::<usize>().ok()).unwrap_or(0);
    let reader = crate::icy::IcyReader::new(std::io::BufReader::with_capacity(32 * 1024, response), interval, on_track.clone());
    let stream = RadioStream::new(Box::new(reader));
    match Decoder::new(stream) {
        Ok(decoder) => Ok(Box::new(decoder)),
        Err(error) => open_ffmpeg_stream_with_context(url, error.to_string(), on_track),
    }
}

fn ffmpeg_path() -> Result<std::path::PathBuf, String> {
    static PATH: OnceLock<Result<std::path::PathBuf, String>> = OnceLock::new();
    PATH.get_or_init(resolve_ffmpeg_path).clone()
}

fn resolve_ffmpeg_path() -> Result<std::path::PathBuf, String> {
    let candidates = std::env::var_os("SHORTWAVE_FFMPEG_PATH")
        .map(std::path::PathBuf::from)
        .into_iter()
        .chain(std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("ffmpeg.exe"))));
    let path = candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| "缺少随应用提供的 FFmpeg 9.1（请将 ffmpeg.exe 放在 Shortwave.exe 同目录）".to_string())?;

    let mut file = File::open(&path).map_err(|error| format!("无法读取随包 FFmpeg：{error}"))?;
    let mut hasher = Sha256::new();
    let mut hash_buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut hash_buffer).map_err(|error| format!("无法校验随包 FFmpeg：{error}"))?;
        if read == 0 { break; }
        hasher.update(&hash_buffer[..read]);
    }
    let actual_hash = format!("{:x}", hasher.finalize());
    if !actual_hash.eq_ignore_ascii_case(FFMPEG_SHA256) {
        return Err(format!("FFmpeg 完整性校验失败（SHA-256 不匹配）：{}", path.display()));
    }

    let output = ProcessCommand::new(&path)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("无法确认随包 FFmpeg 版本：{error}"))?;
    let version = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || !version.starts_with(FFMPEG_VERSION_PREFIX) {
        return Err(format!("需要经审查的 FFmpeg 9.1 构建，实际为 {}", version.lines().next().unwrap_or("未知版本")));
    }
    Ok(path)
}

fn open_ffmpeg_stream(url: &str, on_track: crate::icy::TrackCallback) -> Result<AudioSource, String> {
    open_ffmpeg_stream_with_context(url, "FFmpeg HLS/HE-AAC 解码".into(), on_track)
}

fn open_ffmpeg_stream_with_context(url: &str, context: String, on_track: crate::icy::TrackCallback) -> Result<AudioSource, String> {
    let mut command = ProcessCommand::new(ffmpeg_path()?);
    command.args(["-nostdin", "-nostats", "-hide_banner", "-loglevel", "verbose", "-rw_timeout", "15000000",
        "-protocol_whitelist", "http,https,tcp,tls,crypto,data", "-i", url,
        "-vn", "-f", "s16le", "-acodec", "pcm_s16le", "-ar", "44100", "-ac", "2", "pipe:1"])
        .stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
    let mut child = command.spawn().map_err(|error| format!("{context}：无法启动经校验的随包 FFmpeg（{error}）"))?;
    let stdout = child.stdout.take().ok_or("FFmpeg 未提供 PCM 输出")?;
    let stderr = child.stderr.take().ok_or("FFmpeg 未提供错误输出")?;
    thread::Builder::new().name("shortwave-ffmpeg-log".into()).spawn(move || {
        crate::icy::read_ffmpeg_metadata(stderr, on_track);
    }).map_err(|error| {
        let _ = child.kill();
        let _ = child.wait();
        format!("无法启动 FFmpeg 日志读取线程：{error}")
    })?;

    // Read PCM from the child on a dedicated thread and hand fixed-size
    // chunks to the audio callback. The callback must never block on pipe
    // I/O: a network stall would otherwise stall the output device thread.
    let (tx, rx) = mpsc::sync_channel::<Vec<i16>>(16);
    let stop = Arc::new(AtomicBool::new(false));
    let reader_stop = Arc::clone(&stop);
    let reader = thread::Builder::new()
        .name("shortwave-ffmpeg-pcm".into())
        .spawn(move || {
            let mut stdout = stdout;
            let mut pcm = [0u8; FFMPEG_PCM_BUFFER_BYTES + 1];
            let mut carry = 0usize;
            loop {
                if reader_stop.load(Ordering::Relaxed) { break; }
                let read = match stdout.read(&mut pcm[carry..FFMPEG_PCM_BUFFER_BYTES + 1]) {
                    Ok(0) => break,
                    Ok(read) => read,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                let pcm_len = carry + read;
                let sample_bytes = pcm_len - (pcm_len % 2);
                let mut samples = Vec::with_capacity(sample_bytes / 2);
                for pair in pcm[..sample_bytes].chunks_exact(2) {
                    samples.push(i16::from_le_bytes([pair[0], pair[1]]));
                }
                if sample_bytes < pcm_len {
                    pcm[0] = pcm[sample_bytes];
                    carry = 1;
                } else {
                    carry = 0;
                }
                if samples.is_empty() { continue; }
                if tx.send(samples).is_err() { break; }
            }
        })
        .map_err(|error| {
            let _ = child.kill();
            let _ = child.wait();
            format!("无法启动 FFmpeg PCM 读取线程：{error}")
        })?;

    Ok(Box::new(FfmpegPcmSource {
        child,
        rx: Some(rx),
        current: Vec::new(),
        pos: 0,
        ended: false,
        stop,
        reader: Some(reader),
    }))
}

struct FfmpegPcmSource {
    child: Child,
    rx: Option<mpsc::Receiver<Vec<i16>>>,
    current: Vec<i16>,
    pos: usize,
    ended: bool,
    stop: Arc<AtomicBool>,
    reader: Option<thread::JoinHandle<()>>,
}
impl Iterator for FfmpegPcmSource {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        if self.ended { return None; }
        if self.pos < self.current.len() {
            let sample = self.current[self.pos];
            self.pos += 1;
            return Some(sample);
        }
        let Some(rx) = self.rx.as_ref() else {
            self.ended = true;
            return None;
        };
        match rx.try_recv() {
            Ok(chunk) => {
                self.current = chunk;
                self.pos = 0;
                if self.current.is_empty() { return Some(0); }
                self.pos = 1;
                Some(self.current[0])
            }
            // Underrun: feed digital silence and keep the stream alive while
            // FFmpeg reconnects or the network recovers.
            Err(mpsc::TryRecvError::Empty) => Some(0),
            Err(mpsc::TryRecvError::Disconnected) => {
                self.ended = true;
                None
            }
        }
    }
}
impl Source for FfmpegPcmSource {
    fn current_frame_len(&self) -> Option<usize> { None }
    fn channels(&self) -> u16 { 2 }
    fn sample_rate(&self) -> u32 { 44_100 }
    fn total_duration(&self) -> Option<Duration> { None }
}
impl Drop for FfmpegPcmSource {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if !self.ended {
            let _ = self.child.kill();
        }
        // Drop the receiver first so a reader blocked in `send` wakes up.
        self.rx.take();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        let _ = self.child.wait();
    }
}

struct StreamInner {
    reader: Box<dyn Read + Send>,
    buf: Vec<u8>,
    /// Absolute stream offset of `buf[0]`.
    base: u64,
    /// Absolute read cursor.
    pos: u64,
    eof: bool,
}

/// A minimal `Read + Seek` adapter over a live HTTP response. It keeps a
/// sliding buffer so the decoder can read a never-ending radio stream without
/// downloading the whole response up front.
pub struct RadioStream {
    inner: Mutex<StreamInner>,
}

impl RadioStream {
    fn new(reader: Box<dyn Read + Send>) -> Self {
        Self {
            inner: Mutex::new(StreamInner {
                reader,
                buf: Vec::with_capacity(64 * 1024),
                base: 0,
                pos: 0,
                eof: false,
            }),
        }
    }
}

impl Read for RadioStream {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut inner = self.inner.lock().map_err(|_| io::Error::other("stream lock poisoned"))?;
        loop {
            let end = inner.base + inner.buf.len() as u64;
            if inner.pos < end {
                let offset = (inner.pos - inner.base) as usize;
                let available = inner.buf.len() - offset;
                let count = available.min(out.len());
                out[..count].copy_from_slice(&inner.buf[offset..offset + count]);
                inner.pos += count as u64;
                return Ok(count);
            }
            if inner.eof {
                return Ok(0);
            }
            if inner.buf.len() >= MAX_BUFFER_BYTES {
                // Drop the oldest consumed bytes but keep a short tail for
                // decoders that occasionally re-read recent frames.
                let drop_count = inner.buf.len() - RETAIN_BYTES;
                inner.buf.drain(..drop_count);
                inner.base += drop_count as u64;
            }
            let mut chunk = [0u8; 16 * 1024];
            match inner.reader.read(&mut chunk) {
                Ok(0) => inner.eof = true,
                Ok(n) => inner.buf.extend_from_slice(&chunk[..n]),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
    }
}

impl Seek for RadioStream {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let mut inner = self.inner.lock().map_err(|_| io::Error::other("stream lock poisoned"))?;
        let end = inner.base + inner.buf.len() as u64;
        let target: i128 = match from {
            SeekFrom::Start(offset) => offset as i128,
            SeekFrom::Current(delta) => inner.pos as i128 + delta as i128,
            SeekFrom::End(delta) if inner.eof => end as i128 + delta as i128,
            SeekFrom::End(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "cannot seek from the end of a live stream",
                ))
            }
        };
        if target < 0 || target < inner.base as i128 || target > end as i128 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek outside the buffered stream window",
            ));
        }
        inner.pos = target as u64;
        Ok(inner.pos)
    }
}

struct RecorderControl {
    active: AtomicBool,
    file: Mutex<Option<BufWriter<File>>>,
    format: Mutex<Option<(u32, u16)>>,
    samples_written: AtomicU64,
}

impl RecorderControl {
    fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            file: Mutex::new(None),
            format: Mutex::new(None),
            samples_written: AtomicU64::new(0),
        }
    }

    fn set_format(&self, sample_rate: u32, channels: u16) {
        *self.format.lock().unwrap() = Some((sample_rate, channels));
    }

    /// Start writing a 16-bit PCM WAV file. The two size fields are patched
    /// when recording stops (or the stream ends), so the result is playable
    /// in any standard audio player.
    fn start(&self, path: &str) -> Result<(), String> {
        let (sample_rate, channels) = self
            .format
            .lock()
            .unwrap()
            .ok_or_else(|| "音频流尚未解码完成，请稍后再试".to_string())?;
        let path = std::path::Path::new(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("无法创建录制目录：{error}"))?;
        }
        let mut file = File::create(path).map_err(|error| format!("无法创建录制文件：{error}"))?;
        let mut header = Vec::with_capacity(44);
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&0u32.to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16u32.to_le_bytes());
        header.extend_from_slice(&1u16.to_le_bytes()); // PCM
        header.extend_from_slice(&channels.to_le_bytes());
        header.extend_from_slice(&sample_rate.to_le_bytes());
        let block_align = channels as u32 * 2;
        header.extend_from_slice(&(sample_rate * block_align).to_le_bytes());
        header.extend_from_slice(&(block_align as u16).to_le_bytes());
        header.extend_from_slice(&16u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&0u32.to_le_bytes());
        file.write_all(&header)
            .map_err(|error| format!("无法写入 WAV 文件头：{error}"))?;
        self.samples_written.store(0, Ordering::Relaxed);
        *self.file.lock().unwrap() = Some(BufWriter::with_capacity(64 * 1024, file));
        self.active.store(true, Ordering::Release);
        Ok(())
    }

    fn stop(&self) {
        self.active.store(false, Ordering::Release);
        let writer = self.file.lock().unwrap().take();
        if let Some(mut writer) = writer {
            let data_bytes = self.samples_written.load(Ordering::Relaxed).saturating_mul(2);
            let data_bytes = data_bytes.min(u32::MAX as u64 - 36) as u32;
            let _ = writer.flush();
            let file = writer.get_mut();
            let _ = file.seek(SeekFrom::Start(4));
            let _ = file.write_all(&(data_bytes + 36).to_le_bytes());
            let _ = file.seek(SeekFrom::Start(40));
            let _ = file.write_all(&data_bytes.to_le_bytes());
            let _ = file.flush();
        }
    }

    fn write_sample(&self, sample: i16) {
        if !self.active.load(Ordering::Relaxed) {
            return;
        }
        if let Ok(mut guard) = self.file.lock() {
            if let Some(writer) = guard.as_mut() {
                if writer.write_all(&sample.to_le_bytes()).is_ok() {
                    self.samples_written.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

/// Wraps a decoder and taps its decoded 16-bit PCM samples into the recorder.
struct RecordingSource<S> {
    inner: S,
    recorder: Arc<RecorderControl>,
}

impl<S> RecordingSource<S> {
    fn new(inner: S, recorder: Arc<RecorderControl>) -> Self {
        Self { inner, recorder }
    }
}

impl<S: Iterator<Item = i16>> Iterator for RecordingSource<S> {
    type Item = i16;

    fn next(&mut self) -> Option<i16> {
        let sample = self.inner.next()?;
        self.recorder.write_sample(sample);
        Some(sample)
    }
}

impl<S: Source<Item = i16>> Source for RecordingSource<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn pause_and_resume_leave_state_for_the_audio_worker() {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared {
            state: AtomicU32::new(PlaybackState::Playing as u32),
            error: Mutex::new(None),
            recording_path: Mutex::new(None),
            track: Mutex::new((0, None)),
        });
        let engine = Engine {
            tx,
            shared: Arc::clone(&shared),
            volume_bits: AtomicU32::new(0.8f32.to_bits()),
            muted: AtomicBool::new(false),
            generation: AtomicU64::new(0),
        };

        engine.pause();
        assert!(matches!(rx.try_recv().unwrap(), Command::Pause));
        // The worker checks Playing before pausing the sink. Changing the
        // shared state in the caller would make that check skip the command.
        assert_eq!(engine.state(), PlaybackState::Playing);

        shared.state.store(PlaybackState::Paused as u32, Ordering::SeqCst);
        engine.resume();
        assert!(matches!(rx.try_recv().unwrap(), Command::Resume));
        assert_eq!(engine.state(), PlaybackState::Paused);
    }

    #[test]
    fn state_round_trips() {
        for state in [
            PlaybackState::Stopped,
            PlaybackState::Loading,
            PlaybackState::Playing,
            PlaybackState::Paused,
            PlaybackState::Error,
        ] {
            assert_eq!(state_from_u32(state_to_u32(state)), state);
        }
    }

    #[test]
    fn radio_stream_reads_and_seeks_within_window() {
        let data: Vec<u8> = (0..=255u8).cycle().take(200_000).collect();
        let mut stream = RadioStream::new(Box::new(Cursor::new(data.clone())));
        let mut head = [0u8; 32];
        stream.read_exact(&mut head).unwrap();
        assert_eq!(&head[..], &data[..32]);
        stream.seek(SeekFrom::Start(100)).unwrap();
        let mut middle = [0u8; 16];
        stream.read_exact(&mut middle).unwrap();
        assert_eq!(&middle[..], &data[100..116]);
        stream.seek(SeekFrom::Current(-8)).unwrap();
        let mut back = [0u8; 8];
        stream.read_exact(&mut back).unwrap();
        assert_eq!(&back[..], &data[108..116]);
        assert!(stream.seek(SeekFrom::End(-1)).is_err());
    }

    #[test]
    fn radio_stream_slides_buffer_on_long_streams() {
        let data = vec![0xABu8; MAX_BUFFER_BYTES + 128 * 1024];
        let mut stream = RadioStream::new(Box::new(Cursor::new(data)));
        let mut buf = vec![0u8; 32 * 1024];
        let mut total = 0usize;
        loop {
            let n = stream.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            assert!(buf[..n].iter().all(|byte| *byte == 0xAB));
            total += n;
        }
        assert_eq!(total, MAX_BUFFER_BYTES + 128 * 1024);
    }

    #[test]
    fn recording_writes_playable_wav_header_and_pcm() {
        let dir = std::env::temp_dir().join(format!("shortwave-audio-{}", uuid::Uuid::new_v4()));
        let path = dir.join("sample.wav");
        let control = Arc::new(RecorderControl::new());
        control.set_format(48_000, 2);
        control.start(path.to_str().unwrap()).unwrap();
        control.write_sample(-2);
        control.write_sample(258);
        control.stop();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 40);
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 4);
        assert_eq!(&bytes[44..], &[0xFE, 0xFF, 0x02, 0x01]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
