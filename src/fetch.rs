//! The voice files, fetched when you press the button for them and at no other time. Each file is checked against
//! the sum of the one that was tested before anything of it is used.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// One file of a set: where from, its name, its size and its SHA-256.
struct File(&'static str, &'static str, u64, &'static str);

pub struct Set {
    pub id: &'static str,
    /// Under `sc-user\voice`.
    folder: &'static str,
    /// Where the files are that do not say it themselves.
    base: &'static str,
    files: &'static [File],
    /// What is taken out of each archive: everything whose path begins so, without that beginning.
    unpack: &'static [(&'static str, &'static str, &'static str)],
}

/// The library that runs what reads and what speaks, sherpa-onnx, Apache 2.0: https://github.com/k2-fsa/sherpa-onnx
const SHERPA: File = File("https://files.pythonhosted.org/packages/17/1c/c257f40d17c228c627961f7d65fbb2aa4397c7393cb6779b99eeb32f9947/sherpa_onnx_core-2.0.4-py3-none-win_amd64.whl", "sherpa.zip", 18_346_926, "c4ae7a06bedc35b52f1278c2dbddd5d33758ae0573a11357bcf87577c8502574");
const SHERPA_LIBS: &[(&str, &str, &str)] = &[("sherpa.zip", "sherpa_onnx/lib/onnxruntime.dll", "onnxruntime.dll"), ("sherpa.zip", "sherpa_onnx/lib/sherpa-onnx-c-api.dll", "sherpa-onnx-c-api.dll")];

pub const SETS: [Set; 3] = [
    // Vosk, Apache 2.0: https://alphacephei.com/vosk
    Set {
        id: "commands",
        folder: "",
        base: "",
        files: &[
            File("https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip", "vosk-model-small-en-us-0.15.zip", 41_205_931, "30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498"),
            File("https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip", "vosk-win64-0.3.45.zip", 14_882_445, "f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b"),
        ],
        unpack: &[("vosk-model-small-en-us-0.15.zip", "vosk-model-small-en-us-0.15/", "vosk-model-small-en-us-0.15/"), ("vosk-win64-0.3.45.zip", "vosk-win64-0.3.45/lib", "lib"), ("vosk-win64-0.3.45.zip", "vosk-win64-0.3.45/libvosk.dll", "libvosk.dll")],
    },
    // Parakeet TDT 0.6B v2 by NVIDIA, CC BY 4.0, as prepared by sherpa-onnx
    Set {
        id: "dictation",
        folder: "dictation",
        base: "https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8/resolve/c71fb9dd741f3f98f5149db796c59affd29341f3/",
        files: &[
            File("tokens.txt", "tokens.txt", 9_384, "ec182b70dd42113aff6c5372c75cac58c952443eb22322f57bbd7f53977d497d"),
            File("bpe.vocab", "bpe.vocab", 12_441, "23286427234a08393da0a6511bbccaf8edab3dc77378279d8b129137a235dbbb"),
            File("decoder.int8.onnx", "decoder.int8.onnx", 7_257_753, "4d097bae3bac5c96018d5293ba39f1b657296102b142affda40378f38b020f41"),
            File("joiner.int8.onnx", "joiner.int8.onnx", 1_739_080, "77a29f3e5ac7d37074e0af465391b80f314015d5b97f0f90c6c7767f1d56f428"),
            File("encoder.int8.onnx", "encoder.int8.onnx", 652_282_309, "928beda4b0aeebed5f577a60d7047a798228073fc3d32782ed3e7526f5760353"),
            SHERPA,
        ],
        unpack: SHERPA_LIBS,
    },
    // Supertonic 3 by Supertone, OpenRAIL-M, as prepared by sherpa-onnx: https://huggingface.co/Supertone/supertonic-3
    Set {
        id: "aloud",
        folder: crate::voice::aloud::FOLDER,
        base: "https://huggingface.co/csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11/resolve/cca5a0e6c96e1d2c720986bf7e75fcc81dee3ae4/",
        files: &[
            File("tts.json", "tts.json", 8_253, "42078d3aef1cd43ab43021f3c54f47d2d75ceb4e75f627f118890128b06a0d09"),
            File("unicode_indexer.bin", "unicode_indexer.bin", 262_144, "8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30"),
            File("voice.bin", "voice.bin", 517_168, "67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8"),
            File("duration_predictor.int8.onnx", "duration_predictor.int8.onnx", 3_700_147, "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db"),
            File("text_encoder.int8.onnx", "text_encoder.int8.onnx", 36_416_150, "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff"),
            File("vocoder.int8.onnx", "vocoder.int8.onnx", 25_991_073, "e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152"),
            File("vector_estimator.int8.onnx", "vector_estimator.int8.onnx", 78_400_833, "20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd"),
            SHERPA,
        ],
        unpack: SHERPA_LIBS,
    },
];

