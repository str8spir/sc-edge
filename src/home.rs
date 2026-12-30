//! Where things are. The program is one file; what the settings window shows is inside it. Everything of yours is
//! in one folder, and a new version finds it there.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/inside.rs"));

/// How many logs and how many recordings of the D-BOX feed stay.
const LOGS: usize = 30;
const FEEDS: usize = 2;

#[derive(Clone, Debug)]
pub struct Home {
    /// The folder the program is in. A `pages` or `ui` folder of your own there goes before what is inside.
    pub program: PathBuf,
    /// Your folder: settings, looks, voice files, logs and tests.
    pub user: PathBuf,
}

impl Home {
    pub fn find() -> Self {
        let program = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
        let user = yours(&program, std::env::var_os("APPDATA").map(PathBuf::from).as_deref());
        Home { program, user }
    }

    pub fn config(&self) -> PathBuf {
        self.user.join("sc-edge.toml")
    }

    pub fn logs(&self) -> PathBuf {
        self.user.join("logs")
    }

    pub fn tests(&self) -> PathBuf {
        self.user.join("test")
    }

    /// The note of what HidHide was told, to undo it after a crash.
    pub fn hidden(&self) -> PathBuf {
        self.user.join("hidden-pad.txt")
    }

    /// Where a running app writes how its settings window is reached.
    pub fn address(&self) -> PathBuf {
        self.user.join("settings-address.txt")
    }

    /// The settings file of an earlier version, taken over once. Those lay beside each version's program.
    pub fn take_over(&self) -> Option<PathBuf> {
        let to = self.config();
        if to.exists() {
            return None;
        }
        let around = [Some(self.program.as_path()), self.program.parent()].into_iter().flatten();
        let folders = around.flat_map(|p| std::iter::once(p.to_owned()).chain(std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path())));
        let newest = folders.map(|f| f.join("sc-edge.toml")).filter_map(|f| Some((std::fs::metadata(&f).ok()?.modified().ok()?, f))).max()?.1;
        std::fs::create_dir_all(&self.user).ok()?;
        std::fs::copy(&newest, &to).ok()?;
        Some(newest)
    }

    /// A new log, named by when it began, and the oldest gone.
    pub fn new_log(&self) -> std::io::Result<(PathBuf, std::fs::File)> {
        let folder = self.logs();
        std::fs::create_dir_all(&folder)?;
        let logs = named(&folder, ".log");
        for old in logs.iter().rev().skip(LOGS - 1) {
            let _ = std::fs::remove_file(old);
        }
        let path = folder.join(format!("{}.log", stamp()));
        let file = std::fs::File::create(&path)?;
        Ok((path, file))
    }

    /// Of the tests' recordings of the D-BOX feed, which are large, only the newest stay.
    pub fn thin_feeds(&self) {
        let mut all: Vec<PathBuf> = std::fs::read_dir(self.tests()).into_iter().flatten().flatten().map(|e| e.path().join("dbox.jsonl")).filter(|p| p.is_file()).collect();
        all.sort();
        for old in all.iter().rev().skip(FEEDS) {
            let _ = std::fs::remove_file(old);
        }
    }
}

/// The files in `folder` whose name ends so, the oldest first: their names begin with the time.
pub fn named(folder: &Path, end: &str) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(end)).collect();
    all.sort();
    all
}

/// `sc-user` beside the program, or beside its folder as with the versions so far; else Windows' own place for it.
fn yours(program: &Path, appdata: Option<&Path>) -> PathBuf {
    let beside = [Some(program), program.parent()].into_iter().flatten().map(|p| p.join("sc-user")).find(|p| p.is_dir());
    beside.unwrap_or_else(|| appdata.map_or_else(|| program.join("sc-user"), |a| a.join("SC Edge")))
}

/// A file of the settings window, "ui/app.js": yours beside the program, or the one inside.
pub fn file(program: &Path, path: &str) -> Option<Cow<'static, [u8]>> {
    match std::fs::read(program.join(path)) {
        Ok(own) => Some(own.into()),
        Err(_) => INSIDE.iter().find(|f| f.0 == path).map(|f| f.1.into()),
    }
}

