//! The cards: what each has to say, and for how long it stays up.

use super::{alive, far, seen, stands, Card, Curve, Line, Sight, Tone, Wishes};
use crate::known;
use crate::news::{Heard, News};
use crate::snapshot::{Quantum, Ship};
use std::collections::{BTreeMap, VecDeque};

/// The log is read from its start: only what was written just now is news.
pub fn fresh(h: &Heard, now: f64) -> bool {
    h.at > 0.0 && now - h.at < 20.0
}

/// A card that stays for its time, counted only while you live to read it.
#[derive(Default)]
struct Timed {
    card: Option<Card>,
    left: f64,
}

impl Timed {
    fn put(&mut self, card: Card, secs: f64) {
        (self.card, self.left) = (Some(card), secs);
    }
    fn step(&mut self, secs: f64, counts: bool) {
        if counts {
            self.left -= secs;
        }
        if self.left <= 0.0 {
            self.card = None;
        }
    }
}

/// A quarter of a second of the last half minute.
#[derive(Clone, Copy, Debug, Default)]
struct Moment {
    shields: f32,
    body: f32,
    speed: f32,
}

const EVERY: f64 = 0.25;
const KEPT: usize = 120;

struct Gear {
    since: f64,
    place: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub title: String,
    /// Its number in the log, what it says, and whether it is done.
    pub goals: Vec<(String, String, bool)>,
}

#[derive(Default)]
struct Trip {
    class: String,
    /// The quantum tank and the metres as it began.
    from: Option<(f32, f64)>,
    last: f32,
    /// Metres still to go when last told.
    left: f64,
    /// You sat at its controls before it began, and ever since.
    whole: bool,
}

#[derive(Default)]
pub struct Cards {
    was: f64,
    who: Timed,
    thirty: Timed,
    law: Timed,
    injury: Timed,
    trip: Timed,
    /// Who did you wrong lately: when, by the log's clock, their name, and what.
    crimes: Vec<(f64, String, String)>,
    gear: Option<Gear>,
    dead: bool,
    died: Option<f64>,
    /// When a craft of yours was last lost: what its card says of that end stands.
    fell: Option<f64>,
    /// Since when your health is full.
    well: Option<f64>,
    /// The law as last told; nothing is known before the first word.
    ruled: Option<Option<String>>,
    armed: Option<bool>,
    past: VecDeque<Moment>,
    next: f64,
    hurts: Vec<(String, u8, u8)>,
    pub runs: BTreeMap<String, Run>,
    changed: f64,
    going: Trip,
    /// How much of a craft's quantum tank a metre takes, learned from its jumps.
    pub learned: BTreeMap<String, f64>,
    /// A lost craft and who did it, for the logbook and the clips.
    pub lost: Option<String>,
}

fn card(id: &'static str, tone: Tone, over: &str, title: impl Into<String>, lines: Vec<Line>) -> Card {
    Card { id, tone, over: over.to_owned(), title: title.into(), lines, curves: Vec::new() }
}

fn text(s: impl Into<String>) -> Line {
    Line::Text(s.into())
}

fn pair(a: &str, b: impl Into<String>) -> Line {
    Line::Pair(a.to_owned(), b.into())
}

/// A craft by its record name: "ORIG_m50" is "M50".
pub fn craft(class: &str) -> String {
    let rest = class.split_once('_').map_or(class, |c| c.1).replace('_', " ");
    let mut c = rest.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

pub fn ago(secs: f64) -> String {
    match secs {
        s if s < 60.0 => "just now".to_owned(),
        s if s < 3600.0 => format!("{:.0} min ago", (s / 60.0).floor()),
        s => format!("{:.0} h {:02.0} min ago", (s / 3600.0).floor(), (s / 60.0).floor() % 60.0),
    }
}

/// What eases an injury until a bed heals it, after the game's own guide.
fn eases(part: &str, grade: u8) -> &'static str {
    match part {
        "head" | "torso" => "Sterogen (CorticoPen)",
        _ if grade >= 3 => "Roxaphen (OpioPen)",
        _ => "Demexatrine (AdrenaPen)",
    }
}

fn bed(tier: u8) -> &'static str {
    match tier {
        1 => "a hospital",
        2 => "a clinic or a tier 2 ship bed",
        _ => "any medical bed",
    }
}

impl Cards {
    pub fn clear(&mut self) {
        for t in [&mut self.who, &mut self.thirty, &mut self.law, &mut self.injury, &mut self.trip] {
            t.card = None;
        }
        self.gear = None;
        self.changed = f64::MIN;
    }

