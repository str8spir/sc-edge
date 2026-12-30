//! The recogniser for free typing: NVIDIA's Parakeet model (CC BY 4.0) run by sherpa-onnx (Apache 2.0), both
//! fetched by "Get dictation files.cmd" into sc-user\voice\dictation. It runs on this PC's processor, on a
//! thread of its own, is read in when you first speak and let go of again after a while without a word.
//! In a test here it got 2 words in 100 wrong where the small command model got 14 wrong.

use super::dictate::{Words, Writer};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

pub const FOLDER: &str = "dictation";
const LIBRARY: &str = if cfg!(windows) { "sherpa-onnx-c-api.dll" } else { "libsherpa-onnx-c-api.so" };
/// The places in the settings block below are those of this version and no other.
const VERSION: &str = "2.0.4";
const MODEL: [&str; 5] = ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt", "bpe.vocab"];
/// It takes about 1.3 GB while it is in memory.
const REST: Duration = Duration::from_secs(600);
/// Words while you talk: not sooner than this, nor for more than this many samples.
const SOON: Duration = Duration::from_millis(600);
const LIVE: usize = 16_000 * 20;

enum Message {
    /// Which go this is, for its answers.
    Begin(u32),
    Hear(Vec<i16>),
    End,
    Names(Vec<String>),
}

pub struct Parakeet {
    to: Sender<Message>,
    from: Receiver<(u32, Words)>,
    turn: u32,
    /// Its files are there but do not work: the commands' recogniser is the one to ask.
    broken: Arc<AtomicBool>,
}

/// SherpaOnnxOfflineRecognizerConfig of version 2.0.4 as plain bytes, zero where nothing is said. The places
/// are from the library's own header (offsetof), the same on Windows and Linux.
#[repr(C, align(8))]
struct Block([u8; 640]);

impl Block {
    fn put<const N: usize>(&mut self, at: usize, v: [u8; N]) {
        self.0[at..at + N].copy_from_slice(&v);
    }
    fn number(&mut self, at: usize, v: i32) {
        self.put(at, v.to_ne_bytes());
    }
    fn text(&mut self, at: usize, v: &CStr) {
        self.put(at, (v.as_ptr() as usize).to_ne_bytes());
    }
}

struct Calls {
    create: unsafe extern "C" fn(*const Block) -> *const c_void,
    destroy: unsafe extern "C" fn(*const c_void),
    stream: unsafe extern "C" fn(*const c_void) -> *const c_void,
    drop_stream: unsafe extern "C" fn(*const c_void),
    accept: unsafe extern "C" fn(*const c_void, i32, *const f32, i32),
    decode: unsafe extern "C" fn(*const c_void, *const c_void),
    result: unsafe extern "C" fn(*const c_void) -> *const *const c_char,
    drop_result: unsafe extern "C" fn(*const *const c_char),
    /// Keeps the library in memory.
    _lib: libloading::Library,
}

fn load(folder: &Path) -> Result<Calls, String> {
    let lib = super::vosk::open(&folder.join(LIBRARY)).map_err(|e| format!("{LIBRARY}: {e}"))?;
    // SAFETY: the names and shapes are those of the library's header; the version is asked for before the rest.
    unsafe {
        macro_rules! get {
            ($name:literal) => {
                *lib.get(concat!("SherpaOnnx", $name, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $name))?
            };
        }
        let version: unsafe extern "C" fn() -> *const c_char = get!("GetVersionStr");
        let version = CStr::from_ptr(version()).to_string_lossy();
        if version != VERSION {
            return Err(format!("{LIBRARY} is version {version}, not {VERSION}"));
        }
        Ok(Calls {
            create: get!("CreateOfflineRecognizer"),
            destroy: get!("DestroyOfflineRecognizer"),
            stream: get!("CreateOfflineStream"),
            drop_stream: get!("DestroyOfflineStream"),
            accept: get!("AcceptWaveformOffline"),
            decode: get!("DecodeOfflineStream"),
            result: get!("GetOfflineStreamResult"),
            drop_result: get!("DestroyOfflineRecognizerResult"),
            _lib: lib,
        })
    }
}

/// The model in memory.
struct Model<'a> {
    calls: &'a Calls,
    at: *const c_void,
}

impl<'a> Model<'a> {
    fn new(calls: &'a Calls, folder: &Path, names: &[String]) -> Result<Self, String> {
        let list = folder.join("names-used.txt");
        std::fs::write(&list, names.join("\n") + "\n").map_err(|e| format!("{}: {e}", list.display()))?;
        let text = |s: &str| CString::new(s).map_err(|e| e.to_string());
        let path = |name: &str| text(&folder.join(name).to_string_lossy());
        let files = [path(MODEL[0])?, path(MODEL[1])?, path(MODEL[2])?, path(MODEL[3])?, path(MODEL[4])?, path("names-used.txt")?];
        let words = [text("cpu")?, text("nemo_transducer")?, text("bpe")?, text("modified_beam_search")?];
        let mut b = Block([0; 640]);
        b.number(0, 16_000);
        b.number(4, 80);
        for (at, file) in [8, 16, 24, 104, 144, 560].into_iter().zip(&files) {
            b.text(at, file);
        }
        for (at, word) in [120, 128, 136, 544].into_iter().zip(&words) {
            b.text(at, word);
        }
        b.number(112, 3); // threads
        b.number(552, 4); // paths looked at side by side
        b.put(568, 2.0f32.to_ne_bytes()); // how much a name from the list is preferred
        // SAFETY: every text the block points to lives until after the call, which copies them.
        let at = unsafe { (calls.create)(&b) };
        if at.is_null() { Err("the speech model could not be read".into()) } else { Ok(Model { calls, at }) }
    }