/// The settings pages, "haptics" before "haptics-feel": the plain file names the page.
pub fn pages(program: &Path) -> Vec<(String, String)> {
    let inside = INSIDE.iter().filter_map(|f| f.0.strip_prefix("pages/")).map(str::to_owned);
    let own = std::fs::read_dir(program.join("pages")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = inside.chain(own).filter_map(|n| n.strip_suffix(".toml").map(str::to_owned)).collect();
    names.sort();
    names.dedup();
    names.into_iter().filter_map(|n| Some((n.clone(), String::from_utf8_lossy(&file(program, &format!("pages/{n}.toml"))?).into_owned()))).collect()
}

/// SteamVR's library as a file Windows can load: beside the program, or put into your folder from the one inside.
pub fn openvr(home: &Home) -> Option<PathBuf> {
    let beside = home.program.join("openvr_api.dll");
    if beside.is_file() || OPENVR.is_empty() {
        return beside.is_file().then_some(beside);
    }
    let path = home.user.join("parts").join("openvr_api.dll");
    if std::fs::metadata(&path).map_or(0, |m| m.len()) != OPENVR.len() as u64 {
        std::fs::create_dir_all(path.parent()?).ok()?;
        std::fs::write(&path, OPENVR).ok()?;
    }
    Some(path)
}

/// Now, for the name of a file: "2026-12-30 21.05.09", by this PC's clock.
pub fn stamp() -> String {
    let [y, mo, d, h, mi, s] = now();
    format!("{y:04}-{mo:02}-{d:02} {h:02}.{mi:02}.{s:02}")
}

#[cfg(windows)]
fn now() -> [u32; 6] {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: Windows fills a plain struct.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    [t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond].map(u32::from)
}

#[cfg(not(windows))]
fn now() -> [u32; 6] {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let [y, m, d] = date(s / 86400);
    [y, m, d, (s / 3600 % 24) as u32, (s / 60 % 60) as u32, (s % 60) as u32]
}

/// The date so many days after the first of 1970.
#[cfg(not(windows))]
fn date(days: u64) -> [u32; 3] {
    // Counted in years that begin in March, so that the odd day comes last.
    let z = days + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    [(yoe + era * 400 + u64::from(m <= 2)) as u32, m as u32, (doy - (153 * mp + 2) / 5 + 1) as u32]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sc-home-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn yours_is_found_wherever_the_program_stands() {
        let all = folder("find");
        let (old, appdata) = (all.join("0.28.0"), all.join("roaming"));
        std::fs::create_dir_all(&old).unwrap();
        assert_eq!(yours(&old, Some(&appdata)), appdata.join("SC Edge"), "a first start");
        assert_eq!(yours(&old, None), old.join("sc-user"));
        std::fs::create_dir_all(all.join("sc-user")).unwrap();
        assert_eq!(yours(&old, Some(&appdata)), all.join("sc-user"), "in a version's folder");
        assert_eq!(yours(&all, Some(&appdata)), all.join("sc-user"), "right beside it");
        std::fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn the_newest_settings_are_taken_over_once() {
        let all = folder("take");
        for (n, v) in ["0.27.0", "0.27.4"].iter().enumerate() {
            std::fs::create_dir_all(all.join(v)).unwrap();
            let f = std::fs::File::create(all.join(v).join("sc-edge.toml")).unwrap();
            std::io::Write::write_all(&mut &f, v.as_bytes()).unwrap();
            f.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + n as u64)).unwrap();
        }
        for program in [all.join("0.28.0"), all.clone()] {
            let home = Home { user: program.join("sc-user-x"), program };
            std::fs::create_dir_all(&home.program).unwrap();
            assert!(home.take_over().unwrap().ends_with("0.27.4/sc-edge.toml"));
            assert_eq!(std::fs::read_to_string(home.config()).unwrap(), "0.27.4");
            assert_eq!(home.take_over(), None, "yours stays from then on");
        }
        std::fs::remove_dir_all(all).unwrap();
    }

    #[test]
    fn logs_do_not_pile_up() {
        let home = Home { program: PathBuf::new(), user: folder("logs") };
        std::fs::create_dir_all(home.logs()).unwrap();
        for n in 0..LOGS + 5 {
            std::fs::write(home.logs().join(format!("2020-01-01 00.00.{n:02}.log")), "old").unwrap();
        }
        let (path, _) = home.new_log().unwrap();
        let all = named(&home.logs(), ".log");
        assert_eq!((all.len(), all.last()), (LOGS, Some(&path)));
        std::fs::remove_dir_all(home.user).unwrap();
    }

    #[test]
    fn your_own_page_goes_before_the_one_inside() {
        let dir = folder("pages");
        let inside = pages(&dir);
        assert!(inside.iter().any(|p| p.0 == "haptics" && p.1.contains("id = \"haptics\"")));
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::write(dir.join("pages/haptics.toml"), "mine").unwrap();
        std::fs::write(dir.join("pages/new.toml"), "new").unwrap();
        let with = pages(&dir);
        assert_eq!(with.len(), inside.len() + 1);
        assert!(with.contains(&("haptics".into(), "mine".into())) && with.contains(&("new".into(), "new".into())));
        assert!(file(&dir, "ui/index.html").is_some() && file(&dir, "ui/none.html").is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(not(windows))]
    fn the_date_is_right() {
        for (days, day) in [(0, [1970, 1, 1]), (19_782, [2024, 2, 29]), (20_817, [2026, 12, 30]), (20_819, [2027, 1, 1])] {
            assert_eq!(date(days), day);
        }
    }
}
