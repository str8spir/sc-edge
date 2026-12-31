//! What the window changes in your own files: my-controls.toml, hud.toml and the icons folder.
//! Each change is checked by the same reader the app uses, so the window never writes a file the app refuses.

use crate::{buttons, draw, look, map};
use serde_json::{json, Value as Json};
use std::path::Path;
use toml_edit::{value, Array, ArrayOfTables, DocumentMut, Item, Table};

pub fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).map(|t| t.trim_start_matches('\u{feff}').to_owned()).unwrap_or_default()
}

/// The notes at the top of a file, kept apart so that taking a row out never takes them along, and the rest.
fn open(file: &Path) -> Result<(String, DocumentMut), String> {
    let text = read(file);
    let top: usize = text.split_inclusive('\n').take_while(|l| l.trim().is_empty() || l.trim_start().starts_with('#')).map(str::len).sum();
    let mut notes = text[..top].to_owned();
    if !notes.is_empty() && !notes.ends_with('\n') {
        notes.push('\n');
    }
    let doc = text[top..].parse().map_err(|e| format!("{}: {e}. Mend the file first.", file.display()))?;
    Ok((notes, doc))
}

/// Written beside and moved over, with the version before kept as .bak.
fn put(file: &Path, text: &str) -> Result<(), String> {
    let why = |e: std::io::Error| format!("{}: {e}", file.display());
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(why)?;
    }
    if file.exists() {
        std::fs::copy(file, file.with_extension("bak")).map_err(why)?;
    }
    let new = file.with_extension("new");
    std::fs::write(&new, text).map_err(why)?;
    std::fs::rename(&new, file).map_err(why)
}

fn built_in(dir: &Path) -> String {
    let t = read(&dir.join("sc-controls.toml"));
    if t.is_empty() { map::OWN.to_owned() } else { t }
}

/// Your rows before the app's, as the app reads them.
pub fn effective(dir: &Path, user: &Path) -> Result<Vec<map::Bind>, String> {
    let mut all = map::read(&read(&user.join("my-controls.toml")))?;
    all.extend(map::read(&built_in(dir))?);
    Ok(all)
}

/// What makes two rows the same button in the same situation.
fn same(a: &Json, b: &Json) -> bool {
    let places = |r: &Json| {
        let mut p: Vec<String> = r["in"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_owned)).collect();
        p.sort();
        p
    };
    let word = |r: &Json, k: &str, o: &str| r[k].as_str().filter(|s| !s.is_empty()).unwrap_or(o).to_owned();
    word(a, "b", "") == word(b, "b", "") && word(a, "how", "") == word(b, "how", "") && word(a, "layer", "main") == word(b, "layer", "main") && places(a) == places(b)
}

fn rows(text: &str) -> Result<(Vec<Json>, Json, Json), String> {
    let t: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
    let j = serde_json::to_value(t).map_err(|e| e.to_string())?;
    Ok((j["bind"].as_array().cloned().unwrap_or_default(), j["timing"].clone(), j["tuning"].clone()))
}

pub fn binds(dir: &Path, user: &Path) -> Result<Json, String> {
    let (own, timing, tuning) = rows(&built_in(dir))?;
    let (mine, my_timing, my_tuning) = rows(&read(&user.join("my-controls.toml")))?;
    let mut out: Vec<Json> = mine
        .iter()
        .map(|m| json!({ "row": m, "mine": true, "was": own.iter().find(|o| same(o, m)) }))
        .collect();
    out.extend(own.iter().filter(|o| !mine.iter().any(|m| same(o, m))).map(|o| json!({ "row": o, "mine": false })));
    let names: Vec<Json> = buttons::NAMES.iter().map(|(k, n)| json!([k, n])).collect();
    Ok(json!({ "binds": out, "buttons": names, "timing": timing, "tuning": tuning, "my_timing": my_timing, "my_tuning": my_tuning }))
}