    pub fn step(&mut self, t: f64, s: &Sight, w: &Wishes) -> Vec<Card> {
        let secs = (t - self.was).clamp(0.0, 0.5);
        self.was = t;
        let lives = alive(s);
        self.moments(t, s);
        self.hear(t, s, w);
        // Death by the game's word, or by your health.
        let dead = lives == Some(false) || s.snap.is_some_and(|n| n.events.died);
        if dead && !self.dead {
            self.die(t, s, None, w);
        }
        self.dead = if lives.is_some() { dead } else { self.dead };
        // Whole again for a while: what was healed is not told of with the next injury.
        self.well = s.snap.and_then(|n| n.health).filter(|h| *h >= 0.995).map(|_| self.well.unwrap_or(t));
        if self.well.is_some_and(|w| t - w > 20.0) {
            self.hurts.clear();
        }
        let counts = lives == Some(true);
        for timed in [&mut self.who, &mut self.thirty, &mut self.law, &mut self.injury, &mut self.trip] {
            timed.step(secs, counts);
        }
        if let Some(n) = s.snap.filter(|n| !n.places.is_empty()) {
            self.rule(n.law.clone(), Some(n.crime), w);
            self.arm(n.armistice, w);
        }
        self.travel(s, w);
        let mut out = Vec::new();
        let mut up = |on: bool, card: Option<Card>| out.extend(card.filter(|_| on));
        up(w.who, self.who.card.clone());
        up(w.thirty, self.thirty.card.clone());
        up(w.injury, self.injury.card.clone());
        up(w.gear, self.gear(t, s, counts));
        up(w.way_home, self.trip.card.clone());
        up(w.law, self.law.card.clone());
        if let Some(ship) = s.ship.filter(|_| s.in_view) {
            up(w.quiet == Some(true) || w.quiet == Some(false) && ship.master == 3, quiet(ship));
            up(w.far == super::Far::Card, visible(ship));
        }
        if s.in_view {
            up(w.cargo == Some(true) || w.cargo == Some(false) && t - self.changed < w.stays.max(15.0), self.sheet());
        }
        out.truncate(4);
        out
    }

    fn hear(&mut self, t: f64, s: &Sight, w: &Wishes) {
        for h in s.heard {
            let new = fresh(h, s.now);
            match &h.news {
                News::Afresh => {
                    self.runs.clear();
                    self.ruled = None;
                    self.armed = None;
                }
                News::Accepted { title, id } => {
                    self.runs.entry(id.clone()).or_default().title.clone_from(title);
                    self.changes(new, t);
                }
                News::Done { id, .. } | News::Failed { id, .. } => {
                    self.runs.remove(id);
                    self.changes(new, t);
                }
                News::Objective { text, id, key } => {
                    let run = self.runs.entry(id.clone()).or_default();
                    match run.goals.iter_mut().find(|g| g.0 == *key && !key.is_empty()) {
                        Some(g) => (g.1, g.2) = (text.clone(), false),
                        None => run.goals.push((key.clone(), text.clone(), false)),
                    }
                    self.changes(new, t);
                }
                News::Reached { id, key, text } => {
                    if let Some(g) = self.runs.get_mut(id).and_then(|r| r.goals.iter_mut().find(|g| g.0 == *key || g.1 == *text)) {
                        g.2 = true;
                    }
                    self.changes(new, t);
                }
                News::Withdrawn { id, key, .. } => {
                    if let Some(r) = self.runs.get_mut(id) {
                        r.goals.retain(|g| g.0 != *key);
                    }
                }
                News::Law(law) => {
                    // The first word after the start is no change.
                    self.ruled.get_or_insert_with(|| law.clone());
                    if new {
                        self.rule(law.clone(), None, w);
                    } else {
                        self.ruled = Some(law.clone());
                    }
                }
                News::Armistice(on) if new => self.arm(*on, w),
                News::Armistice(on) => self.armed = Some(*on),
                News::Injury { grade, part, tier } if new => {
                    self.hurts.retain(|h| h.0 != *part);
                    self.hurts.push((part.clone(), *grade, *tier));
                    self.hurts.sort_by_key(|h| std::cmp::Reverse(h.1));
                    self.injure(w);
                }
                News::Crime { by, what } if new => {
                    self.crimes.push((h.at, by.clone(), what.clone()));
                    let card = &mut self.who;
                    // It can come a moment after the end it explains.
                    if [self.died, self.fell].into_iter().flatten().any(|d| t - d < 15.0) && what.contains("homicide") {
                        let mut c = card.card.take().unwrap_or_else(|| self::card("who", Tone::Bad, "You were killed", "", Vec::new()));
                        c.title = format!("by {by}");
                        c.tone = Tone::Bad;
                        c.lines.retain(|l| !matches!(l, Line::Text(_)));
                        card.put(c, w.stays);
                    }
                }
                News::Lost { ship, by, why, dead: true } if new => self.lose(t, ship, by.as_deref(), why, w),
                News::Killed { by, with, how } if new => {
                    self.die(t, s, by.clone(), w);
                    if let (Some(c), Some(by)) = (&mut self.who.card, by) {
                        c.title = format!("by {by}");
                        c.lines = vec![pair("With", craft(with)), pair("How", how.to_lowercase())];
                    }
                }
                News::Died if new => self.die(t, s, None, w),
                _ => {}
            }
        }
        self.crimes.retain(|c| s.now - c.0 < 180.0);
    }

