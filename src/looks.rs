//! A whole look of the HUD in one file: designs, finish, colours, size and pictures, to keep, to pass on, and to
//! take from somebody else. Where the parts stand on your screen is not in it. A file from elsewhere can hold only
//! what the HUD page itself could set: each value is checked before anything is taken.

use crate::{edits, look};
use crate::settings::Settings;
use serde_json::{json, Map, Value as Json};
use std::path::{Path, PathBuf};

const KIND: &str = "sc-edge look";
/// What you had before another look was put on.
const BEFORE: &str = "before";

/// On the same page, but nobody else's to choose: what warns and tells you, and where things stand.
const YOURS: [&str; 14] = ["notices", "alarm", "lists", "landing", "hits", "contract", "height", "height_from", "pull_up", "beep", "beep_volume", "display", "snap", "per_ship"];

fn of_a_look(key: &str) -> bool {
    !YOURS.contains(&key)
}

fn folder(user: &Path) -> PathBuf {
    user.join("looks")
}

/// A name that is fit for a file.
fn name(given: &str) -> Result<String, String> {
    let n = given.trim().trim_end_matches(".json");
    let ok = !n.is_empty() && n.len() <= 40 && n.chars().all(|c| c.is_alphanumeric() || " -_".contains(c));
    ok.then(|| n.to_owned()).ok_or_else(|| "A name of up to 40 letters, digits, blanks, - and _.".to_owned())
}

/// The look as it is now.
pub fn now(s: &Settings, user: &Path) -> Result<Json, String> {
    let saved = s.snapshot()["saved"]["hud"].as_object().cloned().unwrap_or_default();
    let settings: Map<String, Json> = saved.into_iter().filter(|(k, v)| !v.is_object() && of_a_look(k)).collect();
    let file = edits::hud(user)?["file"].clone();
    let mut pictures = Map::new();
    for p in file["icons"].as_object().into_iter().flat_map(|m| m.values()).filter_map(Json::as_str).filter(|p| edits::plain(p)) {
        if let Ok(data) = std::fs::read(user.join("icons").join(format!("{p}.png"))) {
            pictures.insert(p.to_owned(), json!(crate::helper::base64(&data)));
        }
    }
    Ok(json!({ "kind": KIND, "made_with": env!("CARGO_PKG_VERSION"), "settings": settings, "hud": file, "pictures": pictures }))
}

pub fn keep(s: &Settings, user: &Path, given: &str) -> Result<String, String> {
    let name = name(given)?;
    std::fs::create_dir_all(folder(user)).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&now(s, user)?).map_err(|e| e.to_string())?;
    std::fs::write(folder(user).join(format!("{name}.json")), text).map_err(|e| e.to_string())?;
    Ok(name)
}

/// The looks you kept, by name; what you had before the last change comes last.
pub fn all(user: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder(user)).into_iter().flatten().flatten().filter_map(|f| f.file_name().to_string_lossy().strip_suffix(".json").map(str::to_owned)).collect();
    all.sort_by_key(|n| (n == BEFORE, n.to_lowercase()));
    all
}

pub fn put_on(s: &Settings, user: &Path, given: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(folder(user).join(format!("{}.json", name(given)?))).map_err(|e| e.to_string())?;
    take(s, user, &serde_json::from_str(&text).map_err(|e| format!("not a look: {e}"))?)
}

pub fn forget(user: &Path, given: &str) -> Result<(), String> {
    std::fs::remove_file(folder(user).join(format!("{}.json", name(given)?))).map_err(|e| e.to_string())
}

/// Puts a look on. What you had is kept first; nothing changes if any of it does not fit.
pub fn take(s: &Settings, user: &Path, new: &Json) -> Result<(), String> {
    if new["kind"] != KIND {
        return Err("This is not a look of SC Edge.".to_owned());
    }
    let given = new["settings"].as_object().cloned().unwrap_or_default();
    let mut values = Vec::new();
    for (key, v) in given.iter().filter(|g| of_a_look(g.0)) {
        let v = crate::panel::to_toml(v).ok_or_else(|| format!("{key} has no value"))?;
        // A newer copy may know more than this one: what is unknown here is left out.
        if s.known("hud", key) {
            if !s.suits("hud", key, &v) {
                return Err(format!("{key} cannot be that"));
            }
            values.push((key.clone(), v));
        }
    }
    let mut pictures = Vec::new();
    for (n, data) in new["pictures"].as_object().into_iter().flatten() {
        let data = data.as_str().and_then(bytes).ok_or("a picture is damaged")?;
        if !edits::plain(n) {
            return Err("a picture has a wrong name".to_owned());
        }
        edits::is_picture(&data)?;
        pictures.push((n.clone(), data));
    }
    let hud = &new["hud"];
    let mut file = toml::Table::new();
    for key in ["scale", "hide", "colours", "icons"] {
        if let Some(v) = hud.get(key).filter(|v| !v.is_null()) {
            file.insert(key.into(), table(v).ok_or_else(|| format!("{key} has no value"))?);
        }
    }
    let text = toml::to_string(&file).map_err(|e| e.to_string())?;
    look::Look::read(&text)?;

    keep(s, user, BEFORE)?;
    for (n, data) in &pictures {
        edits::add_icon(user, n, data)?;
    }
    let was = edits::hud(user)?["file"].clone();
    for key in ["scale", "hide"] {
        edits::set_hud(user, key, None, hud.get(key).unwrap_or(&Json::Null))?;
    }
    for key in ["colours", "icons"] {
        let none = Map::new();
        let (old, new) = (was[key].as_object().unwrap_or(&none), hud[key].as_object().unwrap_or(&none));
        for n in old.keys().filter(|n| !new.contains_key(*n)) {
            edits::set_hud(user, key, Some(n), &Json::Null)?;
        }
        for (n, v) in new {
            edits::set_hud(user, key, Some(n), v)?;
        }
    }
    let old = s.snapshot()["saved"]["hud"].as_object().cloned().unwrap_or_default();
    for key in old.iter().filter(|(k, v)| !v.is_object() && of_a_look(k) && !given.contains_key(*k)).map(|v| v.0) {
        s.set("hud", key, None, None)?;
    }
    for (key, v) in values {
        s.set("hud", &key, None, Some(v))?;
    }
    Ok(())
}

