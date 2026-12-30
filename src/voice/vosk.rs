//! The recogniser: Vosk (Apache 2.0), loaded from your voice folder while the app runs, on a thread of its own.
//! For commands it only chooses between the phrases that work where you are. Without a phrase to choose from it
//! writes down what it hears, roughly: that is for typing while the better recogniser's files are not there.

use super::dictate::{Words, Writer};
use super::Ears;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

pub const LIBRARY: &str = if cfg!(windows) { "libvosk.dll" } else { "libvosk.so" };
pub const MODEL: &str = "vosk-model-small-en-us-0.15";

enum Message {
    Start(Vec<String>),
    Feed(Vec<i16>),
    Finish,
}

pub struct Vosk {
    to: Sender<Message>,
    from: Receiver<(String, f32)>,
}

type Model = *mut c_void;
type Recogniser = *mut c_void;

struct Calls {
    model_new: unsafe extern "C" fn(*const c_char) -> Model,
    new: unsafe extern "C" fn(Model, f32, *const c_char) -> Recogniser,
    new_free: unsafe extern "C" fn(Model, f32) -> Recogniser,
    words: unsafe extern "C" fn(Recogniser, c_int),
    accept: unsafe extern "C" fn(Recogniser, *const i16, c_int) -> c_int,
    result: unsafe extern "C" fn(Recogniser) -> *const c_char,
    finished: unsafe extern "C" fn(Recogniser) -> *const c_char,
    free: unsafe extern "C" fn(Recogniser),
    /// Keeps the library in memory.
    _lib: libloading::Library,
}

pub(super) fn open(path: &Path) -> Result<libloading::Library, libloading::Error> {
    #[cfg(windows)]
    {
        // Its own DLLs are looked for beside it.
        use libloading::os::windows::{Library, LOAD_WITH_ALTERED_SEARCH_PATH};
        unsafe { Library::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH) }.map(Into::into)
    }
    #[cfg(not(windows))]
    unsafe {
        libloading::Library::new(path)
    }
}

fn load(folder: &Path) -> Result<(Calls, Model), String> {
    let lib = open(&folder.join(LIBRARY)).map_err(|e| format!("{LIBRARY}: {e}"))?;
    let model_dir = folder.join(MODEL);
    if !model_dir.is_dir() {
        return Err(format!("{} is missing", model_dir.display()));
    }
    let path = CString::new(model_dir.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    unsafe {
        macro_rules! get {
            ($name:literal) => {
                *lib.get(concat!($name, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $name))?
            };
        }
        let quiet: unsafe extern "C" fn(c_int) = get!("vosk_set_log_level");
        quiet(-1);
        let calls = Calls {
            model_new: get!("vosk_model_new"),
            new: get!("vosk_recognizer_new_grm"),
            new_free: get!("vosk_recognizer_new"),
            words: get!("vosk_recognizer_set_words"),
            accept: get!("vosk_recognizer_accept_waveform_s"),
            result: get!("vosk_recognizer_result"),
            finished: get!("vosk_recognizer_final_result"),
            free: get!("vosk_recognizer_free"),
            _lib: lib,
        };
        let model = (calls.model_new)(path.as_ptr());
        if model.is_null() {
            return Err("the speech model could not be read".into());
        }
        Ok((calls, model))
    }
}

/// The words and the lowest certainty among them, from one of Vosk's answers.
fn answer(json: &str) -> Option<(String, f32)> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let text = v["text"].as_str().filter(|t| !t.is_empty())?.to_owned();
    let sure = v["result"].as_array().map(|w| w.iter().filter_map(|w| w["conf"].as_f64()).fold(1.0, f64::min)).unwrap_or(0.0);
    Some((text, sure as f32))
}

fn text(at: *const c_char) -> String {
    if at.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(at) }.to_string_lossy().into_owned()
}

fn run(calls: Calls, model: Model, from: Receiver<Message>, to: Sender<(String, f32)>) {
    let mut now: Option<Recogniser> = None;
    // What Vosk settled on before the end, at a pause.
    let mut parts: Vec<(String, f32)> = Vec::new();
    let mut free = false;
    for message in from {
        match message {
            Message::Start(mut phrases) => {
                if let Some(r) = now.take() {
                    unsafe { (calls.free)(r) };
                }
                parts.clear();
                free = phrases.is_empty();
                // Anything else is heard as this, and matches nothing.
                phrases.push("[unk]".into());
                let Ok(grammar) = CString::new(serde_json::Value::from(phrases).to_string()) else { continue };
                let r = unsafe { if free { (calls.new_free)(model, 16_000.0) } else { (calls.new)(model, 16_000.0, grammar.as_ptr()) } };
                if !r.is_null() {
                    unsafe { (calls.words)(r, 1) };
                    now = Some(r);
                }
            }
            Message::Feed(sound) => {
                if let Some(r) = now {
                    if unsafe { (calls.accept)(r, sound.as_ptr(), sound.len() as c_int) } == 1 {
                        parts.extend(answer(&text(unsafe { (calls.result)(r) })));
                    }
                }
            }
            Message::Finish => {
                if let Some(r) = now.take() {
                    parts.extend(answer(&text(unsafe { (calls.finished)(r) })));
                    unsafe { (calls.free)(r) };
                }
                // One command a press: two, or one with other talk, is none.
                let said = if free {
                    (parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" "), 1.0)
                } else if parts.len() == 1 { parts.remove(0) } else { (String::new(), 0.0) };
                parts.clear();
                let _ = to.send(said);
            }
        }
    }
}

impl Vosk {
    /// Loads in the background; `say` gets one line on how it went. Until then, presses wait in line.
    pub fn start(folder: PathBuf, say: impl FnOnce(String) + Send + 'static) -> Option<Self> {
        if !folder.join(LIBRARY).is_file() {
            return None;
        }
        let (to, inbox) = channel();
        let (outbox, from) = channel();
        std::thread::spawn(move || match load(&folder) {
            Ok((calls, model)) => {
                say("Voice commands: ready.".into());
                run(calls, model, inbox, outbox);
            }
            Err(e) => say(format!("Voice commands are off: {e}")),
        });
        Some(Vosk { to, from })
    }
}

impl Ears for Vosk {
    fn start(&mut self, phrases: Vec<String>) {
        // An answer left over from before is not this one's.
        while self.from.try_recv().is_ok() {}
        let _ = self.to.send(Message::Start(phrases));
    }
    fn feed(&mut self, sound: Vec<i16>) {
        let _ = self.to.send(Message::Feed(sound));
    }
    fn finish(&mut self) {
        let _ = self.to.send(Message::Finish);
    }
    fn poll(&mut self) -> Option<(String, f32)> {
        self.from.try_recv().ok()
    }
}

impl Writer for Vosk {
    fn begin(&mut self) {
        Ears::start(self, Vec::new());
    }
    fn hear(&mut self, sound: Vec<i16>) {
        Ears::feed(self, sound);
    }
    fn end(&mut self) {
        Ears::finish(self);
    }
    fn read(&mut self) -> Option<Words> {
        Ears::poll(self).map(|(text, _)| Words::All(text))
    }
}