    fn changes(&mut self, new: bool, t: f64) {
        if new {
            self.changed = t;
        }
    }

    fn die(&mut self, t: f64, s: &Sight, by: Option<String>, w: &Wishes) {
        // Several lines and the game's data tell of the same end.
        if self.died.is_some_and(|d| t - d < 20.0) {
            return;
        }
        self.died = Some(t);
        self.hurts.clear();
        self.injury.card = None;
        let place = s.snap.and_then(|n| n.places.last().cloned()).unwrap_or_default();
        self.gear = Some(Gear { since: t, place });
        // Gone down with your craft: its own card and its last half minute say more.
        if self.fell.is_some_and(|f| t - f < 20.0) {
            return;
        }
        let killer = by.or_else(|| self.crimes.iter().rev().filter(|c| s.now - c.0 < 30.0).find(|c| c.2.contains("homicide") || c.2.contains("harm") || c.2.contains("assault")).map(|c| c.1.clone()));
        let c = match killer {
            Some(k) => card("who", Tone::Bad, "You were killed", format!("by {k}"), Vec::new()),
            None => card("who", Tone::Warn, "You died", "The game names nobody", vec![text("For a death on foot its log says who only after a crime.")]),
        };
        self.who.put(c, w.stays);
        self.look_back(false, w);
    }

    fn lose(&mut self, t: f64, ship: &str, by: Option<&str>, why: &str, w: &Wishes) {
        let name = craft(ship);
        self.lost = Some(name.clone());
        let mut lines = vec![pair("How", if why.is_empty() { "not told" } else { why })];
        for (_, who, what) in self.crimes.iter().rev().take(2) {
            lines.push(pair(what, who.clone()));
        }
        let c = match by {
            Some("yourself") | None if why == "collision" => card("who", Tone::Warn, &format!("Your {name} is lost"), "It hit something", vec![text("The claim is at any landing pad's terminal.")]),
            Some("yourself") => card("who", Tone::Warn, &format!("Your {name} is lost"), "By your own hand", lines),
            None => card("who", Tone::Bad, &format!("Your {name} is lost"), "The game names nobody", lines),
            Some(by) => card("who", Tone::Bad, &format!("Your {name} was destroyed"), format!("by {by}"), lines),
        };
        self.who.put(c, w.stays);
        self.fell = Some(t);
        self.look_back(true, w);
    }

    /// The last half minute as it was.
    fn look_back(&mut self, ship: bool, w: &Wishes) {
        if self.past.len() < 12 {
            return;
        }
        let of = |f: fn(&Moment) -> f32| self.past.iter().map(f).collect::<Vec<f32>>();
        let fast = self.past.iter().map(|m| m.speed).fold(1.0, f32::max);
        let mut curves = vec![Curve { name: if ship { "Hull" } else { "Health" }, points: of(|m| m.body) }];
        if self.past.iter().any(|m| m.shields > 0.0) {
            curves.insert(0, Curve { name: "Shields", points: of(|m| m.shields) });
        }
        if fast > 20.0 {
            curves.push(Curve { name: "Speed", points: self.past.iter().map(|m| m.speed / fast).collect() });
        }
        // When it began to go wrong: the first fall after the last calm.
        let last = self.past.len() as f64 * EVERY;
        let first = self.past.iter().zip(self.past.iter().skip(1)).position(|(a, b)| b.shields < a.shields - 0.02 || b.body < a.body - 0.02);
        let title = first.map_or("Out of nowhere".to_owned(), |n| format!("{:.0} s from the first hit", (last - n as f64 * EVERY).max(1.0)));
        self.thirty.put(Card { curves, ..card("thirty", Tone::Calm, "The last thirty seconds", title, Vec::new()) }, w.stays);
        self.past.clear();
    }

