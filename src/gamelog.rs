//! The item in the right hand, from the lines the game writes to Game.log. The file is only read.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::item::{classify, Kind};

const HAND: &str = "weapon_attach_hand_right";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub kind: Kind,
    pub class: String,
    /// Magazines put into a weapon in hand since the start.
    pub reloads: u32,
    /// The item's own number, and how often the hand has started anew (a new log, a new character).
    pub id: u64,
    pub era: u32,
    /// Which fire mode the app takes it to be in: the game does not say.
    pub mode: u8,
    /// Which opening of the inventory is on screen, counted from 1; 0 when it is closed.
    pub bag: u32,
    /// The helmet on the head, once the log has said.
    pub helmet: Option<bool>,
    /// A medical gun sits in the pistol slot, or is the pistol now in hand.
    pub medgun: bool,
    /// The game is drawn for a headset, and there on its flat screen.
    pub vr: bool,
    pub theater: bool,
}

impl Held {
    pub fn empty() -> Self {
        Held { kind: Kind::Empty, class: String::new(), reloads: 0, id: 0, era: 0, mode: 0, bag: 0, helmet: None, medgun: false, vr: false, theater: false }
    }
}

/// Follows the hand through the lines of one log.
#[derive(Default)]
pub struct Hand {
    /// Class and entity number.
    held: Option<(String, String)>,
    /// The head fitted to each multi-tool, by the tool's entity number.
    heads: HashMap<String, String>,
    /// The item the lines of parts now belong to: a tool's head follows right after the tool.
    parent: Option<String>,
    /// When the item in hand came there, by the log's clock.
    since: f64,
    reloads: u32,
    era: u32,
    bags: u32,
    bag_open: bool,
    helmet: Option<bool>,
    /// The number of the medical gun carried as a pistol.
    medgun: Option<String>,
    vr: bool,
    theater: bool,
}

fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let from = line.find(&format!("{name}["))? + name.len() + 1;
    let rest = &line[from..];
    Some(&rest[..rest.find(']')?])
}

impl Hand {
    pub fn held(&self) -> Held {
        match &self.held {
            None => Held { reloads: self.reloads, era: self.era, bag: self.bag(), helmet: self.helmet, medgun: self.medgun.is_some(), vr: self.vr, theater: self.vr && self.theater, ..Held::empty() },
            Some((class, id)) => Held { kind: classify(class, self.heads.get(id).map(String::as_str)), class: class.clone(), reloads: self.reloads, id: id.parse().unwrap_or(0), era: self.era, mode: 0, bag: self.bag(), helmet: self.helmet, medgun: self.medgun.is_some(), vr: self.vr, theater: self.vr && self.theater },
        }
    }

    fn bag(&self) -> u32 {
        if self.bag_open { self.bags } else { 0 }
    }

    pub fn clear(&mut self) {
        self.held = None;
    }

    pub fn line(&mut self, line: &str) {
        if line.contains("<Request Personal Inventory Data>") {
            // Each request counts: the game also asks by itself, and the app weighs each one.
            self.bags += 1;
            self.bag_open = true;
        } else if line.contains("<Close Inventory Grid>") {
            self.bag_open = false;
        } else if line.contains("<AttachmentReceived>") {
            self.attached(line);
        } else if let Some((_, told)) = line.split_once("[OpenXR] ") {
            // "VR: DISABLED -> ENABLED", "Theater Mode: ENABLED -> DISABLED"
            let on = told.trim_end().ends_with("-> ENABLED");
            if told.starts_with("VR: ") {
                self.vr = on;
            } else if told.starts_with("Theater Mode: ") {
                self.theater = on;
            }
        } else if line.contains("CSCActorControlAdditiveStatePlace::DoPlace]") {
            // Set down in the world: it goes to no slot, so no other line tells of it.
            if self.held.as_ref().is_some_and(|(_, id)| line.contains(&format!("[{id}]"))) {
                self.held = None;
            }
        } else if line.contains("<Add Inventory Management Move>") && field(line, "Type") == Some("Store") {
            // Put away from the hand into a bag: this one has no line of its own in a slot.
            let stored = field(line, "StoredEntity").unwrap_or("");
            if self.held.as_ref().is_some_and(|(_, id)| stored.ends_with(&format!("_{id}"))) {
                self.held = None;
            }
        }
    }

