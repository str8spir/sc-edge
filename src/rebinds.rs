//! Your own keys from the game's actionmaps.xml, so that a row follows them. The file is only read.

use crate::map::{self, Act, Bind};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Beside Game.log, where the game keeps what you bound.
pub fn file(game_log: &Path) -> Option<PathBuf> {
    Some(game_log.parent()?.join("user/client/0/Profiles/default/actionmaps.xml"))
}

fn quoted<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let from = line.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = &line[from..];
    Some(&rest[..rest.find('"')?])
}

/// "actionmap/action" to the keyboard input you gave it ("lalt+h"; empty when you unbound it).
pub fn read(xml: &str) -> HashMap<String, String> {
    let mut all = HashMap::new();
    let (mut group, mut action) = (String::new(), String::new());
    for piece in xml.split('<') {
        if piece.starts_with("actionmap ") {
            group = quoted(piece, "name").unwrap_or("").to_owned();
        } else if piece.starts_with("action ") {
            action = quoted(piece, "name").unwrap_or("").to_owned();
        } else if piece.starts_with("rebind ") {
            if let Some(key) = quoted(piece, "input").and_then(|i| i.strip_prefix("kb1_")) {
                all.insert(format!("{group}/{action}"), key.trim().to_lowercase());
            }
        }
    }
    all
}

/// The game's name for a key in the app's words.
fn own_name(k: &str) -> String {
    match k {
        "np_add" => "numplus".into(),
        "np_subtract" => "numminus".into(),
        "np_multiply" => "nummul".into(),
        "up" => "uparrow".into(),
        "down" => "downarrow".into(),
        "left" => "leftarrow".into(),
        "right" => "rightarrow".into(),
        "escape" => "esc".into(),
        k => k.strip_prefix("np_").map_or_else(|| k.to_owned(), |n| format!("num{n}")),
    }
}

/// Changes the rows whose action you bound to another key. Says what it changed and what it could not.
pub fn apply(binds: &mut [Bind], yours: &HashMap<String, String>, mut say: impl FnMut(String)) {
    let mut told = Vec::new();
    for b in binds.iter_mut().filter(|b| !b.game.is_empty()) {
        let Some(input) = yours.get(&b.game) else { continue };
        let (Act::Keys(old) | Act::Screen(old) | Act::LongKey(old) | Act::TapKey(old)) = &b.act else { continue };
        let keys: Option<Vec<map::Key>> = input.split('+').map(|k| map::key(&own_name(k))).collect();
        let note = match keys {
            Some(k) if k != *old => {
                b.act = match b.act { Act::Screen(_) => Act::Screen(k), Act::LongKey(_) => Act::LongKey(k), Act::TapKey(_) => Act::TapKey(k), _ => Act::Keys(k) };
                format!("{}: your key {input} is sent.", b.game)
            }
            Some(_) => continue,
            None if input.is_empty() => format!("{}: you have no key on it in the game, so this button does nothing there.", b.game),
            None => format!("{}: the app does not know the key \"{input}\"; the built-in one is sent.", b.game),
        };
        if !told.contains(&note) {
            say(note.clone());
            told.push(note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn your_keys_are_followed() {
        let xml = "<actionmap name=\"player\">\n <action name=\"jump\">\n  <rebind input=\"kb1_np_0\"/>\n </action>\n <action name=\"crouch\"><rebind input=\"kb1_lctrl\"/></action></actionmap><actionmap name=\"spaceship_movement\"><action name=\"v_roll_left\"><rebind input=\"kb1_ \"/></action></actionmap>";
        let yours = read(xml);
        assert_eq!(yours["spaceship_movement/v_roll_left"], "");
        let mut binds = map::read("[[bind]]\nb = \"back-right\"\ndo = \"key:space\"\ngame = \"player/jump\"").unwrap();
        let mut said = Vec::new();
        apply(&mut binds, &yours, |s| said.push(s));
        assert_eq!(binds[0].act, Act::Keys(vec![map::key("num0").unwrap()]));
        assert_eq!(said.len(), 1);
    }
}
