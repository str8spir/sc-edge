//! The settings pages against the code that reads them: a name spelled differently on one side is a switch
//! that does nothing, and nobody is told. The code is read as text, as the names are plain words in it.
use sc_edge::settings::{Control, Page};
use std::collections::BTreeSet;
use std::path::Path;

/// Every page, those of one id (a part adding to another's page) one after the other.
fn pages() -> Vec<Page> {
    let mut all: Vec<Page> = std::fs::read_dir("pages")
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .map(|p| toml::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
        .collect();
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all
}

/// All of the app's own code, without its tests.
fn code() -> String {
    fn add(dir: &Path, to: &mut String) {
        for p in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() {
                add(&p, to);
            } else if p.extension().is_some_and(|x| x == "rs" || x == "js") {
                let text = std::fs::read_to_string(&p).unwrap();
                *to += text.split("#[cfg(test)]").next().unwrap();
            }
        }
    }
    let mut all = String::new();
    add(Path::new("src"), &mut all);
    // How the window itself looks is its own business.
    add(Path::new("ui"), &mut all);
    all
}

/// Every setting there is: "page.key", with a table's name for "page.table" too.
fn settings() -> Vec<(String, Control)> {
    pages().iter().flat_map(|p| p.section.iter().flat_map(|s| &s.control).map(|c| (format!("{}.{}", p.id, c.key), c.clone())).collect::<Vec<_>>()).collect()
}

#[test]
fn every_setting_the_app_reads_is_on_a_page() {
    let (code, all) = (code(), pages());
    let mut known: BTreeSet<String> = settings().into_iter().map(|s| s.0).collect();
    known.extend(all.iter().flat_map(|p| p.table.iter().map(|t| format!("{}.{}", p.id, t.key)).collect::<Vec<_>>()));
    let name = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c == '-');
    let mut read = 0;
    for word in code.split('"') {
        let Some((page, key)) = word.split_once('.') else { continue };
        // "hud.toml", "hud.js" and "voice.bin" are files.
        if !name(key) || ["toml", "js", "bin", "html", "css"].contains(&key) || !all.iter().any(|p| p.id == page) {
            continue;
        }
        read += 1;
        assert!(known.contains(word), "{word} is read, and no page has it");
    }
    assert!(read > 25, "only {read} found: are they read another way now?");
}

#[test]
fn every_control_does_something() {
    let code = code();
    let quoted = |s: &str| code.contains(&format!("\"{s}\""));
    let mut idle = Vec::new();
    for (id, c) in settings() {
        let done = match c.kind.as_str() {
            // A button's name comes as a command.
            "button" => code.contains(&format!("\"{}\" =>", c.key)) || code.contains(&format!("== \"{}\"", c.key)),
            // By its full name, or in the list of strengths.
            // The page of ideas is read by the last part of the name alone.
            _ => quoted(&id) || id.starts_with("ideas.") && ["on", "text", "when"].iter().any(|r| code.contains(&format!("{r}(\"{}\")", c.key))) || code.contains(&format!("(\"{}\", &mut", c.key)),
        };
        if !done {
            idle.push(id);
        }
    }
    for p in pages() {
        for t in &p.table {
            assert!(quoted(&format!("{}.{}", p.id, t.key)), "nothing reads the table {}.{}", p.id, t.key);
            idle.extend(t.control.iter().filter(|c| !quoted(&c.key)).map(|c| format!("{}.{}.{}", p.id, t.key, c.key)));
        }
    }
    assert!(idle.is_empty(), "nothing reads {idle:?}");
}

#[test]
fn defaults_fit_and_what_a_control_names_exists() {
    let code = code();
    let tables: Vec<Control> = pages().into_iter().flat_map(|p| p.table).flat_map(|t| t.control).collect();
    for (id, c) in settings().into_iter().chain(tables.into_iter().map(|c| (c.key.clone(), c))) {
        let number = c.default.as_ref().and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)));
        let fits = match c.kind.as_str() {
            "slider" => number.is_some_and(|n| n >= c.min.unwrap_or(0.0) && n <= c.max.unwrap_or(100.0)),
            "toggle" => c.default.as_ref().is_some_and(|v| v.is_bool()),
            "choice" => c.default.as_ref().and_then(|v| v.as_str()).is_some_and(|v| c.options.iter().any(|o| o == v)),
            "text" => c.default.as_ref().is_some_and(|v| v.is_str()),
            "button" => c.default.is_none(),
            _ => false,
        };
        assert!(fits, "{id}: {:?} is no value of its own {}", c.default, c.kind);
        assert!(c.base.is_empty() || code.contains(&format!("(\"{}\", ", c.base)), "{id}: nothing sets its base {}", c.base);
        let idea = id.starts_with("ideas.") && (sc_edge::extras::shows::NAMES.contains(&c.test.as_str()) || sc_edge::tricks::TRIES.contains(&c.test.as_str()));
        let scene = idea || matches!((id.as_str(), c.test.as_str()), ("vr.visor", "visor") | ("vr.gaze", "gaze")) || c.test == "feet" || sc_edge::demo::SCENES.iter().any(|s| s.name == c.test);
        assert!(c.test.is_empty() || scene, "{id}: no scene is called {}", c.test);
    }
    for t in pages().iter().flat_map(|p| &p.table) {
        assert!(t.test.is_empty() || code.contains(&format!("\"{}\"", t.test)), "{}: {}", t.key, t.test);
    }
}

#[test]
fn the_huds_choices_are_those_that_can_be_drawn() {
    use sc_edge::draw::{Design, Detail, DESIGNS};
    let all = settings();
    let choices = |id: &str| all.iter().find(|s| s.0 == id).unwrap().1.options.clone();
    assert_eq!(choices("hud.design"), DESIGNS.map(|d| d.0));
    assert!(choices("hud.design").iter().all(|d| DESIGNS.iter().any(|x| x.0 == d && x.1 == Design::named(d))));
    use sc_edge::draw::change::{CHANGES, FINISHES};
    let sorted = |mut v: Vec<String>| { v.sort(); v };
    assert_eq!(sorted(choices("hud.change")), sorted(CHANGES.iter().map(|c| c.0.to_owned()).collect()));
    assert_eq!(sorted(choices("hud.finish")), sorted(FINISHES.iter().map(|c| c.0.to_owned()).collect()));
    let details: Vec<Detail> = choices("hud.detail").iter().map(|d| Detail::named(d)).collect();
    assert!(details.len() == 3 && (1..3).all(|i| !details[..i].contains(&details[i])), "two of the details are the same one");
}

#[test]
fn every_row_of_the_pads_menus_does_something() {
    use sc_edge::menu::{Kind, Menu, Row};
    let code = code();
    let all = sc_edge::direct::COMMANDS.iter().map(|c| c.0.to_owned()).collect();
    for kind in [Kind::Ship, Kind::Options] {
        for Row { label, act, cmd } in (Menu { kind, at: 0, vr: true }).rows(&all) {
            let known = match act.strip_prefix("key:") {
                Some(keys) => keys.split('+').all(|k| sc_edge::map::key(k).is_some()),
                None => act == "step:down" || act == "none" && !cmd.is_empty() || code.contains(&format!("\"{act}\" =>")) || code.contains(&format!("\"{act}\" | ")) || code.contains(&format!("| \"{act}\"")),
            };
            assert!(known, "\"{label}\" asks for {act}, which nothing knows");
        }
    }
}
