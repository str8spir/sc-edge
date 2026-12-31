//! Settings shared by every part, and the pages that show them. See parts/CONTRACT.md.
//!
//! A part ships `pages/<id>.toml` (its settings and their defaults), which goes into the program. What you change is saved in
//! `sc-user/settings/<id>.toml`, and nothing else is.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;
use toml::{Table, Value};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Control {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: String,
    pub help: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    pub unit: String,
    pub options: Vec<String>,
    /// What each option does; the page says it for the one that is picked.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hints: BTreeMap<String, String>,
    /// An older sc-edge.toml key that wins over `default`.
    pub base: String,
    pub test: String,
    pub restart: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Section {
    pub title: String,
    pub help: String,
    pub control: Vec<Control>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Grid {
    pub key: String,
    pub title: String,
    pub help: String,
    pub rows: String,
    pub test: String,
    pub control: Vec<Control>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub order: i32,
    pub custom: String,
    pub section: Vec<Section>,
    pub table: Vec<Grid>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub name: String,
    pub row: Option<String>,
}

#[derive(Default)]
struct State {
    pages: Vec<Page>,
    saved: BTreeMap<String, Table>,
    stamps: BTreeMap<String, Option<SystemTime>>,
    base: BTreeMap<String, Value>,
    revision: u64,
    commands: BTreeMap<String, VecDeque<Command>>,
    status: BTreeMap<String, Json>,
    told: BTreeSet<String>,
    folder: PathBuf,
}

#[derive(Clone, Default)]
pub struct Settings(Arc<Mutex<State>>);

fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Whether a value fits its control: the window and a hand-edited file are held to the same.
fn fits(c: &Control, v: &Value) -> bool {
    match c.kind.as_str() {
        "slider" => number(v).is_some_and(|n| n >= c.min.unwrap_or(0.0) && n <= c.max.unwrap_or(100.0)),
        "toggle" => v.is_bool(),
        "choice" => v.as_str().is_some_and(|s| c.options.iter().any(|o| o == s)),
        "colour" => v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())),
        "text" | "key" => v.as_str().is_some_and(|s| s.len() <= 200),
        _ => false,
    }
}

fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64)).filter(|n| n.is_finite())
}

impl State {
    fn control(&self, page: &str, key: &str) -> Option<&Control> {
        let p = self.pages.iter().find(|p| p.id == page)?;
        p.section.iter().flat_map(|s| &s.control).find(|c| c.key == key)
    }

    fn column(&self, page: &str, grid: &str, key: &str) -> Option<&Control> {
        let p = self.pages.iter().find(|p| p.id == page)?;
        p.table.iter().find(|t| t.key == grid)?.control.iter().find(|c| c.key == key)
    }

    fn unchanged(&self, c: &Control) -> Option<Value> {
        self.base.get(&c.base).filter(|v| fits(c, v)).cloned().or_else(|| c.default.clone())
    }

    fn file(&self, page: &str) -> PathBuf {
        self.folder.join(format!("{page}.toml"))
    }

