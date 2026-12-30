//! What can be said, and which key each phrase stands for. The list is voice-commands.toml.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub id: String,
    /// The words that mean it, lower case.
    pub say: Vec<String>,
    /// As in sc-controls.toml: "key:n", "longkey:b", "screen:f1".
    #[serde(rename = "do")]
    pub act: String,
    /// The game's action, so that your own binding of it is followed.
    #[serde(default)]
    pub game: String,
    #[serde(rename = "in")]
    pub places: Vec<String>,
    pub t: String,
}

#[derive(Deserialize)]
struct File {
    command: Vec<Command>,
}

pub const BUILT_IN: &str = include_str!("voice-commands.toml");

pub fn read(text: &str) -> Result<Vec<Command>, String> {
    let all = toml::from_str::<File>(text).map_err(|e| e.to_string())?.command;
    for c in &all {
        if c.say.is_empty() || c.places.is_empty() {
            return Err(format!("command {}: it needs a phrase and a place", c.id));
        }
        // Only keys and screens: no pad, mouse or layers by voice.
        if !["key:", "longkey:", "tapkey:", "screen:"].iter().any(|p| c.act.starts_with(p)) {
            return Err(format!("command {}: \"{}\" is not a key", c.id, c.act));
        }
    }
    Ok(all)
}

/// Your own phrase, when you set one, takes the place of the built-in ones.
pub fn with_phrase(c: &Command, yours: Option<&String>) -> Command {
    let mut c = c.clone();
    if let Some(p) = yours.map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()) {
        c.say = vec![p];
    }
    c
}