fn table(j: &Json) -> Option<toml::Value> {
    match j {
        Json::Object(o) => o.iter().map(|(k, v)| Some((k.clone(), crate::panel::to_toml(v)?))).collect::<Option<toml::Table>>().map(toml::Value::Table),
        v => crate::panel::to_toml(v),
    }
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0);
    for c in text.trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        (held, bits) = (held << 6 | u32::from(v), bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there(name: &str) -> (Settings, PathBuf) {
        let user = std::env::temp_dir().join(format!("sc-edge-looks-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        look::set_up(&user).unwrap();
        (Settings::open(&crate::home::pages(Path::new("")), &user.join("settings"), |e| panic!("{e}")), user)
    }

    #[test]
    fn a_look_goes_out_and_comes_back() {
        let (s, user) = there("round");
        s.set("hud", "design", None, Some("cluster".into())).unwrap();
        edits::set_hud(&user, "colours", Some("weapon"), &json!("#112233")).unwrap();
        edits::set_hud(&user, "scale", None, &json!(0.8)).unwrap();
        keep(&s, &user, "Night flight").unwrap();
        s.set("hud", "design", None, Some("rails".into())).unwrap();
        s.set("hud", "curve", None, Some(40.into())).unwrap();
        edits::set_hud(&user, "colours", Some("car"), &json!("#445566")).unwrap();
        put_on(&s, &user, "Night flight").unwrap();
        assert_eq!((s.text("hud.design"), s.number("hud.curve")), ("cluster".to_owned(), 0.0), "what it does not have is as it was made");
        let file = edits::hud(&user).unwrap()["file"].clone();
        assert_eq!((&file["colours"], &file["scale"]), (&json!({ "weapon": "#112233" }), &json!(0.8)));
        assert_eq!(all(&user), ["Night flight", "before"]);
        put_on(&s, &user, "before").unwrap();
        assert_eq!(s.text("hud.design"), "rails", "the way back");
        let _ = std::fs::remove_dir_all(user);
    }

    #[test]
    fn a_strange_file_changes_nothing() {
        let (s, user) = there("strange");
        let good = now(&s, &user).unwrap();
        let with = |path: &str, v: Json| { let mut j = good.clone(); *j.pointer_mut(path).unwrap() = v; j };
        for bad in [json!({}), with("/kind", json!("other")), with("/settings", json!({ "design": "none such" })), with("/pictures", json!({ "../x": "AAAA" })), with("/pictures", json!({ "x": "AAAA" })), with("/hud", json!({ "colours": { "weapon": "red;" } }))] {
            assert!(take(&s, &user, &bad).is_err(), "{bad}");
        }
        assert!(!folder(&user).exists() && s.text("hud.design") == "ring");
        take(&s, &user, &with("/settings", json!({ "design": "core", "from_the_future": 3 }))).unwrap();
        assert_eq!(s.text("hud.design"), "core");
        s.set("hud", "beep_volume", None, Some(70.into())).unwrap();
        take(&s, &user, &with("/settings", json!({ "design": "ring", "pull_up": false, "notices": false }))).unwrap();
        assert!(s.text("hud.design") == "ring" && s.flag("hud.pull_up") && s.flag("hud.notices") && s.number("hud.beep_volume") == 70.0, "warnings stay yours");
        assert!(now(&s, &user).unwrap()["settings"].get("beep_volume").is_none());
        assert!(name("../x").is_err() && name("a/b").is_err() && name("").is_err());
        assert_eq!(bytes(&crate::helper::base64(b"any thing at all")).unwrap(), b"any thing at all");
        let _ = std::fs::remove_dir_all(user);
    }
}