    fn attached(&mut self, line: &str) {
        // "local" is a guess the game makes before the server answers.
        if field(line, "Status") != Some("persistent") {
            return;
        }
        let (Some(what), Some(port)) = (field(line, "Attachment"), field(line, "Port")) else { return };
        let mut parts = what.rsplit(',').map(str::trim);
        let (Some(id), Some(class)) = (parts.next(), parts.next()) else { return };
        let is_held = self.held.as_ref().is_some_and(|(_, held)| held == id);

        if port == "Armor_Helmet" {
            self.helmet = Some(class != "Default");
        } else if port == "helmethook_attach" {
            self.helmet = Some(false);
        }

        if port == "wep_sidearm" {
            self.medgun = class.to_ascii_lowercase().contains("medgun").then(|| id.to_owned());
        } else if port != HAND && self.medgun.as_deref() == Some(id) {
            // It went somewhere else: a bag or the ground.
            self.medgun = None;
        }

        if port == HAND {
            self.parent = Some(id.to_owned());
            self.held = (class != "Default").then(|| (class.to_owned(), id.to_owned()));
            self.since = stamp(line).unwrap_or(0.0);
        } else if port == "magazine_attach" {
            // A magazine listed with the weapon comes at once; one put in later is a reload.
            if self.held.is_some() && stamp(line).is_some_and(|t| t - self.since > 0.6) {
                self.reloads += 1;
            }
        } else if port == "module_attach" {
            if let Some(parent) = &self.parent {
                self.heads.insert(parent.clone(), class.to_owned());
            }
        } else if port == "Body_ItemPort" {
            // The character loads anew, with everything listed again.
            *self = Hand { reloads: self.reloads, era: self.era + 1, bags: self.bags, bag_open: self.bag_open, vr: self.vr, theater: self.theater, ..Hand::default() };
        } else if port.starts_with("wep_") || port.starts_with("utility_attach_") {
            self.parent = Some(id.to_owned());
            if is_held {
                self.held = None;
            }
        } else if is_held {
            self.held = None;
        }
    }
}

/// Seconds since 1970 of a line's `<2026-08-04T14:18:04.083Z>`.
pub(crate) fn stamp(line: &str) -> Option<f64> {
    let s = line.strip_prefix('<')?;
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let seconds: f64 = s.get(17..23)?.parse().ok()?;
    // Days from the civil date.
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    Some((days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60) as f64 + seconds)
}

/// Reads a log as it grows, also over a new start of the game.
pub struct Tail {
    path: PathBuf,
    file: Option<File>,
    pos: u64,
    /// The file's first bytes: another file under the same name begins otherwise.
    head: Vec<u8>,
    rest: Vec<u8>,
    looked: Option<Instant>,
    pub hand: Hand,
    news: crate::news::Reader,
    /// What was told since somebody last took it.
    pub told: Vec<crate::news::Heard>,
    /// How late the newest hand line was read, in seconds.
    pub lag: Option<f64>,
}

impl Tail {
    pub fn new(path: PathBuf) -> Self {
        Tail { path, file: None, pos: 0, head: Vec::new(), rest: Vec::new(), looked: None, hand: Hand::default(), news: Default::default(), told: vec![crate::news::Heard { at: 0.0, news: crate::news::News::Afresh }], lag: None }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn reopen(&mut self) {
        self.looked = Some(Instant::now());
        let Ok(mut new) = File::open(&self.path) else { return };
        let mut head = vec![0; 512];
        let n = new.read(&mut head).unwrap_or(0);
        head.truncate(n);
        let len = new.metadata().map(|m| m.len()).unwrap_or(0);
        let same = self.file.is_some() && len >= self.pos && head.starts_with(&self.head);
        if !same {
            self.pos = 0;
            self.rest.clear();
            self.hand = Hand { era: self.hand.era + 1, ..Hand::default() };
            self.news = Default::default();
            self.told = vec![crate::news::Heard { at: 0.0, news: crate::news::News::Afresh }];
        }
        self.head = head;
        self.file = Some(new);
    }

    /// Takes in what was added. Whether the item in hand may have changed.
    pub fn poll(&mut self) -> bool {
        let before = self.hand.held();
        if self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.reopen();
        }
        let Some(file) = &mut self.file else { return false };
        let first = self.pos == 0;
        if file.seek(SeekFrom::Start(self.pos)).is_err() {
            return false;
        }
        let mut buffer = vec![0; 1 << 18];
        self.lag = None;
        while let Ok(n @ 1..) = file.read(&mut buffer) {
            self.pos += n as u64;
            self.rest.extend_from_slice(&buffer[..n]);
            let Some(end) = self.rest.iter().rposition(|&b| b == b'\n') else { continue };
            let lines: Vec<u8> = self.rest.drain(..=end).collect();
            for line in lines.split(|&b| b == b'\n') {
                let line = String::from_utf8_lossy(line);
                self.hand.line(line.trim_end());
                self.told.extend(self.news.line(line.trim_end()));
                if !first && line.contains(HAND) {
                    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
                    self.lag = stamp(&line).map(|t| now - t);
                }
            }
        }
        self.hand.held() != before
    }
}