    fn write(&mut self, page: &str) -> Result<(), String> {
        let file = self.file(page);
        let t = self.saved.get(page).cloned().unwrap_or_default();
        let text = toml::to_string_pretty(&t).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        // Written beside and moved over, so that a cut-off write never leaves half a file.
        let new = file.with_extension("new");
        std::fs::write(&new, format!("# Only what you changed. Delete a line to get the default back.\n{text}")).map_err(|e| e.to_string())?;
        std::fs::rename(&new, &file).map_err(|e| e.to_string())?;
        self.stamps.insert(page.to_owned(), modified(&file));
        self.revision += 1;
        Ok(())
    }
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Settings {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Reads the pages, each with the name of its file, and the saved values in `saved`. A broken page is told and
    /// left out.
    pub fn open(pages: &[(String, String)], saved: &Path, mut say: impl FnMut(String)) -> Self {
        let mut all = Vec::new();
        for (name, text) in pages {
            let read = toml::from_str::<Page>(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string());
            match read {
                // Two files with one id make one page, so that each part can bring its own.
                Ok(p) if plain(&p.id) => match all.iter_mut().find(|a: &&mut Page| a.id == p.id) {
                    Some(a) => {
                        a.section.extend(p.section);
                        a.table.extend(p.table);
                        if a.custom.is_empty() {
                            a.custom = p.custom;
                        }
                    }
                    None => all.push(p),
                },
                Ok(_) => say(format!("{name}.toml: the page has no usable id")),
                Err(e) => say(format!("{name}.toml: {e}")),
            }
        }
        all.sort_by(|a, b| (a.order, &a.id).cmp(&(b.order, &b.id)));
        let s = Settings::default();
        {
            let mut st = s.lock();
            (st.pages, st.folder) = (all, saved.to_owned());
        }
        s.refresh(say);
        s
    }

    /// Takes up files changed on disk.
    pub fn refresh(&self, mut say: impl FnMut(String)) {
        let mut st = self.lock();
        let ids: Vec<String> = st.pages.iter().map(|p| p.id.clone()).collect();
        for id in ids {
            let file = st.file(&id);
            let stamp = modified(&file);
            if st.stamps.get(&id) == Some(&stamp) {
                continue;
            }
            st.stamps.insert(id.clone(), stamp);
            let table = match std::fs::read_to_string(&file) {
                Ok(t) => match t.trim_start_matches('\u{feff}').parse::<Table>() {
                    Ok(t) => t,
                    Err(e) => {
                        say(format!("{}: {e}", file.display()));
                        continue;
                    }
                },
                Err(_) => Table::new(),
            };
            st.saved.insert(id, table);
            st.revision += 1;
        }
    }

    /// Older values from sc-edge.toml, by the name a control's `base` uses.
    pub fn set_base(&self, name: &str, value: impl Into<Value>) {
        let mut st = self.lock();
        st.base.insert(name.to_owned(), value.into());
        st.revision += 1;
    }

    pub fn revision(&self) -> u64 {
        self.lock().revision
    }

    pub fn value(&self, id: &str) -> Option<Value> {
        let mut st = self.lock();
        let found = id.split_once('.').and_then(|(page, key)| {
            let c = st.control(page, key)?;
            st.saved.get(page).and_then(|t| t.get(key)).filter(|v| fits(c, v)).cloned().or_else(|| st.unchanged(c))
        });
        if found.is_none() && st.told.insert(id.to_owned()) {
            eprintln!("There is no setting \"{id}\"");
        }
        found
    }

    pub fn number(&self, id: &str) -> f64 {
        self.value(id).as_ref().and_then(number).unwrap_or(0.0)
    }

    pub fn flag(&self, id: &str) -> bool {
        self.value(id).and_then(|v| v.as_bool()).unwrap_or(false)
    }

    pub fn text(&self, id: &str) -> String {
        self.value(id).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
    }

    /// A table's value: the row's own, else the column's default. `grid` is "page.table".
    pub fn row(&self, grid: &str, row: &str, key: &str) -> Option<Value> {
        let st = self.lock();
        let (page, grid) = grid.split_once('.')?;
        let c = st.column(page, grid, key)?;
        let own = st.saved.get(page).and_then(|t| t.get(grid)).and_then(|g| g.get(row)).and_then(|r| r.get(key));
        own.filter(|v| fits(c, v)).cloned().or_else(|| c.default.clone())
    }

    pub fn row_number(&self, grid: &str, row: &str, key: &str) -> f64 {
        self.row(grid, row, key).as_ref().and_then(number).unwrap_or(0.0)
    }

    pub fn row_flag(&self, grid: &str, row: &str, key: &str) -> bool {
        self.row(grid, row, key).and_then(|v| v.as_bool()).unwrap_or(false)
    }

    pub fn row_text(&self, grid: &str, row: &str, key: &str) -> String {
        self.row(grid, row, key).and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
    }

    pub fn known(&self, page: &str, key: &str) -> bool {
        self.lock().control(page, key).is_some()
    }

    /// Whether you changed it from what it is by itself.
    pub fn changed(&self, page: &str, key: &str) -> bool {
        self.lock().saved.get(page).is_some_and(|t| t.contains_key(key))
    }

    /// Whether `set` would take it.
    pub fn suits(&self, page: &str, key: &str, value: &Value) -> bool {
        self.lock().control(page, key).is_some_and(|c| fits(c, value))
    }

    /// Saves a change, or with `None` goes back to the default. `row` names a table and its row.
    pub fn set(&self, page: &str, key: &str, row: Option<(&str, &str)>, value: Option<Value>) -> Result<(), String> {
        let mut st = self.lock();
        let c = match row {
            None => st.control(page, key),
            Some((grid, _)) => st.column(page, grid, key),
        };
        let c = c.cloned().ok_or_else(|| format!("there is no setting {page}.{key}"))?;
        if value.as_ref().is_some_and(|v| !fits(&c, v)) {
            return Err(format!("{page}.{key} cannot be that"));
        }
        if row.is_some_and(|(_, r)| r.is_empty() || r.len() > 120) {
            return Err("no such row".to_owned());
        }
        let top = st.saved.entry(page.to_owned()).or_default();
        match row {
            None => match value {
                Some(v) => drop(top.insert(key.to_owned(), v)),
                None => drop(top.remove(key)),
            },
            Some((grid, id)) => {
                let sub = |t: &mut Table, k: &str| {
                    let v = t.entry(k.to_owned()).or_insert_with(|| Value::Table(Table::new()));
                    if !v.is_table() {
                        *v = Value::Table(Table::new());
                    }
                };
                sub(top, grid);
                let g = top[grid].as_table_mut().expect("just made");
                sub(g, id);
                let r = g[id].as_table_mut().expect("just made");
                match value {
                    Some(v) => drop(r.insert(key.to_owned(), v)),
                    None => drop(r.remove(key)),
                }
                if r.is_empty() {
                    g.remove(id);
                }
                if g.is_empty() {
                    top.remove(grid);
                }
            }
        }
        st.write(page)
    }

    /// A part saving a value itself, such as a learnt profile: the same file the window writes.
    pub fn set_row(&self, grid: &str, row: &str, key: &str, value: impl Into<Value>) -> Result<(), String> {
        let (page, grid) = grid.split_once('.').ok_or("\"page.table\" is wanted")?;
        self.set(page, key, Some((grid, row)), Some(value.into()))
    }

    /// Takes only the commands `mine` says are yours; the rest wait for whoever else reads this page.
    pub fn take(&self, page: &str, mine: impl Fn(&str) -> bool) -> Vec<Command> {
        let mut st = self.lock();
        let Some(q) = st.commands.get_mut(page) else { return Vec::new() };
        let (taken, left): (Vec<_>, Vec<_>) = q.drain(..).partition(|c| mine(&c.name));
        q.extend(left);
        taken
    }

    /// A button pressed in the window, for the part whose page it is.
    pub fn push(&self, page: &str, name: &str, row: Option<String>) {
        let mut st = self.lock();
        let q = st.commands.entry(page.to_owned()).or_default();
        if q.len() < 32 {
            q.push_back(Command { name: name.to_owned(), row });
        }
    }

    pub fn commands(&self, page: &str) -> Vec<Command> {
        self.lock().commands.get_mut(page).map(|q| q.drain(..).collect()).unwrap_or_default()
    }

    /// Adds to the page's status, key by key, so that two parts can share a page.
    pub fn publish(&self, page: &str, status: Json) {
        let mut st = self.lock();
        match (st.status.get_mut(page).and_then(Json::as_object_mut), status) {
            (Some(old), Json::Object(new)) => old.extend(new),
            (_, new) => drop(st.status.insert(page.to_owned(), new)),
        }
    }

    /// Everything the window shows: the pages, each value and whether you changed it, and the parts' status.
    pub fn snapshot(&self) -> Json {
        let st = self.lock();
        let mut values = serde_json::Map::new();
        for p in &st.pages {
            for c in p.section.iter().flat_map(|s| &s.control) {
                let own = st.saved.get(&p.id).and_then(|t| t.get(&c.key)).filter(|v| fits(c, v));
                let value = own.cloned().or_else(|| st.unchanged(c));
                values.insert(format!("{}.{}", p.id, c.key), serde_json::json!({ "value": value, "changed": own.is_some(), "default": st.unchanged(c) }));
            }
        }
        serde_json::json!({ "revision": st.revision, "pages": st.pages, "values": values, "saved": st.saved, "status": st.status })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
id = "haptics"
title = "Haptics"
[[section]]
title = "Strength"
[[section.control]]
key = "triggers"
type = "slider"
default = 100
min = 0
max = 200
base = "triggers"
[[table]]
key = "weapon"
rows = "weapons"
[[table.control]]
key = "strength"
type = "slider"
default = 100
max = 200
"#;

    #[test]
    fn only_changes_are_saved_and_they_come_back() {
        let dir = std::env::temp_dir().join(format!("sc-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pages = [("haptics".to_owned(), PAGE.to_owned())];
        let open = || Settings::open(&pages, &dir.join("saved"), |e| panic!("{e}"));
        let s = open();
        assert_eq!(s.number("haptics.triggers"), 100.0);
        s.set_base("triggers", 80i64);
        assert_eq!(s.number("haptics.triggers"), 80.0);
        s.set("haptics", "triggers", None, Some(Value::Integer(130))).unwrap();
        s.set("haptics", "strength", Some(("weapon", "behr_rifle \"1\".x")), Some(Value::Integer(60))).unwrap();
        assert!(s.set("haptics", "triggers", None, Some(Value::Integer(900))).is_err());
        assert!(s.set("haptics", "nothing", None, None).is_err());
        let again = open();
        assert_eq!(again.number("haptics.triggers"), 130.0);
        assert_eq!(again.row_number("haptics.weapon", "behr_rifle \"1\".x", "strength"), 60.0);
        assert_eq!(again.row_number("haptics.weapon", "other", "strength"), 100.0);
        again.set_row("haptics.weapon", "other", "strength", 40i64).unwrap();
        assert_eq!(open().row_number("haptics.weapon", "other", "strength"), 40.0);
        again.set("haptics", "strength", Some(("weapon", "other")), None).unwrap();
        for name in ["Rifle", "learn_start"] {
            again.push("haptics", name, None);
        }
        assert_eq!(again.take("haptics", |n| n == "Rifle").len(), 1);
        assert_eq!(again.commands("haptics")[0].name, "learn_start");
        again.set("haptics", "triggers", None, None).unwrap();
        again.set("haptics", "strength", Some(("weapon", "behr_rifle \"1\".x")), None).unwrap();
        let text = std::fs::read_to_string(dir.join("saved/haptics.toml")).unwrap();
        assert_eq!(text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).count(), 0, "{text}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
