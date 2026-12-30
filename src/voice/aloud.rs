//! Answers read aloud, for when a chat window cannot be read, as in a headset. The voice is Supertone's Supertonic 3
//! (OpenRAIL-M) run by sherpa-onnx (Apache 2.0), both fetched by src/fetch.rs into sc-user\voice\aloud. It runs on this
//! PC's processor, on a thread of its own, sentence by sentence, so that the first is heard while the next is made.

use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::Duration;

pub const FOLDER: &str = "aloud";
const LIBRARY: &str = if cfg!(windows) { "sherpa-onnx-c-api.dll" } else { "libsherpa-onnx-c-api.so" };
/// The places in the settings blocks below are those of this version and no other.
const VERSION: &str = "2.0.4";
/// In the order the library's settings name them.
const MODEL: [&str; 7] = ["duration_predictor.int8.onnx", "text_encoder.int8.onnx", "vector_estimator.int8.onnx", "vocoder.int8.onnx", "tts.json", "unicode_indexer.bin", "voice.bin"];
/// As the settings window names them; the model numbers them so.
pub const VOICES: [&str; 10] = ["Woman 1", "Woman 2", "Woman 3", "Woman 4", "Woman 5", "Man 1", "Man 2", "Man 3", "Man 4", "Man 5"];
/// It takes about 300 MB while it is in memory.
const REST: Duration = Duration::from_secs(600);
/// More than this many letters are not read out: a long answer is there to be read.
const MOST: usize = 1200;
/// A piece shorter than this goes along with the next; one longer is cut at a comma or a gap.
const SHORT: usize = 24;
const LONG: usize = 220;

#[derive(Clone, Debug, PartialEq)]
pub struct How {
    pub voice: usize,
    /// 1.0 is the voice's own pace.
    pub speed: f32,
    /// 0 to 1.
    pub loud: f32,
}

struct Line {
    text: String,
    how: How,
    /// Not said any more once this is not the newest.
    era: u32,
}

pub struct Aloud {
    to: Sender<Line>,
    era: Arc<AtomicU32>,
    broken: Arc<AtomicBool>,
}

/// Where the sound goes: mono samples, as many a second as the model makes.
pub trait Out {
    fn send(&mut self, sound: Vec<i16>);
    /// Something is still to be heard.
    fn busy(&mut self) -> bool;
}

/// SherpaOnnxOfflineTtsConfig (456 bytes) and SherpaOnnxGenerationConfig (104) of version 2.0.4 as plain bytes, zero where
/// nothing is said. The places are from the library's own header (offsetof), the same on Windows and Linux.
#[repr(C, align(8))]
struct Block<const N: usize>([u8; N]);

impl<const N: usize> Block<N> {
    fn put<const M: usize>(&mut self, at: usize, v: [u8; M]) {
        self.0[at..at + M].copy_from_slice(&v);
    }
    fn text(&mut self, at: usize, v: &CStr) {
        self.put(at, (v.as_ptr() as usize).to_ne_bytes());
    }
}

#[repr(C)]
struct Sound {
    samples: *const f32,
    n: i32,
    rate: i32,
}

type Told = Option<unsafe extern "C" fn(*const f32, i32, f32, *mut c_void) -> i32>;

struct Calls {
    create: unsafe extern "C" fn(*const Block<456>) -> *const c_void,
    destroy: unsafe extern "C" fn(*const c_void),
    make: unsafe extern "C" fn(*const c_void, *const c_char, *const Block<104>, Told, *mut c_void) -> *const Sound,
    drop_sound: unsafe extern "C" fn(*const Sound),
    /// Keeps the library in memory.
    _lib: libloading::Library,
}

fn load(folder: &Path) -> Result<Calls, String> {
    // Typing by voice has the same library; one of it in memory is enough.
    let theirs = folder.with_file_name(super::parakeet::FOLDER).join(LIBRARY);
    let lib = super::vosk::open(&if theirs.is_file() { theirs } else { folder.join(LIBRARY) }).map_err(|e| format!("{LIBRARY}: {e}"))?;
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
        Ok(Calls { create: get!("CreateOfflineTts"), destroy: get!("DestroyOfflineTts"), make: get!("OfflineTtsGenerateWithConfig"), drop_sound: get!("DestroyOfflineTtsGeneratedAudio"), _lib: lib })
    }
}

/// The model in memory.
struct Model<'a> {
    calls: &'a Calls,
    at: *const c_void,
}

impl<'a> Model<'a> {
    fn new(calls: &'a Calls, folder: &Path) -> Result<Self, String> {
        let text = |s: &str| CString::new(s).map_err(|e| e.to_string());
        let files = MODEL.iter().map(|f| text(&folder.join(f).to_string_lossy())).collect::<Result<Vec<_>, _>>()?;
        let cpu = text("cpu")?;
        let mut b = Block([0; 456]);
        b.put(56, 2i32.to_ne_bytes()); // threads: the game needs the others
        b.text(64, &cpu);
        for (n, file) in files.iter().enumerate() {
            b.text(368 + n * 8, file);
        }
        b.put(432, 1i32.to_ne_bytes()); // sentences at a time
        // SAFETY: every text the block points to lives until after the call, which copies them.
        let at = unsafe { (calls.create)(&b) };
        if at.is_null() { Err("the voice could not be read".into()) } else { Ok(Model { calls, at }) }
    }

