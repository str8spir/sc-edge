//! The log of a run: a file of its own in `logs`, and the newest lines for the settings window.

use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

const KEPT: usize = 600;

#[derive(Default)]
struct Lines {
    file: Option<File>,
    path: PathBuf,
    /// The newest lines, and the number of the first of them.
    lines: VecDeque<String>,
    first: u64,
}

impl Lines {
    fn add(&mut self, line: String) {
        if let Some(f) = &mut self.file {
            let _ = writeln!(f, "{line}");
        }
        self.lines.push_back(line);
        if self.lines.len() > KEPT {
            self.lines.pop_front();
            self.first += 1;
        }
    }
}

#[derive(Clone)]
pub struct Journal(Arc<Mutex<Lines>>, Instant);

impl Default for Journal {
    fn default() -> Self {
        Journal(Default::default(), Instant::now())
    }
}

impl Journal {
    pub fn to(path: PathBuf, file: File) -> Self {
        Journal(Arc::new(Mutex::new(Lines { file: Some(file), path, ..Lines::default() })), Instant::now())
    }

    fn lock(&self) -> MutexGuard<'_, Lines> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn say(&self, text: &str) {
        let line = format!("[{:8.2}] {text}", self.1.elapsed().as_secs_f64());
        println!("{line}");
        self.lock().add(line);
    }

    /// A fault goes into the log too. It may strike while the log is held, so this never waits.
    pub fn catch_faults(&self) {
        let (me, usual) = (self.clone(), std::panic::take_hook());
        std::panic::set_hook(Box::new(move |fault| {
            if let Ok(mut l) = me.0.try_lock() {
                l.add(format!("[{:8.2}] FAULT in {}: {fault}", me.1.elapsed().as_secs_f64(), std::thread::current().name().unwrap_or("a helper")));
            }
            usual(fault);
        }));
    }

    pub fn path(&self) -> PathBuf {
        self.lock().path.clone()
    }

    /// The lines from number `from` on, and the number to ask for next.
    pub fn since(&self, from: u64) -> (u64, Vec<String>) {
        let l = self.lock();
        let next = l.first + l.lines.len() as u64;
        // A number from an earlier run says nothing here.
        let skip = if from > next { 0 } else { from.saturating_sub(l.first) as usize };
        (next, l.lines.iter().skip(skip).cloned().collect())
    }
}

/// Text fit to be shown to others: no passphrase, and nobody's name in a folder.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if line.trim_start_matches('\u{feff}').trim_start().starts_with("passphrase") {
            out += "passphrase = (left out)\n";
            continue;
        }
        let mut rest = line;
        while let Some(at) = ["\\Users\\", "/Users/", "/home/"].iter().filter_map(|w| Some(rest.to_ascii_lowercase().find(&w.to_ascii_lowercase())? + w.len())).min() {
            out += &rest[..at];
            out += "(name)";
            rest = &rest[at..];
            rest = &rest[rest.find(['\\', '/', '"', '\'']).unwrap_or(rest.len())..];
        }
        out += rest;
        out.push('\n');
    }
    out
}

/// What helps to find a fault, in one file: the newest logs and your settings, without passphrase and names.
/// Everything in it can be read in any text editor before it is given to anybody.
pub fn report(home: &crate::home::Home) -> std::io::Result<PathBuf> {
    let mut files = Vec::new();
    let mut add = |name: String, path: &Path| {
        if let Ok(b) = std::fs::read(path) {
            files.push((name, clean(&String::from_utf8_lossy(&b)).into_bytes()));
        }
    };
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for log in crate::home::named(&home.logs(), ".log").iter().rev().take(5) {
        add(format!("logs/{}", name(log)), log);
    }
    add("sc-edge.toml".into(), &home.config());
    for f in ["hud.toml", "my-controls.toml", "layout.txt"] {
        add(f.into(), &home.user.join(f));
    }
    for f in crate::home::named(&home.user.join("settings"), ".toml") {
        add(format!("settings/{}", name(&f)), &f);
    }
    files.push(("version.txt".into(), format!("SC Edge {}\n", env!("CARGO_PKG_VERSION")).into_bytes()));
    let path = home.logs().join(format!("SC Edge report {}.zip", crate::home::stamp()));
    std::fs::create_dir_all(home.logs())?;
    std::fs::write(&path, zip(&files))?;
    Ok(path)
}

/// A zip file with everything in it as it is, not made smaller.
fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let at = out.len() as u32;
        // Version 2.0, names in UTF-8, stored, 1 January 1980.
        let mut head = Vec::new();
        for n in [20u16, 0x0800, 0, 0, 0x21] {
            head.extend(n.to_le_bytes());
        }
        for n in [crc(data), data.len() as u32, data.len() as u32] {
            head.extend(n.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(data);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (at, n) = (out.len() as u32, files.len() as u16);
    out.extend(&list);
    out.extend(b"PK\x05\x06\x00\x00\x00\x00");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn crc(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |c, &b| (0..8).fold(c ^ u32::from(b), |c, _| (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_gets_each_line_once() {
        let j = Journal::default();
        j.say("one");
        let (next, lines) = j.since(0);
        assert!(next == 1 && lines[0].ends_with("one"));
        assert_eq!(j.since(next), (1, vec![]));
        for n in 0..KEPT + 10 {
            j.say(&n.to_string());
        }
        let (next, lines) = j.since(1);
        assert_eq!((next as usize, lines.len()), (KEPT + 11, KEPT));
        assert_eq!(j.since(99_999).1.len(), KEPT, "a page left open from another run");
    }

    #[test]
    fn nothing_personal_goes_out() {
        let text = "\u{feff}passphrase = \"secret\"\nGame.log: D:\\Games\\Game.log\nread C:\\Users\\Jane Doe\\AppData\\x and c:/users/jane/y\n  passphrase=1";
        let c = clean(text);
        assert_eq!(c, "passphrase = (left out)\nGame.log: D:\\Games\\Game.log\nread C:\\Users\\(name)\\AppData\\x and c:/users/(name)/y\npassphrase = (left out)\n");
    }

    #[test]
    fn a_report_can_be_opened_and_keeps_the_secret() {
        let user = std::env::temp_dir().join(format!("sc-report-{}", std::process::id()));
        let home = crate::home::Home { program: PathBuf::new(), user: user.clone() };
        std::fs::create_dir_all(user.join("settings")).unwrap();
        std::fs::write(home.config(), "passphrase = \"secret-word\"\nrumble = 90\n").unwrap();
        std::fs::write(user.join("settings/hud.toml"), "change = \"slide\"\n").unwrap();
        let (_, mut log) = home.new_log().unwrap();
        writeln!(log, "a line").unwrap();
        let path = report(&home).unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!raw.windows(11).any(|w| w == b"secret-word"));
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        // Python's own reader checks every sum.
        let seen = std::process::Command::new("python3").args(["-I", "-c", "import sys,zipfile; z=zipfile.ZipFile(sys.argv[1]); assert z.testzip() is None; print(' '.join(sorted(z.namelist()))); print(z.read('sc-edge.toml').decode())"]).arg(&path).output();
        if let Ok(o) = seen {
            let said = String::from_utf8_lossy(&o.stdout).into_owned();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            assert!(said.contains("settings/hud.toml") && said.contains("version.txt") && said.contains("rumble = 90") && said.contains(".log"), "{said}");
        }
        std::fs::remove_dir_all(user).unwrap();
    }
}
