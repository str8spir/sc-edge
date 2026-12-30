//! `sc-edge.toml`, next to the program.

use serde::Deserialize;
use std::path::Path;

pub const DEFAULT: &str = r#"# Star Citizen Edge settings. Restart the app after a change.

# From the game: Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase.
# It stays in this file on your PC. The app asks for it at the start if this is empty.
passphrase = ""

# Strengths in percent. 0 turns that part off.
triggers = 100
rumble = 100
light = 100
# All of the above together, and by what it is about: your shots, hits and blasts, the vehicle, warnings.
master = 100
weapons = 100
hits = 100
vehicle = 100
alerts = 100
# Your own feet: steps, jumps and landings. 0 turns them off.
steps = 100
# The tractor beam while it holds something: the click, the triggers' pulse and the hum. 0 turns them off.
tractor = 100
# A ship's engines: by its class and its maker. 0 turns them off.
engine_hum = 100
# What pings while scanning. The game's own button for it is not known to the app.
ping = ["cross"]

# Read Game.log to know what is in your hand. With false, on-foot triggers stay loose.
held_item = true
# "auto" looks in the usual folders. Or a path in single quotes: 'D:\Games\StarCitizen\LIVE\Game.log'
game_log = "auto"

# The HUD strip on screen: "bottom", "top" or "off". It needs the game in a window or borderless.
display = "bottom"

# THE BUTTONS. What each one does is in sc-controls.toml, beside this file.
# false: the app sends the game nothing.
controls = true
# Keys and mouse go out only while Star Citizen's window is in front.
only_in_game = true
# Hide the real Edge from other programs while the app runs (HidHide), so no press counts twice.
hide_pad = true
# Test mode: the key that freezes the picture and opens a box to type a note. Same names as below.
note_key = "delete"
# Shows or hides the chat window in test mode.
chat_key = "ctrl+alt+k"
# Lets you drag the boxes with the mouse and resize them with its wheel; press again to lock them.
layout_key = "ctrl+alt+e"
# Keyboard keys that hide and show the HUD strip: ctrl, alt, shift and one of a-z, 0-9, f1-f12,
# scrolllock, pause, insert, delete, home, end. "" for none.
hud_key = "ctrl+alt+h"
# The touchpad moves the mouse; how far, in percent. 0 turns that off.
touchpad = 100

# In the headset, through SteamVR: "auto" or "off". Where it floats, in metres from your head.
vr = "auto"
vr_distance = 1.0
vr_below = 0.42
vr_width = 0.95
# false: the app never writes to the pad (no trigger feels, rumble or light); it only shows the HUD.
pad_effects = true

# The game's D-BOX motion feed: real shots, hits and blasts. See README.md. false: not listened for.
dbox = true
dbox_port = 51666

# Where the game listens. Only change it if you changed it in the game.
address = "127.0.0.1:2942"
"#;

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub passphrase: String,
    pub triggers: u32,
    pub rumble: u32,
    pub light: u32,
    pub engine: u32,
    pub engine_hum: u32,
    /// Older names for it, which do nothing now.
    pub idle_hum: u32,
    pub master: u32,
    pub weapons: u32,
    pub hits: u32,
    pub vehicle: u32,
    pub alerts: u32,
    pub steps: u32,
    pub tractor: u32,
    pub ping: Vec<String>,
    pub held_item: bool,
    pub game_log: String,
    pub display: String,
    pub address: String,
    pub layout: String,
    pub paddles: [String; 4],
    /// No longer used; an older settings file may still hold these two.
    pub hud_open: Vec<String>,
    pub hud_hold_ms: u32,
    pub vr: String,
    pub vr_distance: f32,
    pub vr_below: f32,
    pub vr_width: f32,
    pub pad_effects: bool,
    /// false: the app sends the game nothing; reWASD or the pad does the buttons.
    pub controls: bool,
    /// Keys and mouse go out only while the game's window is in front.
    pub only_in_game: bool,
    /// Hide the real pad from other programs while the app runs (HidHide), so nothing counts twice.
    pub hide_pad: bool,
    /// Keyboard keys that hide and show the strip, such as "ctrl+alt+h". "" for none.
    pub hud_key: String,
    /// Test mode: opens the box for a typed note.
    pub note_key: String,
    pub chat_key: String,
    pub layout_key: String,
    /// The touchpad as a mouse, in percent. 0 turns it off.
    pub touchpad: u32,
    /// Listen for the game's D-BOX feed, and where.
    pub dbox: bool,
    pub dbox_port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            passphrase: String::new(),
            triggers: 100,
            rumble: 100,
            light: 100,
            engine: 100,
            engine_hum: 100,
            idle_hum: 0,
            master: 100,
            weapons: 100,
            hits: 100,
            vehicle: 100,
            alerts: 100,
            steps: 100,
            tractor: 100,
            ping: vec!["cross".into()],
            held_item: true,
            game_log: "auto".into(),
            display: "bottom".into(),
            address: "127.0.0.1:2942".into(),
            layout: "auto".into(),
            paddles: ["fn-left", "fn-right", "back-left", "back-right"].map(String::from),
            hud_open: ["fn-left", "fn-right", "l1", "create", "options"].map(String::from).to_vec(),
            hud_hold_ms: 400,
            vr: "auto".into(),
            vr_distance: 1.0,
            vr_below: 0.42,
            vr_width: 0.95,
            pad_effects: true,
            controls: true,
            only_in_game: true,
            hide_pad: true,
            note_key: "delete".into(),
            chat_key: "ctrl+alt+k".into(),
            layout_key: "ctrl+alt+e".into(),
            hud_key: "ctrl+alt+h".into(),
            touchpad: 100,
            dbox: true,
            dbox_port: 51666,
        }
    }
}

