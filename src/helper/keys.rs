//! Your API keys, one file each in sc-user\helper-keys, encrypted by Windows for your own account
//! (DPAPI): the file is no use to anyone else, or on another PC. They are never written anywhere else.

use std::path::{Path, PathBuf};

pub const NAMES: [&str; 4] = ["claude", "chat-gpt", "gemini", "other"];

fn file(dir: &Path, who: &str) -> Option<PathBuf> {
    NAMES.contains(&who).then(|| dir.join(format!("{who}.key")))
}

pub fn has(dir: &Path, who: &str) -> bool {
    file(dir, who).is_some_and(|f| f.is_file())
}

pub fn read(dir: &Path, who: &str) -> Option<String> {
    let sealed = std::fs::read(file(dir, who)?).ok()?;
    String::from_utf8(open(&sealed)?).ok()
}

/// Saves a key, or with an empty one forgets it.
pub fn keep(dir: &Path, who: &str, key: &str) -> Result<(), String> {
    let f = file(dir, who).ok_or("no such AI")?;
    let key = key.trim();
    if key.is_empty() {
        return match std::fs::remove_file(f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    if !key.chars().all(|c| c.is_ascii_graphic()) || key.len() > 500 {
        return Err("that does not look like a key".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let sealed = seal(key.as_bytes()).ok_or("Windows could not encrypt the key, so it was not saved")?;
    std::fs::write(f, sealed).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn crypt(data: &[u8], seal: bool) -> Option<Vec<u8>> {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    // SAFETY: the input is read only, and what Windows gives back is copied and then freed once.
    unsafe {
        let ok = if seal {
            CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        if ok == 0 {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Some(bytes)
    }
}

#[cfg(windows)]
fn seal(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, true)
}

#[cfg(windows)]
fn open(data: &[u8]) -> Option<Vec<u8>> {
    crypt(data, false)
}

// The app runs on Windows only. Elsewhere nothing is saved, rather than saved in the clear.
#[cfg(not(windows))]
fn seal(_: &[u8]) -> Option<Vec<u8>> {
    None
}

#[cfg(not(windows))]
fn open(_: &[u8]) -> Option<Vec<u8>> {
    None
}
