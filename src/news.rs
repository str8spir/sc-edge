//! What the game writes to Game.log about the world around you: the law, contracts, injuries, a lost ship and its
//! killer, jump points. Only lines about you or that the game shows you anyway; the file is only read.

/// One thing told, by the log's clock.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// Seconds since 1970; 0 when the line had no time.
    pub at: f64,
    pub news: News,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// A new log or a new character: what was known no longer holds.
    Afresh,
    Armistice(bool),
    /// Comm arrays that work: crimes are seen there.
    Monitored(bool),
    /// Another law from here on; `None` is nobody's.
    Law(Option<String>),
    Accepted { title: String, id: String },
    Done { title: String, id: String },
    Failed { title: String, id: String },
    Objective { text: String, id: String, key: String },
    Reached { text: String, id: String, key: String },
    Withdrawn { text: String, id: String, key: String },
    /// How bad, 1 to 3, where, and the tier of care it takes.
    Injury { grade: u8, part: String, tier: u8 },
    /// Somebody did you wrong: the game names them and what for.
    Crime { by: String, what: String },
    /// A craft was destroyed: yours, or one you sat in.
    Lost { ship: String, by: Option<String>, why: String, dead: bool },
    /// Your body was left behind.
    Died,
    /// Killed on foot, by the older line.
    Killed { by: Option<String>, with: String, how: String },
    /// The jump drive's own words: Idle, Tuning, RequestingJump, Transiting...
    Jump(String),
    /// A jump point near enough, or none any more.
    Tunnel(bool),
    /// The place whose storage was asked for, by the game's own short name.
    At(String),
}

#[derive(Default)]
pub struct Reader {
    /// Your own numbers, by which the lines name you.
    own: Option<String>,
    name: String,
    /// A notice whose words went on over the line's end.
    open: Option<(f64, String)>,
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let rest = &s[s.find(from)? + from.len()..];
    Some(&rest[..rest.find(to)?])
}