fn as_table(row: &Json) -> Result<Table, String> {
    let mut t = Table::new();
    for (k, v) in row.as_object().ok_or("no row")? {
        match v {
            Json::String(s) if !s.is_empty() => t[k] = value(s.as_str()),
            Json::Bool(b) => t[k] = value(*b),
            Json::Array(a) if !a.is_empty() => t[k] = value(a.iter().filter_map(Json::as_str).collect::<Array>()),
            _ => {}
        }
    }
    Ok(t)
}

/// `{ "row": {..}, "reset": false }`: your own row for that button and situation is replaced, or taken out.
pub fn set_bind(user: &Path, j: &Json) -> Result<(), String> {
    let file = user.join("my-controls.toml");
    let (notes, mut doc) = open(&file)?;
    let row = &j["row"];
    let (mine, _, _) = rows(&read(&file))?;
    if !doc.contains_key("bind") {
        doc["bind"] = Item::ArrayOfTables(ArrayOfTables::new());
    }
    let list = doc["bind"].as_array_of_tables_mut().ok_or("\"bind\" in my-controls.toml is not a list of rows")?;
    let at = mine.iter().position(|m| same(m, row));
    if j["reset"].as_bool() == Some(true) {
        if let Some(at) = at {
            list.remove(at);
        }
    } else {
        let t = as_table(row)?;
        match at.and_then(|at| list.get_mut(at)) {
            Some(old) => *old = t,
            None => list.push(t),
        }
    }
    if list.is_empty() {
        doc.remove("bind");
    }
    let text = notes + &doc.to_string();
    map::read(&text)?;
    put(&file, &text)
}

/// A wait in [timing] or a feel in [tuning]; `None` goes back to the app's own.
pub fn set_tune(user: &Path, section: &str, key: &str, number: Option<f64>) -> Result<(), String> {
    if !matches!(section, "timing" | "tuning") {
        return Err("no such section".to_owned());
    }
    let file = user.join("my-controls.toml");
    let (notes, mut doc) = open(&file)?;
    let t = doc.entry(section).or_insert_with(|| Item::Table(Table::new())).as_table_mut().ok_or("not a section")?;
    match number {
        Some(n) if n.is_finite() => t[key] = value(n),
        _ => drop(t.remove(key)),
    }
    if t.is_empty() {
        doc.remove(section);
    }
    let text = notes + &doc.to_string();
    map::timing(&text)?;
    map::tuning(&text)?;
    put(&file, &text)
}

pub fn hud(user: &Path) -> Result<Json, String> {
    let t: toml::Table = toml::from_str(&read(&user.join("hud.toml"))).map_err(|e| e.to_string())?;
    let own: Vec<String> = std::fs::read_dir(user.join("icons"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".png").map(str::to_lowercase))
        .filter(|n| plain(n))
        .collect();
    let words: Vec<Json> = draw::WORDS.iter().map(|(w, p)| json!([w, p])).collect();
    Ok(json!({ "file": t, "built_in": draw::ART, "own": own, "words": words, "hidden": crate::hud::HIDDEN, "scale": look::SCALE }))
}

/// `scale`, `hide`, or a `name` under `colours` or `icons`; `null` takes it out.
pub fn set_hud(user: &Path, key: &str, name: Option<&str>, to: &Json) -> Result<(), String> {
    let file = user.join("hud.toml");
    let (notes, mut doc) = open(&file)?;
    let new: Option<Item> = match to {
        Json::Null => None,
        Json::String(s) => Some(value(s.as_str())),
        Json::Number(n) => Some(value(n.as_f64().ok_or("no number")?)),
        Json::Array(a) => Some(value(a.iter().filter_map(Json::as_str).collect::<Array>())),
        _ => return Err("that is not a value".to_owned()),
    };
    match (key, name) {
        ("scale" | "hide", _) => match new {
            Some(v) => doc[key] = v,
            None => drop(doc.remove(key)),
        },
        ("colours" | "icons", Some(name)) if !name.is_empty() && name.len() <= 40 => {
            let t = doc.entry(key).or_insert_with(|| Item::Table(Table::new())).as_table_like_mut().ok_or("not a section")?;
            match new {
                Some(v) => drop(t.insert(name, v)),
                None => drop(t.remove(name)),
            }
        }
        _ => return Err("there is no such setting".to_owned()),
    }
    let text = notes + &doc.to_string();
    look::Look::read(&text)?;
    put(&file, &text)
}