    /// The words as samples, and how many of them make a second.
    fn make(&self, words: &str, how: &How) -> Option<(Vec<i16>, u32)> {
        let text = CString::new(words).ok()?;
        let extra = CString::new(format!("{{\"lang\":\"{}\"}}", language(words))).ok()?;
        let mut b = Block([0; 104]);
        b.put(0, 0.2f32.to_ne_bytes()); // quiet between sentences
        b.put(4, (1.05 * how.speed).to_ne_bytes());
        b.put(8, (how.voice as i32).to_ne_bytes());
        b.put(40, 8i32.to_ne_bytes()); // rounds of polishing
        b.text(48, &extra);
        // SAFETY: made, read and given back here; the texts live until after the call.
        unsafe {
            let s = (self.calls.make)(self.at, text.as_ptr(), &b, None, std::ptr::null_mut());
            if s.is_null() {
                return None;
            }
            let (n, rate) = ((*s).n.max(0) as usize, (*s).rate.max(1) as u32);
            let sound = if n == 0 || (*s).samples.is_null() { Vec::new() } else { std::slice::from_raw_parts((*s).samples, n).iter().map(|v| (v.clamp(-1.0, 1.0) * how.loud * 32767.0) as i16).collect() };
            (self.calls.drop_sound)(s);
            Some((sound, rate))
        }
    }
}

impl Drop for Model<'_> {
    fn drop(&mut self) {
        // SAFETY: made by create, given back once.
        unsafe { (self.calls.destroy)(self.at) }
    }
}

/// Which of the model's languages the words are in, told by the letters only that one uses; else English.
fn language(words: &str) -> &'static str {
    let has = |letters: &str| words.chars().any(|c| letters.contains(c));
    let from = |a: char, b: char| words.chars().any(|c| (a..=b).contains(&c));
    match () {
        _ if has("ăâîșțşţĂÂÎȘȚŞŢ") => "ro",
        _ if has("ßäöüÄÖÜ") => "de",
        _ if has("ąęłńśźżĄĘŁŃŚŹŻ") => "pl",
        _ if has("ñ¿¡Ñ") => "es",
        _ if has("ãõÃÕ") => "pt",
        _ if has("éèêëçàùœÉÈÊÇÀ") => "fr",
        _ if has("іїєґІЇЄҐ") => "uk",
        _ if from('а', 'я') => "ru",
        _ if from('α', 'ω') => "el",
        _ if from('\u{3040}', '\u{30ff}') => "ja",
        _ if from('\u{ac00}', '\u{d7a3}') => "ko",
        _ => "en",
    }
}

/// An answer as it is read out: without the marks that are for the eye, in pieces of a sentence or so.
pub fn sentences(text: &str) -> Vec<String> {
    let mut plain = String::new();
    for line in text.lines() {
        let mut line = line.trim_start_matches(|c: char| c.is_whitespace() || "#>*-\u{2022}".contains(c)).trim_end().to_owned();
        // [words](address) keeps its words.
        while let Some((a, b, c)) = line.find("](").and_then(|b| Some((line[..b].rfind('[')?, b, b + line[b..].find(')')?))) {
            line = format!("{}{}{}", &line[..a], &line[a + 1..b], &line[c + 1..]);
        }
        let words: Vec<&str> = line.split_whitespace().map(|w| if w.contains("://") { "a link" } else if w == "+" || w == "&" { "and" } else { w }).collect();
        let line: String = words.join(" ").chars().filter(|c| c.is_alphanumeric() || " .,;:!?'\"%()-/\u{2019}\u{a3}$\u{20ac}\u{b0}\u{bf}\u{a1}".contains(*c)).collect();
        let line = line.trim();
        if line.chars().any(char::is_alphanumeric) {
            plain += line;
            // A heading or an item of a list ends like a sentence.
            plain += if line.ends_with(['.', '!', '?', ':', ';', ',']) { " " } else { ". " };
        }
    }
    let mut out = Vec::new();
    let (mut piece, mut all) = (String::new(), 0);
    let mut letters = plain.chars().peekable();
    while let Some(c) = letters.next() {
        piece.push(c);
        all += 1;
        let n = piece.chars().count();
        let gap = letters.peek().is_none_or(|c| c.is_whitespace());
        if gap && (".!?".contains(c) && n >= SHORT || ",;:".contains(c) && n >= LONG / 2) || c == ' ' && n >= LONG {
            out.push(std::mem::take(&mut piece).trim().to_owned());
            if all >= MOST {
                return out;
            }
        }
    }
    let rest = piece.trim();
    if rest.chars().any(char::is_alphanumeric) {
        out.push(rest.to_owned());
    }
    out
}