/// The Game.log written to last, in the usual places on every drive.
pub fn find() -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for drive in 'C'..='Z' {
        for place in [
            r"Program Files\Roberts Space Industries\StarCitizen",
            r"Roberts Space Industries\StarCitizen",
            r"Games\Roberts Space Industries\StarCitizen",
            r"Games\StarCitizen",
            r"RSI\StarCitizen",
            "StarCitizen",
            r"StarCitizen\StarCitizen",
        ] {
            let Ok(channels) = std::fs::read_dir(format!(r"{drive}:\{place}")) else { continue };
            for channel in channels.flatten() {
                let log = channel.path().join("Game.log");
                // From the open file: the folder's own listing lags behind while the game writes.
                let Ok(when) = File::open(&log).and_then(|f| f.metadata()).and_then(|m| m.modified()) else { continue };
                if best.as_ref().is_none_or(|(t, _)| when > *t) {
                    best = Some((when, log));
                }
            }
        }
    }
    best.map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attach(class: &str, id: u32, port: &str) -> String {
        format!("<2026-08-04T14:28:32.804Z> [Notice] <AttachmentReceived> Player[Pilot] Attachment[{class}_{id}, {class}, {id}] Status[persistent] Port[{port}] Elapsed[1.0]")
    }

    #[test]
    fn what_you_set_down_is_no_longer_in_hand() {
        let mut h = Hand::default();
        h.line(&attach("Drink_bottle_gg_01_a", 1071065256710u64 as u32, "weapon_attach_hand_right"));
        let id = 1071065256710u64 as u32;
        h.line(&format!("<2026-12-29T21:38:29.523Z> [Notice] <[ActorState] Place> [ACTOR STATE][CSCActorControlAdditiveStatePlace::Place] 'Pilot' [1] placing 'Drink_bottle_gg_01_a_{id}' [{id}]"));
        assert_eq!(h.held().class, "Drink_bottle_gg_01_a", "not yet down");
        h.line(&format!("<2026-12-29T21:38:30.201Z> [Notice] <[ActorState] Place> [ACTOR STATE][CSCActorControlAdditiveStatePlace::DoPlace] 'Pilot' [1] placed 'Drink_bottle_gg_01_a_{id}' [{id}] loosely in environment"));
        assert_eq!(h.held().class, Held::empty().class);
    }

    #[test]
    fn the_headset_and_its_theater_are_followed() {
        let mut h = Hand::default();
        h.line("<2026-12-30T22:22:16.560Z> [OpenXR] Using SteamVR/OpenXR : aapvr (Runtime: SteamVR/OpenXR - 2.19.7)");
        assert!(!h.held().vr, "found, not yet on");
        h.line("<2026-12-30T22:22:29.331Z> [OpenXR] VR: DISABLED -> ENABLED");
        assert_eq!((h.held().vr, h.held().theater), (true, false));
        h.line("<2026-12-30T22:22:36.855Z> [OpenXR] Theater Mode: DISABLED -> ENABLED");
        assert!(h.held().theater);
        h.clear();
        h.line(&attach("body_01", 1, "Body_ItemPort"));
        assert!(h.held().vr && h.held().theater, "an empty hand or a new character takes no headset off");
        h.line("<2026-12-30T22:25:40.928Z> [OpenXR] Theater Mode: ENABLED -> DISABLED");
        assert_eq!((h.held().vr, h.held().theater), (true, false));
        h.line("<2026-12-30T22:40:00.000Z> [OpenXR] VR: ENABLED -> DISABLED");
        assert!(!h.held().vr);
    }

    #[test]
    fn a_store_from_the_hand_empties_it() {
        let mut h = Hand::default();
        h.line(&attach("crlf_medgun_01", 7, HAND));
        assert_eq!(h.held().kind, Kind::Medical);
        h.line("<x> <Add Inventory Management Move> New request[1] Player[Pilot] Type[Store] ItemClass[crlf_medgun_01] StoredEntity[crlf_medgun_01_8]");
        assert_eq!(h.held().kind, Kind::Medical, "another item");
        h.line("<x> <Add Inventory Management Move> New request[1] Player[Pilot] Type[Store] ItemClass[crlf_medgun_01] StoredEntity[crlf_medgun_01_7]");
        assert_eq!(h.held().kind, Kind::Empty);
    }

    #[test]
    fn local_guesses_and_broken_lines_change_nothing() {
        let mut h = Hand::default();
        h.line(&attach("klwe_pistol_energy_01", 7, HAND));
        h.line(&attach("Default", 9, HAND).replace("persistent", "local"));
        h.line("<AttachmentReceived> Attachment[ Port[");
        h.line("<AttachmentReceived> Status[persistent] Attachment[x] Port[weapon_attach_hand_right]");
        assert_eq!(h.held().kind, Kind::Pistol);
    }

    #[test]
    fn the_inventory_opens_and_closes() {
        let mut h = Hand::default();
        h.line("<x> <Request Personal Inventory Data> a");
        assert_eq!(h.held().bag, 1);
        h.line("<x> <Close Inventory Grid> a");
        assert_eq!(h.held().bag, 0);
        h.line("<x> <Request Personal Inventory Data> a");
        assert_eq!(h.held().bag, 2);
    }

    #[test]
    fn a_new_character_has_empty_hands() {
        let mut h = Hand::default();
        h.line(&attach("klwe_pistol_energy_01", 7, HAND));
        h.line(&attach("body_01", 1, "Body_ItemPort"));
        assert_eq!(h.held(), Held { era: 1, ..Held::empty() });
    }

    #[test]
    fn stamps() {
        assert_eq!(stamp("<1970-01-02T00:00:01.500Z> x"), Some(86_401.5));
        assert_eq!(stamp("<2026-12-27T00:00:00.000Z> x"), Some(1_798_329_600.0));
        assert_eq!(stamp("no stamp"), None);
    }
}