    fn moments(&mut self, t: f64, s: &Sight) {
        if t < self.next || alive(s) != Some(true) {
            return;
        }
        self.next = t + EVERY;
        let body = s.snap.and_then(|n| n.health).unwrap_or(1.0);
        let m = match s.ship {
            Some(v) => Moment { shields: v.shields.unwrap_or(0.0), body: v.health.unwrap_or(body), speed: v.speed },
            None => Moment { body, ..Moment::default() },
        };
        self.past.push_back(m);
        if self.past.len() > KEPT {
            self.past.pop_front();
        }
    }

    fn rule(&mut self, law: Option<String>, crime: Option<u32>, w: &Wishes) {
        let was = self.ruled.replace(law.clone());
        if was.as_ref().is_none_or(|w| *w == law) {
            return;
        }
        let c = match &law {
            Some(name) => card("law", if crime.unwrap_or(0) > 0 { Tone::Warn } else { Tone::Calm }, "Another law from here", name.clone(), vec![match crime {
                Some(n @ 1..) => pair("CrimeStat here", format!("{n}: security is after you")),
                _ => text("Crimes are answered here."),
            }]),
            None => card("law", Tone::Warn, "No law from here", "Ungoverned space", vec![text("Nobody answers for what is done to you.")]),
        };
        self.law.put(c, 9.0_f64.min(w.stays));
    }

    fn arm(&mut self, on: bool, w: &Wishes) {
        if self.armed.replace(on).is_none_or(|was| was == on) {
            return;
        }
        let c = if on { card("law", Tone::Calm, "Armistice zone", "No weapons here", Vec::new()) } else { card("law", Tone::Warn, "Armistice zone left", "Weapons work again", vec![text("Yours, and everybody's.")]) };
        self.law.put(c, 6.0_f64.min(w.stays));
    }

    fn injure(&mut self, w: &Wishes) {
        let worst = self.hurts.iter().map(|h| h.1).max().unwrap_or(0);
        let tier = self.hurts.iter().map(|h| h.2).min().unwrap_or(3);
        let mut lines = Vec::new();
        for (part, grade, _) in self.hurts.iter().take(3) {
            let mut name = part.clone();
            if let Some(f) = name.get_mut(..1) {
                f.make_ascii_uppercase();
            }
            lines.push(pair(&format!("{name}, {}", ["", "minor", "moderate", "severe"][*grade as usize % 4]), format!("ease with {}", eases(part, *grade))));
        }
        lines.push(pair("Healed in", bed(tier)));
        let c = card("injury", if worst >= 3 { Tone::Bad } else { Tone::Warn }, "Injured", format!("Tier {tier} care needed"), lines);
        self.injury.put(c, (w.stays * 2.0).max(30.0));
    }

    fn gear(&mut self, t: f64, s: &Sight, lives: bool) -> Option<Card> {
        let g = self.gear.as_ref()?;
        let here = s.snap.and_then(|n| n.places.last());
        let back = lives && stands(s) && !g.place.is_empty() && here == Some(&g.place) && t - g.since > 60.0;
        if back || t - g.since > 1800.0 {
            self.gear = None;
            return None;
        }
        lives.then(|| {
            let place = if g.place.is_empty() { "Where you died" } else { &g.place };
            card("gear", Tone::Calm, "Your gear", place, vec![pair("Left there", ago(t - g.since)), text("What you wore lies there until it is taken or gone.")])
        })
    }

    fn sheet(&self) -> Option<Card> {
        let open: Vec<&Run> = self.runs.values().filter(|r| r.goals.iter().any(|g| !g.2)).collect();
        let first = open.first()?;
        let mut lines: Vec<Line> = Vec::new();
        for r in &open {
            if open.len() > 1 && !r.title.is_empty() {
                lines.push(text(r.title.clone()));
            }
            // What is open comes before what is done.
            let mut goals: Vec<_> = r.goals.iter().collect();
            goals.sort_by_key(|g| g.2);
            lines.extend(goals.iter().take(if open.len() > 1 { 3 } else { 6 }).map(|g| Line::Todo(g.2, g.1.clone())));
        }
        lines.truncate(8);
        let title = if open.len() > 1 { format!("{} contracts", open.len()) } else if first.title.is_empty() { "Contract".to_owned() } else { first.title.clone() };
        Some(card("cargo", Tone::Calm, "Run sheet", title, lines))
    }

