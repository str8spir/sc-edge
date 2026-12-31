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
    /// The game's name for it, for what has no key: then it works only while the game takes commands by name.
    #[serde(default)]
    pub cmd: String,
    /// What switches it on, whatever it was before, and what switches it off.
    #[serde(default)]
    pub on: Option<Way>,
    #[serde(default)]
    pub off: Option<Way>,
    #[serde(rename = "in")]
    pub places: Vec<String>,
    pub t: String,
}

/// One of a switch's two ways.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Way {
    pub say: Vec<String>,
    /// The game's name for just that.
    pub cmd: String,
}

/// What of a command was meant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Want {
    /// The other way round than it is.
    #[default]
    Change,
    On,
    Off,
}

impl Command {
    /// All that can be said for it.
    pub fn phrases(&self) -> impl Iterator<Item = &String> {
        self.say.iter().chain([&self.on, &self.off].into_iter().flatten().flat_map(|w| &w.say))
    }

    /// What these words mean, if they are for it.
    pub fn meant(&self, words: &str) -> Option<Want> {
        let of = |w: &Option<Way>| w.as_ref().is_some_and(|w| w.say.iter().any(|s| s == words));
        if self.say.iter().any(|s| s == words) {
            Some(Want::Change)
        } else if of(&self.on) {
            Some(Want::On)
        } else {
            of(&self.off).then_some(Want::Off)
        }
    }

    /// The way that was asked for.
    pub fn way(&self, want: Want) -> Option<&Way> {
        match want {
            Want::Change => None,
            Want::On => self.on.as_ref(),
            Want::Off => self.off.as_ref(),
        }
    }

    /// It has no key and needs the game to take it by name.
    pub fn nameless(&self) -> bool {
        self.act == "none"
    }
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
        if c.nameless() {
            if c.cmd.is_empty() {
                return Err(format!("command {}: neither a key nor the game's name for it", c.id));
            }
        } else if !["key:", "longkey:", "tapkey:", "screen:"].iter().any(|p| c.act.starts_with(p)) {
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