    fn write(&self, sound: &[f32]) -> String {
        // SAFETY: made, used and given back here, in the order the header asks for.
        unsafe {
            let s = (self.calls.stream)(self.at);
            if s.is_null() {
                return String::new();
            }
            (self.calls.accept)(s, 16_000, sound.as_ptr(), sound.len() as i32);
            (self.calls.decode)(self.at, s);
            let r = (self.calls.result)(s);
            // The text is the first thing in the result.
            let text = if r.is_null() || (*r).is_null() { String::new() } else { CStr::from_ptr(*r).to_string_lossy().trim().to_owned() };
            if !r.is_null() {
                (self.calls.drop_result)(r);
            }
            (self.calls.drop_stream)(s);
            text
        }
    }
}

impl Drop for Model<'_> {
    fn drop(&mut self) {
        // SAFETY: made by create, given back once.
        unsafe { (self.calls.destroy)(self.at) }
    }
}

/// Speech of no more than a click or breath makes the model invent a word.
fn silent(sound: &[f32]) -> bool {
    let loud = |piece: &[f32]| (piece.iter().map(|v| v * v).sum::<f32>() / piece.len() as f32).sqrt() > 0.004;
    sound.chunks(1600).filter(|p| loud(p)).count() < 2
}

fn run(calls: Calls, folder: PathBuf, from: Receiver<Message>, to: Sender<(u32, Words)>, say: impl Fn(String)) {
    let mut names = super::dictate::names("").0;
    let mut model: Option<Model> = None;
    let mut turn = 0;
    let (mut sound, mut told, mut next) = (Vec::<f32>::new(), 0, Instant::now());
    loop {
        let message = match from.recv_timeout(REST) {
            Ok(m) => m,
            Err(RecvTimeoutError::Timeout) => {
                model = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        match message {
            Message::Names(new) => {
                if new != names {
                    (names, model) = (new, None);
                }
            }
            Message::Begin(now) => {
                turn = now;
                (sound, told, next) = (Vec::new(), 0, Instant::now() + SOON);
                if model.is_none() {
                    match Model::new(&calls, &folder, &names) {
                        Ok(m) => model = Some(m),
                        Err(e) => say(format!("Typing by voice: {e}")),
                    }
                }
            }
            Message::Hear(new) => {
                sound.extend(new.iter().map(|&v| f32::from(v) / 32768.0));
                let Some(m) = model.as_ref().filter(|_| Instant::now() >= next && sound.len() < LIVE && sound.len() > told + 4_800) else { continue };
                if silent(&sound) {
                    continue;
                }
                let started = Instant::now();
                let _ = to.send((turn, Words::SoFar(m.write(&sound))));
                told = sound.len();
                // At most a quarter of the time is spent on it: the game needs the processor more.
                next = Instant::now() + SOON.max(started.elapsed() * 3);
            }
            Message::End => {
                let all = model.as_ref().filter(|_| !silent(&sound)).map_or_else(String::new, |m| m.write(&sound));
                sound.clear();
                let _ = to.send((turn, Words::All(all)));
            }
        }
    }
}

impl Parakeet {
    /// `None` when its files were never fetched. `say` gets a line when something is wrong with them.
    pub fn start(voice: &Path, say: impl Fn(String) + Send + 'static) -> Option<Self> {
        let folder = voice.join(FOLDER);
        if !folder.join(LIBRARY).is_file() || MODEL.iter().any(|f| !folder.join(f).is_file()) {
            return None;
        }
        let (to, inbox) = channel();
        let (outbox, from) = channel();
        let broken = Arc::new(AtomicBool::new(false));
        let tell = broken.clone();
        std::thread::spawn(move || match load(&folder) {
            Ok(calls) => run(calls, folder, inbox, outbox, |e| {
                tell.store(true, Relaxed);
                say(e);
            }),
            Err(e) => {
                tell.store(true, Relaxed);
                say(format!("Typing by voice is off: {e}"));
            }
        });
        Some(Parakeet { to, from, turn: 0, broken })
    }

    pub fn broken(&self) -> bool {
        self.broken.load(Relaxed)
    }

    /// The names it listens for, your own among them.
    pub fn names(&self, names: Vec<String>) {
        let _ = self.to.send(Message::Names(names));
    }
}

impl Writer for Parakeet {
    fn begin(&mut self) {
        self.turn += 1;
        let _ = self.to.send(Message::Begin(self.turn));
    }
    fn hear(&mut self, sound: Vec<i16>) {
        let _ = self.to.send(Message::Hear(sound));
    }
    fn end(&mut self) {
        let _ = self.to.send(Message::End);
    }
    fn read(&mut self) -> Option<Words> {
        // An answer left over from before is not this one's.
        self.from.try_iter().find(|(turn, _)| *turn == self.turn).map(|(_, words)| words)
    }
}