    /// The tank against the way back, once the jump says how far it is.
    fn travel(&mut self, s: &Sight, w: &Wishes) {
        let Some((v, fuel)) = s.ship.and_then(|v| Some((v, v.quantum_fuel?))) else {
            // Out of the seat: what happens to it now is not seen.
            self.going.whole = false;
            return;
        };
        let going = &mut self.going;
        if v.quantum == Quantum::Traveling as i32 {
            going.last = fuel;
            let Some(metres) = v.distance else { return };
            going.left = metres;
            if going.from.is_some() && going.class == v.class {
                return;
            }
            let whole = going.whole && going.class == v.class;
            *going = Trip { class: v.class.clone(), from: Some((fuel, metres)), last: fuel, left: metres, whole };
            // From the middle of a jump nobody knows how long the way back is.
            if !whole {
                return;
            }
            let share = self.learned.get(&v.class).copied().or_else(|| known::of(&v.class).filter(|k| k.range > 1e9).map(|k| 1.0 / k.range));
            if let Some(share) = share {
                let cost = (metres * share) as f32;
                let after = fuel - cost;
                let enough = after >= cost * 1.05;
                let mut lines = vec![Line::Level("Quantum fuel after this jump".into(), after.max(0.0), Some(cost.min(1.0))), pair("This jump takes", format!("{:.0}%", (cost * 100.0).max(1.0)))];
                if !self.learned.contains_key(&v.class) {
                    lines.push(text("Worked out from the drive's range. It learns from this jump."));
                }
                let title = if after <= 0.0 { "The tank may not last" } else if enough { "Enough to get back" } else { "Not enough to get back" };
                self.trip.put(card("home", if enough { Tone::Good } else { Tone::Bad }, "The way back", title, lines), if enough { w.stays.min(12.0) } else { w.stays * 1.5 });
            }
            return;
        }
        let was = std::mem::replace(going, Trip { class: v.class.clone(), whole: true, ..Trip::default() });
        if let Some((had, metres)) = was.from.filter(|_| was.whole && was.class == v.class) {
            let (used, covered) = (f64::from(had - was.last.min(fuel)), metres - was.left);
            // Only one flown to its end teaches anything, and only if it is long enough to show on the gauge.
            if used > 0.004 && metres > 1e9 && covered > metres * 0.9 {
                let share = used / covered;
                self.learned.entry(v.class.clone()).and_modify(|s| *s = *s * 0.5 + share * 0.5).or_insert(share);
            }
        }
    }
}

/// What makes the most noise, and how near they must come once it is off.
fn quiet(v: &Ship) -> Option<Card> {
    let k = known::of(&v.class).filter(|k| k.electric > 0.0)?;
    let now = seen(v)?;
    let mut parts: Vec<(&str, usize, f32)> = [("Shields", 0, k.parts[0]), ("Radar", 1, k.parts[1]), ("Coolers", 2, k.parts[3]), ("Guns", 4, k.parts[5])].into_iter().filter(|p| p.2 > 1.0).collect();
    parts.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut lines: Vec<Line> = parts.iter().map(|(name, n, _)| {
        let mut runs = v.runs;
        let on = std::mem::replace(&mut runs[*n], false);
        let less = seen(&Ship { runs, ..v.clone() }).map_or(0.0, |s| (now.quiet - s.quiet).max(0.0));
        Line::Todo(!on, if on && less >= 100.0 { format!("{name} off: {} less", far(less)) } else if on { format!("{name} off") } else { format!("{name} {} off", if *name == "Radar" { "is" } else { "are" }) })
    }).collect();
    if v.power != Some(false) {
        lines.push(text("All power off: only a ping finds you"));
    }
    Some(card("quiet", if v.master == 3 { Tone::Good } else { Tone::Calm }, "Go quiet", if now.quiet < 50.0 { "Dark".to_owned() } else { format!("Seen from {}", far(now.quiet)) }, lines))
}