/// How a set is coming along, for the settings window.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Way {
    pub id: &'static str,
    pub done: u64,
    pub all: u64,
    /// Finished, well or with what went wrong.
    pub end: Option<Result<(), String>>,
}

/// A download on a thread of its own.
#[derive(Clone, Default)]
pub struct Fetch(Arc<Mutex<Way>>);

impl Fetch {
    pub fn start(set: &'static Set, voice: PathBuf) -> Self {
        let way = Fetch(Arc::new(Mutex::new(Way { id: set.id, all: set.files.iter().map(|f| f.2).sum(), ..Way::default() })));
        let (me, to) = (way.clone(), voice.join(set.folder));
        std::thread::spawn(move || {
            let end = get(set, &to, &curl, |done| me.lock().done = done);
            me.lock().end = Some(end);
        });
        way
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Way> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn way(&self) -> Way {
        self.lock().clone()
    }
}

pub fn set(id: &str) -> Option<&'static Set> {
    const ALL: &[Set] = &SETS;
    ALL.iter().find(|s| s.id == id)
}

/// Fetches, checks, unpacks. What is whole already is not fetched again; the libraries come last, as the app looks
/// for them to tell whether a set is there.
fn get(set: &Set, to: &Path, load: &dyn Fn(&str, &Path, &dyn Fn(u64)) -> Result<(), String>, told: impl Fn(u64)) -> Result<(), String> {
    let tmp = to.join("download");
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut before = 0;
    for File(from, name, size, sum) in set.files {
        let (path, whole) = (tmp.join(name), tmp.join(format!("{name}.part")));
        if sha256(&path).as_deref() != Some(sum) {
            let url = if from.starts_with("https://") { (*from).to_owned() } else { format!("{}{from}", set.base) };
            load(&url, &whole, &|n| told(before + n))?;
            if sha256(&whole).as_deref() != Some(sum) {
                let _ = std::fs::remove_file(&whole);
                return Err(format!("{name} is not the file that was tested, so nothing of it was used. Try again later."));
            }
            std::fs::rename(&whole, &path).map_err(|e| e.to_string())?;
        }
        before += size;
        told(before);
    }
    let archives: Vec<&str> = set.unpack.iter().map(|u| u.0).collect();
    for File(_, name, ..) in set.files.iter().filter(|f| !archives.contains(&f.1)) {
        put(&tmp.join(name), &to.join(name))?;
    }
    for (archive, from, into) in set.unpack {
        let zip = std::fs::read(tmp.join(archive)).map_err(|e| e.to_string())?;
        for (name, data) in unzip(&zip).ok_or_else(|| format!("{archive} could not be unpacked"))? {
            let Some(rest) = name.strip_prefix(from).filter(|_| !name.contains("..") && !name.contains(':') && !name.ends_with('/')) else { continue };
            let path = to.join(format!("{into}{rest}"));
            std::fs::create_dir_all(path.parent().unwrap_or(to)).and_then(|()| std::fs::write(&path, data()?)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let _ = std::fs::remove_dir_all(tmp);
    Ok(())
}

fn put(from: &Path, to: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(to);
    std::fs::rename(from, to).map_err(|e| format!("{}: {e}", to.display()))
}

static ENDING: AtomicBool = AtomicBool::new(false);

/// Ends what is running, as the app is about to end. What was fetched so far is gone on with the next time.
pub fn stop() {
    ENDING.store(true, SeqCst);
    std::thread::sleep(Duration::from_millis(300));
}

/// curl comes with Windows 10 and 11. It goes on where a broken download stopped.
fn curl(url: &str, to: &Path, told: &dyn Fn(u64)) -> Result<(), String> {
    let mut c = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    c.args(["-fsSL", "--retry", "3", "-C", "-", "-o"]).arg(to).arg(url).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    crate::desk::quiet(&mut c);
    let mut run = c.spawn().map_err(|e| format!("curl could not be started: {e}"))?;
    let end = loop {
        told(std::fs::metadata(to).map_or(0, |m| m.len()));
        if ENDING.load(SeqCst) {
            let _ = run.kill();
        }
        if let Some(end) = run.try_wait().map_err(|e| e.to_string())? {
            break end;
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    let mut why = String::new();
    let _ = run.stderr.take().map(|mut e| e.read_to_string(&mut why));
    if end.success() { Ok(()) } else { Err(format!("The download stopped: {}", why.trim().trim_start_matches("curl: "))) }
}

fn sha256(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
    let mut b = vec![0; 1 << 20];
    loop {
        match f.read(&mut b).ok()? {
            0 => break,
            n => sum.update(&b[..n]),
        }
    }
    Some(sum.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

type Open<'a> = Box<dyn Fn() -> std::io::Result<Vec<u8>> + 'a>;

/// The files in a zip archive, each unpacked only when asked for.
fn unzip(z: &[u8]) -> Option<Vec<(String, Open<'_>)>> {
    let two = |at: usize| Some(u16::from_le_bytes(z.get(at..at + 2)?.try_into().ok()?) as usize);
    let four = |at: usize| Some(u32::from_le_bytes(z.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = (0..=z.len().checked_sub(22)?).rev().take(66_000).find(|&i| z[i..].starts_with(b"PK\x05\x06"))?;
    let (n, mut at) = (two(end + 10)?, four(end + 16)?);
    let mut all: Vec<(String, Open<'_>)> = Vec::new();
    for _ in 0..n {
        if !z.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (how, small, large, head) = (two(at + 10)?, four(at + 20)?, four(at + 24)?, four(at + 42)?);
        let name = String::from_utf8_lossy(z.get(at + 46..at + 46 + two(at + 28)?)?).replace('\\', "/");
        let from = head + 30 + two(head + 26)? + two(head + 28)?;
        let data = z.get(from..from + small)?;
        all.push((name, Box::new(move || {
            let mut out = Vec::with_capacity(large);
            match how {
                0 => out.extend_from_slice(data),
                8 => drop(flate2::read::DeflateDecoder::new(data).take(large as u64).read_to_end(&mut out)?),
                _ => return Err(std::io::Error::other("packed in a way this app does not know")),
            }
            if out.len() == large { Ok(out) } else { Err(std::io::Error::other("cut short")) }
        })));
        at += 46 + two(at + 28)? + two(at + 30)? + two(at + 32)?;
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_set_is_put_together_and_a_wrong_file_is_not_used() {
        let dir = std::env::temp_dir().join(format!("sc-fetch-{}", std::process::id()));
        let to = dir.join("to");
        std::fs::create_dir_all(&dir).unwrap();
        // An archive as others make them, packed and with folders.
        let src = dir.join("a.zip");
        let made = std::process::Command::new("python3").args(["-I", "-c", "import sys,zipfile\nz=zipfile.ZipFile(sys.argv[1],'w',zipfile.ZIP_DEFLATED)\nz.writestr('top/lib/one.dll','one'*5000)\nz.writestr('top/lib/','')\nz.writestr('top/readme.txt','no')\nz.writestr('top/lib/../../../evil.dll','evil')\nz.close()"]).arg(&src).status();
        if !made.is_ok_and(|s| s.success()) {
            return;
        }
        std::fs::write(dir.join("words.txt"), "words").unwrap();
        let sum = |p: &Path| -> &'static str { Box::leak(sha256(p).unwrap().into_boxed_str()) };
        let files = vec![File("https://x/words.txt", "words.txt", 5, sum(&dir.join("words.txt"))), File("https://x/a.zip", "a.zip", 100, sum(&src))];
        let set = Set { id: "t", folder: "", base: "", files: Box::leak(files.into_boxed_slice()), unpack: &[("a.zip", "top/lib/", "")] };
        let from = dir.clone();
        let load = move |url: &str, to: &Path, told: &dyn Fn(u64)| {
            told(3);
            std::fs::copy(from.join(url.rsplit('/').next().unwrap()), to).map(drop).map_err(|e| e.to_string())
        };
        let seen = std::cell::RefCell::new(Vec::new());
        get(&set, &to, &load, |n| seen.borrow_mut().push(n)).unwrap();
        assert_eq!(std::fs::read_to_string(to.join("one.dll")).unwrap(), "one".repeat(5000));
        assert!(to.join("words.txt").is_file() && !to.join("readme.txt").exists() && !dir.join("evil.dll").exists() && !to.join("download").exists());
        assert_eq!(seen.into_inner(), [3, 5, 8, 105]);
        // Another file under the same name.
        std::fs::File::create(dir.join("words.txt")).unwrap().write_all(b"other").unwrap();
        std::fs::remove_file(to.join("one.dll")).unwrap();
        let e = get(&set, &to, &load, |_| {}).unwrap_err();
        assert!(e.contains("words.txt is not the file") && !to.join("one.dll").exists());
        assert_eq!(std::fs::read_to_string(to.join("words.txt")).unwrap(), "words", "the good one stays");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