/// A PNG of your own in the icons folder, checked before it is kept.
pub fn add_icon(user: &Path, name: &str, data: &[u8]) -> Result<(), String> {
    if !plain(name) {
        return Err("a name of letters, digits, - and _".to_owned());
    }
    is_picture(data)?;
    let folder = user.join("icons");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(format!("{}.png", name.to_lowercase())), data).map_err(|e| e.to_string())
}

/// A whole PNG, no larger than needed.
pub fn is_picture(data: &[u8]) -> Result<(), String> {
    let mut reader = png::Decoder::new(data).read_info().map_err(|e| format!("not a PNG: {e}"))?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w == 0 || h == 0 || w > 512 || h > 512 {
        return Err("at most 512 by 512".to_owned());
    }
    reader.next_frame(&mut vec![0; reader.output_buffer_size()]).map(drop).map_err(|e| format!("not a whole PNG: {e}"))
}

/// Every file of yours, as it is: the code of what you changed.
pub fn changes(user: &Path) -> Json {
    let mut all = vec![user.join("my-controls.toml"), user.join("hud.toml"), user.join("layout.txt")];
    let mut own: Vec<_> = std::fs::read_dir(user.join("settings")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
    own.sort();
    all.extend(own);
    all.iter()
        .filter_map(|p| {
            let text = read(p);
            // A file of nothing but notes holds no change.
            let changed = text.lines().any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'));
            changed.then(|| json!({ "name": p.strip_prefix(user).unwrap_or(p).to_string_lossy().replace('\\', "/"), "text": text }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_rows_are_written_checked_and_taken_out_again() {
        let dir = std::env::temp_dir().join(format!("sc-edits-{}", std::process::id()));
        let user = dir.join("user");
        look::set_up(&user).unwrap();
        let first = read(&user.join("my-controls.toml"));
        let row = json!({ "b": "circle", "do": "key:t", "t": "mine one", "in": ["foot"] });
        set_bind(&user, &json!({ "row": row })).unwrap();
        set_bind(&user, &json!({ "row": { "b": "circle", "do": "key:y", "t": "other", "in": ["foot"] } })).unwrap();
        let all = effective(&dir, &user).unwrap();
        assert_eq!(all.iter().filter(|b| b.label == "other" || b.label == "mine one").count(), 1);
        assert!(set_bind(&user, &json!({ "row": { "b": "nothing", "do": "key:t" } })).is_err());
        set_tune(&user, "timing", "hold", Some(0.7)).unwrap();
        assert_eq!(map::timing(&read(&user.join("my-controls.toml"))).unwrap().hold, Some(0.7));
        set_tune(&user, "timing", "hold", None).unwrap();
        set_bind(&user, &json!({ "row": row, "reset": true })).unwrap();
        assert_eq!(effective(&dir, &user).unwrap().len(), map::read(map::OWN).unwrap().len());
        assert!(read(&user.join("my-controls.toml")).starts_with(first.lines().next().unwrap()), "your notes stay");

        set_hud(&user, "scale", None, &json!(0.9)).unwrap();
        set_hud(&user, "colours", Some("med"), &json!("#102030")).unwrap();
        set_hud(&user, "icons", Some("pistol"), &json!("mine")).unwrap();
        assert!(set_hud(&user, "colours", Some("med"), &json!("red")).is_err());
        let l = look::Look::load(&user, |e| panic!("{e}")).unwrap();
        assert_eq!((l.scale(), l.colour("med", [0; 3])), (0.9, [16, 32, 48]));
        assert_eq!(changes(&user).as_array().unwrap().len(), 1);

        let icon = std::fs::read(user.join("icons-built-in/med.png")).unwrap();
        add_icon(&user, "Mine", &icon).unwrap();
        assert!(add_icon(&user, "../x", &icon).is_err() && add_icon(&user, "bad", b"nonsense").is_err());
        assert!(hud(&user).unwrap()["own"].as_array().unwrap().iter().any(|n| n == "mine"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