fn visible(v: &Ship) -> Option<Card> {
    let now = seen(v)?;
    let [side, front, top] = now.ping.map(far);
    let by = if now.by_heat { "your heat" } else { "your electrics" };
    let over = if now.quiet < 50.0 { "Dark".to_owned() } else { format!("{} by {by}", far(now.quiet)) };
    Some(card("far", Tone::Calm, "You are seen from about", over, vec![pair("Pinged from the front", front), pair("from the side", side), pair("from above", top)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{Events, Place, Snapshot};

    fn wishes() -> Wishes {
        Wishes { who: true, gear: true, law: true, thirty: true, way_home: true, injury: true, cargo: Some(false), quiet: Some(false), stays: 20.0, ..Wishes::default() }
    }

    fn person(health: f32) -> Snapshot {
        Snapshot { in_game: true, health: Some(health), ..Snapshot::default() }
    }

    fn told(news: News) -> [Heard; 1] {
        [Heard { at: 995.0, news }]
    }

    fn sight<'a>(n: &'a Snapshot, heard: &'a [Heard]) -> Sight<'a> {
        Sight { now: 1_000.0, snap: Some(n), heard, in_view: true, on_foot: true, ..Sight::default() }
    }

    fn ids(c: &[Card]) -> Vec<&'static str> {
        c.iter().map(|c| c.id).collect()
    }

    #[test]
    fn a_lost_ship_names_its_killer_and_a_crash_does_not() {
        let (n, w) = (person(1.0), wishes());
        let lost = |by: Option<&str>, why: &str| told(News::Lost { ship: "ORIG_m50".into(), by: by.map(str::to_owned), why: why.into(), dead: true });
        let mut c = Cards::default();
        let got = c.step(0.0, &sight(&n, &lost(Some("Other"), "combat")), &w);
        assert_eq!((ids(&got), got[0].over.as_str(), got[0].title.as_str(), got[0].tone), (vec!["who"], "Your M50 was destroyed", "by Other", Tone::Bad));
        assert_eq!(c.lost.as_deref(), Some("M50"));
        // It stays while you are dead, and then for its time.
        let dead = person(0.0);
        (1..400).for_each(|i| { c.step(f64::from(i) * 0.5, &sight(&dead, &[]), &w); });
        assert!(ids(&c.step(200.0, &sight(&n, &[]), &w)).contains(&"who"));
        (0..60).for_each(|i| { c.step(200.0 + f64::from(i) * 0.5, &sight(&n, &[]), &w); });
        assert!(!ids(&c.step(230.0, &sight(&n, &[]), &w)).contains(&"who"));
        let mut c = Cards::default();
        assert_eq!(c.step(0.0, &sight(&n, &lost(None, "collision")), &w)[0].title, "It hit something");
        // What the log had from before is no news.
        let old = [Heard { at: 10.0, news: News::Lost { ship: "X_y".into(), by: None, why: "combat".into(), dead: true } }];
        assert!(Cards::default().step(0.0, &sight(&n, &old), &w).is_empty());
    }

    #[test]
    fn a_death_on_foot_goes_by_the_crime_and_leaves_your_gear() {
        let w = wishes();
        let at = |health: f32, place: &str| Snapshot { places: vec!["Stanton".into(), place.into()], ..person(health) };
        let (there, dead, home) = (at(1.0, "Bunker"), at(0.0, "Bunker"), at(1.0, "Orison"));
        let mut c = Cards::default();
        (0..100).for_each(|i| { c.step(f64::from(i) * 0.25, &sight(&there, &[]), &w); });
        c.step(25.0, &sight(&dead, &[]), &w);
        // Its notice comes a moment later.
        let got = c.step(26.0, &sight(&dead, &told(News::Crime { by: "Other".into(), what: "homicide".into() })), &w);
        assert_eq!(got.iter().find(|c| c.id == "who").unwrap().title, "by Other");
        let got = c.step(40.0, &sight(&home, &[]), &w);
        assert_eq!(got.iter().find(|c| c.id == "gear").unwrap().title, "Bunker");
        assert_eq!(got.iter().find(|c| c.id == "thirty").unwrap().curves[0].points.len(), 100);
        assert!(!ids(&c.step(200.0, &sight(&there, &[]), &w)).contains(&"gear"), "back there");
    }

    #[test]
    fn a_new_law_is_told_once_and_not_at_the_start() {
        let (mut c, w) = (Cards::default(), wishes());
        let at = |law: Option<&str>, armistice: bool| Snapshot { places: vec!["Stanton".into()], law: law.map(str::to_owned), armistice, crime: 2, ..person(1.0) };
        assert!(c.step(0.0, &sight(&at(Some("Hurston Dynamics"), false), &[]), &w).is_empty());
        let got = c.step(0.1, &sight(&at(None, false), &[]), &w);
        assert_eq!((got[0].title.as_str(), got[0].tone), ("Ungoverned space", Tone::Warn));
        let got = c.step(0.2, &sight(&at(Some("ArcCorp"), false), &[]), &w);
        assert_eq!(got[0].lines, [pair("CrimeStat here", "2: security is after you")]);
        assert_eq!(c.step(0.3, &sight(&at(Some("ArcCorp"), true), &[]), &w)[0].title, "No weapons here");
        (0..40).for_each(|i| { c.step(0.5 + f64::from(i) * 0.5, &sight(&at(Some("ArcCorp"), true), &[]), &w); });
        assert!(c.step(30.0, &sight(&at(Some("ArcCorp"), true), &[]), &w).is_empty());
    }

    #[test]
    fn injuries_come_with_what_helps() {
        let (mut c, w, n) = (Cards::default(), wishes(), person(0.6));
        c.step(0.0, &sight(&n, &told(News::Injury { grade: 1, part: "torso".into(), tier: 3 })), &w);
        let got = c.step(0.1, &sight(&n, &told(News::Injury { grade: 3, part: "left arm".into(), tier: 1 })), &w);
        assert_eq!((got[0].title.as_str(), got[0].tone), ("Tier 1 care needed", Tone::Bad));
        assert_eq!(got[0].lines[0], pair("Left arm, severe", "ease with Roxaphen (OpioPen)"));
        assert_eq!(got[0].lines[2], pair("Healed in", "a hospital"));
    }

    #[test]
    fn the_run_sheet_ticks_off_what_is_done() {
        let (mut c, w, n) = (Cards::default(), wishes(), person(1.0));
        let id = || "m1".to_owned();
        let goal = |key: &str, text: &str| Heard { at: 995.0, news: News::Objective { text: text.into(), id: id(), key: key.into() } };
        let all = [Heard { at: 995.0, news: News::Accepted { title: "Direct haul".into(), id: id() } }, goal("a", "Collect 9 boxes"), goal("b", "Deliver 0/9 boxes"), Heard { at: 995.0, news: News::Reached { text: "Collect 9 boxes".into(), id: id(), key: "a".into() } }, goal("b", "Deliver 3/9 boxes")];
        let got = c.step(0.0, &sight(&n, &all), &w);
        assert_eq!((got[0].title.as_str(), &got[0].lines[..]), ("Direct haul", &[Line::Todo(false, "Deliver 3/9 boxes".into()), Line::Todo(true, "Collect 9 boxes".into())][..]));
        assert!(c.step(60.0, &sight(&n, &[]), &w).is_empty(), "only as it changes");
        assert_eq!(c.step(61.0, &sight(&n, &[]), &Wishes { cargo: Some(true), ..w }).len(), 1);
        c.step(62.0, &sight(&n, &told(News::Done { title: String::new(), id: id() })), &w);
        assert!(c.runs.is_empty());
    }

    #[test]
    fn the_way_back_is_worked_out_and_learned() {
        let (mut c, w, n) = (Cards::default(), wishes(), Snapshot { place: Place::Seat, ..person(1.0) });
        // A Gladius goes 32 Gm on a tank: 20 of them take more than half.
        let go = |fuel: f32, left: Option<f64>| Ship { class: "AEGS_Gladius".into(), quantum_fuel: Some(fuel), distance: left, quantum: if left.is_some() { Quantum::Traveling as i32 } else { Quantum::Idle as i32 }, runs: [true; 5], ..Ship::default() };
        let step = |c: &mut Cards, t: f64, v: Option<&Ship>| c.step(t, &Sight { ship: v, on_foot: false, ..sight(&n, &[]) }, &w);
        step(&mut c, 0.0, Some(&go(0.9, None)));
        let got = step(&mut c, 0.1, Some(&go(0.9, Some(20e9))));
        assert_eq!((got[0].title.as_str(), got[0].tone), ("Not enough to get back", Tone::Bad));
        step(&mut c, 5.0, Some(&go(0.7, Some(10e9))));
        step(&mut c, 9.0, Some(&go(0.5, Some(0.0))));
        step(&mut c, 9.1, Some(&go(0.5, None)));
        let learned = c.learned["AEGS_Gladius"];
        assert!((learned - 0.4 / 20e9).abs() < 1e-13);
        c.clear();
        assert_eq!(step(&mut c, 60.0, Some(&go(0.9, Some(20e9))))[0].title, "Enough to get back");
        // Pulled out after a fifth of the way, it teaches nothing.
        step(&mut c, 62.0, Some(&go(0.7, Some(16e9))));
        step(&mut c, 62.1, Some(&go(0.7, None)));
        assert_eq!(c.learned["AEGS_Gladius"], learned);
        // Out of the seat and back on the way: no new card for the rest of it, and nothing learned.
        step(&mut c, 70.0, Some(&go(0.7, Some(20e9))));
        step(&mut c, 72.0, None);
        c.clear();
        assert!(step(&mut c, 75.0, Some(&go(0.6, Some(9e9)))).is_empty());
        step(&mut c, 78.0, Some(&go(0.2, Some(0.0))));
        step(&mut c, 78.1, Some(&go(0.2, None)));
        assert_eq!(c.learned["AEGS_Gladius"], learned);
    }

    #[test]
    fn every_loss_names_its_own_killer() {
        let (mut c, w) = (Cards::default(), wishes());
        let at = |health: f32| Snapshot { places: vec!["Stanton".into(), "Daymar".into()], ..person(health) };
        let ship = Ship { class: "AEGS_Gladius".into(), health: Some(1.0), shields: Some(1.0), ..Ship::default() };
        let lost = told(News::Lost { ship: "AEGS_Gladius".into(), by: None, why: "combat".into(), dead: true });
        for (from, name) in [(0.0, "Other"), (100.0, "Another")] {
            (0..80).for_each(|i| { c.step(from + f64::from(i) * 0.25, &Sight { ship: Some(&ship), ..sight(&at(1.0), &[]) }, &w); });
            c.step(from + 20.0, &sight(&at(1.0), &lost), &w);
            c.step(from + 20.5, &sight(&at(0.0), &[]), &w);
            let got = c.step(from + 21.0, &sight(&at(0.0), &told(News::Crime { by: name.into(), what: "homicide".into() })), &w);
            let of = |id: &str| got.iter().find(|c| c.id == id).unwrap();
            assert_eq!(of("who").title, format!("by {name}"));
            assert_eq!((of("thirty").curves[0].name, of("thirty").curves[1].name), ("Shields", "Hull"), "the craft's own last half minute");
            assert_eq!(c.step(from + 40.0, &sight(&at(1.0), &[]), &w).iter().find(|c| c.id == "gear").unwrap().title, "Daymar");
        }
    }

    #[test]
    fn what_was_healed_is_not_told_again() {
        let (mut c, w) = (Cards::default(), wishes());
        let hurt = |grade: u8, part: &str, tier: u8| told(News::Injury { grade, part: part.into(), tier });
        c.step(0.0, &sight(&person(0.5), &hurt(3, "torso", 1)), &w);
        for n in 0..60 {
            c.step(1.0 + f64::from(n), &sight(&person(1.0), &[]), &w);
        }
        let got = c.step(62.0, &sight(&person(0.9), &hurt(1, "left arm", 3)), &w);
        assert_eq!((got[0].title.as_str(), got[0].lines.len()), ("Tier 3 care needed", 2));
    }

    #[test]
    fn stealth_says_what_to_switch_off() {
        let (mut c, w, n) = (Cards::default(), wishes(), Snapshot { place: Place::Seat, ..person(1.0) });
        let v = Ship { class: "AEGS_Gladius".into(), runs: [true; 5], master: 3, ..Ship::default() };
        let got = c.step(0.0, &Sight { ship: Some(&v), ..sight(&n, &[]) }, &w);
        assert!(got[0].title.starts_with("Seen from 2") || got[0].title.starts_with("Seen from 1"), "{}", got[0].title);
        assert!(matches!(&got[0].lines[0], Line::Todo(false, s) if s.starts_with("Coolers off: ")), "{:?}", got[0].lines);
        assert!(c.step(0.1, &Sight { ship: Some(&Ship { master: 2, ..v }), ..sight(&n, &[]) }, &w).is_empty());
    }

    #[test]
    fn the_events_alone_tell_of_a_death() {
        let (mut c, w) = (Cards::default(), wishes());
        let n = Snapshot { events: Events { died: true, ..Events::default() }, health: None, ..person(1.0) };
        assert_eq!(ids(&c.step(0.0, &sight(&n, &[]), &w)), ["who"]);
    }
}