fn run<O: Out>(folder: &Path, from: &Receiver<Line>, era: &AtomicU32, open: impl Fn(u32) -> Option<O>) -> Result<(), String> {
    let calls = load(folder)?;
    let mut model: Option<Model> = None;
    loop {
        let line = match from.recv_timeout(REST) {
            Ok(l) => l,
            Err(RecvTimeoutError::Timeout) => {
                model = None;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        let wanted = || era.load(SeqCst) == line.era;
        // Opened for each answer: the device may be another one by now. Dropped, it falls silent.
        let mut out: Option<O> = None;
        for words in sentences(&line.text) {
            if !wanted() {
                break;
            }
            if model.is_none() {
                model = Some(Model::new(&calls, folder)?);
            }
            let Some((sound, rate)) = model.as_ref().and_then(|m| m.make(&words, &line.how)) else { continue };
            if out.is_none() {
                out = open(rate);
            }
            match &mut out {
                Some(out) if wanted() && !sound.is_empty() => out.send(sound),
                Some(_) => {}
                // Nowhere to say it.
                None => break,
            }
        }
        while wanted() && out.as_mut().is_some_and(|o| o.busy()) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Aloud {
    /// `None` when its files were never fetched. `say` gets a line when something is wrong with them.
    pub fn start<O: Out + 'static>(voice: &Path, open: impl Fn(u32) -> Option<O> + Send + 'static, say: impl Fn(String) + Send + 'static) -> Option<Self> {
        let folder: PathBuf = voice.join(FOLDER);
        if !folder.join(LIBRARY).is_file() || MODEL.iter().any(|f| !folder.join(f).is_file()) {
            return None;
        }
        let (to, from) = channel();
        let (era, broken) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicBool::new(false)));
        let (now, tell) = (era.clone(), broken.clone());
        std::thread::spawn(move || {
            if let Err(e) = run(&folder, &from, &now, open) {
                tell.store(true, SeqCst);
                say(format!("Reading aloud is off: {e}"));
            }
        });
        Some(Aloud { to, era, broken })
    }

    pub fn broken(&self) -> bool {
        self.broken.load(SeqCst)
    }

    /// After what is being said now.
    pub fn say(&self, text: &str, how: How) {
        let _ = self.to.send(Line { text: text.to_owned(), how, era: self.era.load(SeqCst) });
    }

    /// Quiet at once, and nothing of what was still to come.
    pub fn stop(&self) {
        self.era.fetch_add(1, SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_for_the_eye_is_not_read_out() {
        assert_eq!(sentences("**Mute + R3:** tap recenters, hold is theater mode.\n- See [the page](https://a.b/c) \u{1f642}\n\nhttps://x.y"), ["Mute and R3: tap recenters, hold is theater mode.", "See the page. a link."]);
        assert_eq!(sentences("Yes. It is 3.5 km away, go there now."), ["Yes. It is 3.5 km away, go there now."]);
        assert_eq!(sentences("Your notes are saved now. The flicker is fixed too! And that is all of it"), ["Your notes are saved now.", "The flicker is fixed too!", "And that is all of it."]);
        assert!(sentences("  \n***\n\u{1f642}").is_empty());
        let long = "word ".repeat(1000);
        let pieces = sentences(&long);
        assert!(pieces.iter().all(|p| p.chars().count() <= LONG) && pieces.iter().map(|p| p.len()).sum::<usize>() < MOST + LONG);
    }

    #[test]
    fn languages_by_their_letters() {
        assert_eq!(["Hold Mute", "Ține apăsat", "Drücke", "Привет", "¿Dónde?"].map(language), ["en", "ro", "de", "ru", "es"]);
    }

    /// With SC_EDGE_ALOUD, a folder that holds `aloud` with the files, it is tried for real.
    #[test]
    fn it_speaks() {
        struct Heap(Arc<std::sync::Mutex<Vec<i16>>>);
        impl Out for Heap {
            fn send(&mut self, sound: Vec<i16>) {
                self.0.lock().unwrap().extend(sound);
            }
            fn busy(&mut self) -> bool {
                false
            }
        }
        let Some(folder) = std::env::var_os("SC_EDGE_ALOUD") else { return };
        let heap = Arc::new(std::sync::Mutex::new(Vec::new()));
        let into = heap.clone();
        let a = Aloud::start(Path::new(&folder), move |rate| (rate == 44_100).then(|| Heap(into.clone())), |e| panic!("{e}")).expect("the files are there");
        let how = How { voice: 0, speed: 1.0, loud: 0.8 };
        a.say(&std::env::var("SC_EDGE_WORDS").unwrap_or("Your notes are saved. The flicker is fixed.".into()), how.clone());
        std::thread::sleep(Duration::from_secs(6));
        let first = heap.lock().unwrap().clone();
        assert!(first.len() > 44_100 && first.iter().any(|v| v.unsigned_abs() > 3000), "{}", first.len());
        a.say("This one is not wanted any more, and neither is the rest of it.", how);
        a.stop();
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(heap.lock().unwrap().len(), first.len());
        if let Some(to) = std::env::var_os("SC_EDGE_WAV") {
            std::fs::write(to, first.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
        }
    }
}