/// A notice's words without the game's marks: colours, blanks and values it never filled in.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(['<', '~']) {
        out.push_str(&rest[..i]);
        let end = if rest[i..].starts_with('<') { rest[i..].find('>') } else { rest[i..].find(')') };
        match end {
            Some(n) if n < 80 => rest = &rest[i + n + 1..],
            _ => {
                out.push_str(&rest[i..i + 1]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches([':', ' ', '.']).to_owned()
}

/// Players' names are said as they are; the game's own characters have record names.
fn someone(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("unknown") || name == "0" {
        return None;
    }
    let made = name.contains("PU_") || name.contains("NPC") || name.contains("Pilot_") || name.contains("AIModule") || name.matches('_').count() >= 3;
    Some(if made { "a local, no player".to_owned() } else { name.to_owned() })
}

impl Reader {
    pub fn line(&mut self, line: &str) -> Option<Heard> {
        let at = crate::gamelog::stamp(line).unwrap_or(0.0);
        if let Some((began, mut text)) = self.open.take() {
            // Words that went on over the line's end; a line of its own ends them.
            if line.starts_with("<20") || text.len() > 600 {
                return self.line_of(at, line);
            }
            text.push(' ');
            text.push_str(line);
            if !text.contains("\" [") {
                self.open = Some((began, text));
                return None;
            }
            return self.notice(&text).map(|news| Heard { at: began, news });
        }
        self.line_of(at, line)
    }

    fn line_of(&mut self, at: f64, line: &str) -> Option<Heard> {
        if let Some((_, rest)) = line.split_once("Added notification \"") {
            if !rest.contains("\" [") {
                self.open = Some((at, rest.to_owned()));
                return None;
            }
            return self.notice(rest).map(|news| Heard { at, news });
        }
        self.other(line).map(|news| Heard { at, news })
    }

    fn other(&mut self, line: &str) -> Option<News> {
        if line.contains("<AccountLoginCharacterStatus_Character>") {
            self.own = between(line, "geid ", " ").map(str::to_owned);
            self.name = between(line, " name ", " ").unwrap_or_default().to_owned();
            return None;
        }
        if line.contains("<Vehicle Destroyed>") {
            let me = self.own.as_deref()?;
            let owner = between(line, "(owner ", "]").and_then(|s| s.rsplit('[').next()) == Some(me);
            let driver = between(line, "driver ", "]").and_then(|s| s.rsplit('[').next()) == Some(me);
            if !owner && !driver {
                return None;
            }
            let killer = line.split_once("killer '")?.1;
            let (name, id) = (killer.split('\'').next()?, between(killer, "[", "]").unwrap_or(""));
            // From 1, not flying any more, to 2, gone.
            let dead = between(line, "-> [", "]") == Some("2");
            let by = if id == me { Some("yourself".to_owned()) } else { someone(name) };
            return Some(News::Lost { ship: between(line, "class '", "'").unwrap_or("").to_owned(), by, why: between(line, "reason [", "]").unwrap_or("").to_lowercase(), dead });
        }
        if line.contains("PopulateItemPortForItemRecoveryEntitlement") {
            return Some(News::Died);
        }
        if line.contains("<Actor Death>") && !self.name.is_empty() {
            let (victim, rest) = line.split_once("Actor Death>")?.1.split_once("killed by")?;
            if between(victim, "'", "'") != Some(&self.name) {
                return None;
            }
            let by = between(rest, "'", "'").unwrap_or("");
            let by = if by == self.name { Some("yourself".to_owned()) } else { someone(by) };
            return Some(News::Killed { by, with: between(rest, "using '", "'").unwrap_or("").to_owned(), how: between(rest, "damage type '", "'").unwrap_or("").to_owned() });
        }
        if let Some((_, state)) = line.split_once("<Jump Drive State Changed> Now ") {
            return Some(News::Jump(state.split([' ', '|']).next()?.to_owned()));
        }
        if let Some((_, id)) = line.split_once("<Nearby Jump Point Id Changed> Now ") {
            return Some(News::Tunnel(!id.trim_start().starts_with('0')));
        }
        if line.contains("<RequestLocationInventory>") {
            return between(line, "Location[", "]").filter(|l| !l.is_empty()).map(|l| News::At(l.to_owned()));
        }
        None
    }

    fn notice(&self, rest: &str) -> Option<News> {
        let (text, tail) = rest.split_once("\" [")?;
        let text = plain(text);
        let id = between(tail, "MissionId: [", "]").unwrap_or("").to_owned();
        let key = between(tail, "ObjectiveId: [", "]").unwrap_or("").to_owned();
        let after = |start: &str| text.strip_prefix(start).map(|s| s.trim_start_matches([':', ' ']).to_owned());
        if text.contains("Armistice Zone") {
            return Some(News::Armistice(!text.starts_with("Leaving")));
        }
        if text.contains("Monitored Space") {
            return Some(News::Monitored(!text.starts_with("Exited") && !text.starts_with("Leaving")));
        }
        if let Some(who) = text.strip_prefix("Entered ").and_then(|s| s.strip_suffix(" Jurisdiction")) {
            return Some(News::Law((who != "Ungoverned").then(|| who.to_owned())));
        }
        if let Some(title) = after("Contract Accepted") {
            return Some(News::Accepted { title, id });
        }
        if let Some(title) = after("Contract Complete") {
            return Some(News::Done { title: title.trim_start_matches("d:").trim().to_owned(), id });
        }
        if let Some(title) = after("Contract Failed") {
            return Some(News::Failed { title, id });
        }
        if let Some(text) = after("New Objective") {
            return Some(News::Objective { text, id, key });
        }
        if let Some(text) = after("Objective Complete") {
            return Some(News::Reached { text, id, key });
        }
        if let Some(text) = after("Objective Withdrawn") {
            return Some(News::Withdrawn { text, id, key });
        }
        if let Some((grade, rest)) = text.split_once(" Injury Detected - ") {
            let grade = match grade { "Minor" => 1, "Moderate" => 2, "Severe" => 3, _ => return None };
            let (part, tier) = rest.split_once(" - Tier ")?;
            return Some(News::Injury { grade, part: part.trim().to_lowercase(), tier: tier.chars().next()?.to_digit(10)? as u8 });
        }
        if let Some((by, what)) = text.split_once(" committed ") {
            let what = what.strip_suffix(" against you")?;
            return Some(News::Crime { by: someone(by)?, what: what.to_lowercase() });
        }
        None
    }
}

/// "Stanton2_Orison" is Orison, "RR_CRU_LEO" is Crusader's station: the short names said as a player would.
pub fn place(short: &str) -> String {
    let known = [("RR_CRU_LEO", "Seraphim Station"), ("RR_HUR_LEO", "Everus Harbor"), ("RR_ARC_LEO", "Baijini Point"), ("RR_MIC_LEO", "Port Tressler"), ("GrimHEX", "Grim HEX")];
    if let Some((_, name)) = known.iter().find(|k| k.0.eq_ignore_ascii_case(short)) {
        return (*name).to_owned();
    }
    if let Some(rest) = short.strip_prefix("RR_") {
        if let Some((planet, point)) = rest.split_once('_') {
            let planet = match planet { "P1" | "HUR" => "HUR", "P2" | "CRU" => "CRU", "P3" | "ARC" => "ARC", "P4" | "MIC" => "MIC", p => p };
            return format!("{planet}-{point} rest stop");
        }
    }
    let mut out = String::new();
    let name = short.rsplit('_').next().unwrap_or(short);
    for (n, c) in name.char_indices() {
        // "NewBabbage" is two words.
        if n > 0 && c.is_uppercase() && name[..n].ends_with(|p: char| p.is_lowercase()) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(lines: &[&str]) -> Vec<News> {
        let mut r = Reader::default();
        r.line("<2026-12-28T10:00:00.000Z> [Notice] <AccountLoginCharacterStatus_Character> Character: createdAt 1 - updatedAt 2 - geid 4242 - accountId 7 - name Test_Pilot - state STATE_CURRENT");
        lines.iter().filter_map(|l| r.line(l)).map(|h| h.news).collect()
    }

    fn note(text: &str) -> String {
        format!("<2026-12-28T10:01:00.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"{text}: \" [12] to queue. New queue size: 1, MissionId: [abc-1], ObjectiveId: [obj_2]")
    }

    #[test]
    fn notices_say_what_they_mean() {
        let told = all(&[
            &note("Entered Crusader Industries Jurisdiction"), &note("Entered Ungoverned Jurisdiction"), &note("Exited Monitored Space"), &note("Entering Armistice Zone - Combat Prohibited"),
            &note("Contract Accepted:  <EM4>Direct</EM4> Haul to ~mission(Location) Orison"), &note("New Objective: Deliver 0/9 Cargo Boxes to Orison"), &note("Moderate Injury Detected - Left arm - Tier 2 Treatment Required"),
            &note("Somebody committed Aggravated Assault against you"), &note("Hangar Request Completed"),
        ]);
        assert_eq!(told, [
            News::Law(Some("Crusader Industries".into())), News::Law(None), News::Monitored(false), News::Armistice(true),
            News::Accepted { title: "Direct Haul to Orison".into(), id: "abc-1".into() }, News::Objective { text: "Deliver 0/9 Cargo Boxes to Orison".into(), id: "abc-1".into(), key: "obj_2".into() },
            News::Injury { grade: 2, part: "left arm".into(), tier: 2 }, News::Crime { by: "Somebody".into(), what: "aggravated assault".into() },
        ]);
    }

    #[test]
    fn words_over_two_lines_are_one_notice() {
        let told = all(&["<2026-12-28T10:01:00.000Z> [Notice] <SHUDEvent_OnNotification> Added notification \"Objective Complete: Go to", "the hangar: \" [3] to queue. New queue size: 1, MissionId: [m], ObjectiveId: [o]", &note("Entered Ungoverned Jurisdiction")]);
        assert_eq!(told, [News::Reached { text: "Go to the hangar".into(), id: "m".into(), key: "o".into() }, News::Law(None)]);
        // One that never ends does not swallow what follows.
        assert_eq!(all(&["<2026-12-28T10:01:00.000Z> x Added notification \"Broken", &note("Entered Ungoverned Jurisdiction")]), [News::Law(None)]);
    }

    #[test]
    fn only_your_own_loss_counts_and_its_killer_is_named() {
        let gone = |owner: &str, killer: &str, id: &str| format!("<2026-12-28T10:02:00.000Z> [Notice] <Vehicle Destroyed> Vehicle 'ORIG_m50_99' [99] class 'ORIG_m50' (owner player [{owner}], driver [0]) destroyed: reason [Combat] level [1] -> [2] flags [0] killer '{killer}' [{id}] authority [0]");
        let lost = |by: Option<&str>| News::Lost { ship: "ORIG_m50".into(), by: by.map(str::to_owned), why: "combat".into(), dead: true };
        assert_eq!(all(&[&gone("1", "Other", "2"), &gone("4242", "Other", "2"), &gone("4242", "Test_Pilot", "4242"), &gone("4242", "PU_Human_Enemy_GroundCombat_NPC_1", "3"), &gone("4242", "unknown", "0")]), [
            lost(Some("Other")), lost(Some("yourself")), lost(Some("a local, no player")), lost(None),
        ]);
        let died = "<2026-12-28T10:03:00.000Z> <Actor Death> CActor::Kill: 'Test_Pilot' [4242] in zone 'z' killed by 'Other' [2] using 'gun_01' [Class unknown] with damage type 'Bullet' from direction x";
        assert_eq!(all(&[died, &died.replace("'Test_Pilot'", "'Third'")]), [News::Killed { by: Some("Other".into()), with: "gun_01".into(), how: "Bullet".into() }]);
    }

    #[test]
    fn jump_points_and_places() {
        let told = all(&["<2026-12-28T10:03:00.000Z> <Jump Drive State Changed> Now Tuning | CL1 | x", "<2026-12-28T10:03:00.000Z> <Nearby Jump Point Id Changed> Now 0", "<2026-12-28T10:03:00.000Z> <RequestLocationInventory> Player[x] Location[Stanton4_NewBabbage]"]);
        assert_eq!(told, [News::Jump("Tuning".into()), News::Tunnel(false), News::At("Stanton4_NewBabbage".into())]);
        assert_eq!([place("Stanton4_NewBabbage"), place("RR_CRU_LEO"), place("Nyx_Levski"), place("RR_P2_L4"), place("GrimHEX")], ["New Babbage", "Seraphim Station", "Levski", "CRU-L4 rest stop", "Grim HEX"]);
    }
}