/// The settings; writes the file if there is none.
pub fn load(path: &Path) -> Result<Config, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(path, DEFAULT).map_err(|e| format!("{} cannot be written: {e}", path.display()))?;
            DEFAULT.to_owned()
        }
        Err(e) => return Err(format!("{} cannot be read: {e}", path.display())),
    };
    // Notepad may put a mark at the start.
    let c: Config = toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{}: {e}", path.display()))?;
    if !["bottom", "top", "top-left", "top-right", "bottom-left", "bottom-right", "off"].contains(&c.display.as_str()) {
        return Err(format!("{}: display cannot be \"{}\"", path.display(), c.display));
    }
    if let Some(name) = c.paddles.iter().chain(&c.hud_open).chain(&c.ping).find(|n| crate::buttons::named(n).is_none()) {
        return Err(format!("{}: there is no button \"{name}\"", path.display()));
    }
    if !c.hud_key.is_empty() && virtual_keys(&c.hud_key).is_none() {
        return Err(format!("{}: hud_key cannot be \"{}\"", path.display(), c.hud_key));
    }
    Ok(c)
}

/// The Windows virtual-key codes of "ctrl+alt+h".
pub fn virtual_keys(names: &str) -> Option<Vec<u16>> {
    names
        .split('+')
        .map(|n| {
            let n = n.trim().to_ascii_lowercase();
            Some(match n.as_str() {
                "ctrl" => 0x11,
                "alt" => 0x12,
                "shift" => 0x10,
                "pause" => 0x13,
                "end" => 0x23,
                "home" => 0x24,
                "insert" => 0x2D,
                "del" | "delete" => 0x2E,
                "scrolllock" => 0x91,
                _ if n.len() == 1 && n.chars().all(|c| c.is_ascii_alphanumeric()) => u16::from(n.to_ascii_uppercase().as_bytes()[0]),
                _ => {
                    let f: u16 = n.strip_prefix('f')?.parse().ok()?;
                    (1..=12).contains(&f).then(|| 0x6F + f)?
                }
            })
        })
        .collect()
}

/// Puts the passphrase into the file and leaves the rest as it is.
pub fn keep_passphrase(path: &Path, passphrase: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let line = format!("passphrase = {}", toml::Value::String(passphrase.to_owned()));
    let mut done = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| if !done && l.trim_start_matches('\u{feff}').trim_start().starts_with("passphrase") { done = true; line.clone() } else { l.to_owned() })
        .collect();
    if !done {
        lines.insert(0, line);
    }
    std::fs::write(path, lines.join("\n") + "\n").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_keys() {
        assert_eq!(virtual_keys("ctrl+alt+h"), Some(vec![0x11, 0x12, 0x48]));
        assert_eq!(virtual_keys("F9"), Some(vec![0x78]));
        assert_eq!(virtual_keys("ctrl+banana"), None);
    }

    #[test]
    fn the_file_it_writes_holds_the_defaults_and_takes_a_passphrase() {
        let dir = std::env::temp_dir().join(format!("sc-edge-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sc-edge.toml");
        let _ = std::fs::remove_file(&path);
        let c = load(&path).unwrap();
        assert_eq!(format!("{c:?}"), format!("{:?}", Config::default()));
        for odd in ["a \"b\" \\c # d", "it's \"\"\" so"] {
            keep_passphrase(&path, odd).unwrap();
            let c = load(&path).unwrap();
            assert_eq!((c.passphrase.as_str(), c.rumble), (odd, 100));
        }
        std::fs::write(&path, "rumbel = 3").unwrap();
        assert!(load(&path).unwrap_err().contains("rumbel"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
