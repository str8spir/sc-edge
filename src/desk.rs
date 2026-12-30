//! The app as a guest of the desktop: a message when it cannot start, one copy at a time, starting again,
//! starting with Windows and waiting for the game.

use std::path::Path;

/// The game's own programs, its loader among them, begin so. The loader comes seconds before the game itself.
pub const GAME: &str = "starcitizen";

/// The switch for a start that only waits, and the one for a start that takes over from a copy that is ending.
pub const WAIT: &str = "--tray";
pub const AFTER: &str = "--after";

pub fn has(switch: &str) -> bool {
    std::env::args().any(|a| a == switch)
}

/// Starts this program once more. The new one waits until this one has ended.
pub fn again(switches: &[&str]) {
    let Ok(me) = std::env::current_exe() else { return };
    let mut c = std::process::Command::new(me);
    c.arg(AFTER).args(switches);
    quiet(&mut c);
    if let Err(e) = c.spawn() {
        tell(&format!("SC Edge could not start again: {e}"));
    }
}

/// Without a window for programs that would open a black one.
pub fn quiet(c: &mut std::process::Command) {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(c, 0x0800_0000);
    #[cfg(not(windows))]
    let _ = c;
}

/// Shows a folder, or a file in its folder.
pub fn show(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("explorer.exe");
        if path.is_file() {
            c.raw_arg(format!("/select,\"{}\"", path.display()));
        } else {
            let _ = std::fs::create_dir_all(path);
            c.raw_arg(format!("\"{}\"", path.display()));
        }
        let _ = c.spawn();
    }
    #[cfg(not(windows))]
    println!("folder: {}", path.display());
}

/// Opens a file with the program you use for its kind.
pub fn play(path: &Path) {
    #[cfg(windows)]
    here::open(path);
    #[cfg(not(windows))]
    println!("play: {}", path.display());
}

#[cfg(not(windows))]
pub fn tell(words: &str) {
    eprintln!("{words}");
}

#[cfg(not(windows))]
pub fn programs() -> Vec<String> {
    Vec::new()
}

#[cfg(not(windows))]
pub fn start_with_windows(_on: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub use here::*;

#[cfg(windows)]
mod here {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_SETFOREGROUND};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// A message to click away, as there is no window to print to.
    pub fn tell(words: &str) {
        // SAFETY: two null-ended texts that outlive the call.
        unsafe { MessageBoxW(null_mut(), wide(words).as_ptr(), wide("SC Edge").as_ptr(), MB_ICONWARNING | MB_SETFOREGROUND) };
    }

    pub fn open(path: &std::path::Path) {
        let (what, file) = (wide("open"), wide(&path.to_string_lossy()));
        // SAFETY: null-ended texts that outlive the call.
        unsafe { windows_sys::Win32::UI::Shell::ShellExecuteW(null_mut(), what.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL) };
    }

    /// The names of the programs that run now, in small letters.
    pub fn programs() -> Vec<String> {
        let mut all = Vec::new();
        // SAFETY: the list is made, walked and closed here; the entry says its own size.
        unsafe {
            let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if list == INVALID_HANDLE_VALUE {
                return all;
            }
            let mut one: PROCESSENTRY32W = std::mem::zeroed();
            one.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut more = Process32FirstW(list, &mut one);
            while more != 0 {
                let end = one.szExeFile.iter().position(|&c| c == 0).unwrap_or(one.szExeFile.len());
                all.push(String::from_utf16_lossy(&one.szExeFile[..end]).to_lowercase());
                more = Process32NextW(list, &mut one);
            }
            CloseHandle(list);
        }
        all
    }

    /// Windows' list of what starts with you, for your account only. The entry goes when it is switched off.
    pub fn start_with_windows(on: bool) -> Result<(), String> {
        let (key, name) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Run"), wide("SC Edge"));
        // SAFETY: null-ended names, and a value as long as told.
        let error = unsafe {
            if on {
                let me = std::env::current_exe().map_err(|e| e.to_string())?;
                let line = wide(&format!("\"{}\" {}", me.display(), super::WAIT));
                RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, line.as_ptr().cast(), line.len() as u32 * 2)
            } else if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) != 0 {
                // Not there.
                0
            } else {
                RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
            }
        };
        if error == 0 { Ok(()) } else { Err(format!("Windows' start list could not be changed (error {error})")) }
    }
}
