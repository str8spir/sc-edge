//! Your logbook: what you flew, where to, how you came down and what it brought, one file for each evening in the
//! folder "logbook" of sc-user. It stays on this PC. Nobody is named in it, not even you.

use crate::news::{Heard, News};
use crate::snapshot::{Quantum, Ship, Snapshot};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// After so long without the game it is another evening.
const APART: f64 = 1800.0;
/// Written at most this often.
const EVERY: f64 = 60.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flown {
    pub name: String,
    /// Seconds in the air or in space, and metres flown, without quantum jumps.
    pub secs: f64,
    pub metres: f64,
    pub fastest: f32,
    /// Touch-downs, and how fast the softest and the hardest came down, in metres a second.
    pub landings: u32,
    pub softest: Option<f32>,
    pub hardest: Option<f32>,
    pub lost: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trip {
    /// Seconds since 1970, and how long it took.
    pub at: f64,
    pub secs: f64,
    pub ship: String,
    pub from: String,
    pub to: String,
    pub metres: f64,
    /// Of the quantum tank, 0 to 1.
    pub fuel: f32,
    /// It ended before it was there.
    pub cut: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Evening {
    pub at: f64,
    pub secs: f64,
    pub ships: BTreeMap<String, Flown>,
    pub trips: Vec<Trip>,
    pub deaths: u32,
    pub contracts: u32,
    pub failed: u32,
    /// aUEC on your account as it began and now.
    pub money: Option<(i64, i64)>,
}

impl Evening {
    fn empty(&self) -> bool {
        self.secs < 60.0 && self.ships.is_empty() && self.trips.is_empty()
    }
}

/// Something worth keeping, for the clips that save themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Arrived,
    Landed,
    Lost,
    Died,
}

pub struct Logbook {
    folder: PathBuf,
    now: Option<Evening>,
    last: f64,
    written: f64,
    /// The craft of the turn before: its class, whether it stood, and the last sinking speeds with their times.
    craft: Option<(String, bool)>,
    sinks: Vec<(f64, f32)>,
    trip: Option<(Trip, f32)>,
    /// Metres it still had to go.
    left: f64,
    /// The same frame is looked at many times over: a death counts as it begins.
    dead: bool,
}

impl Logbook {
    pub fn new(folder: PathBuf) -> Logbook {
        Logbook { folder, now: None, last: 0.0, written: 0.0, craft: None, sinks: Vec::new(), trip: None, left: 0.0, dead: false }
    }

    /// `now` in seconds since 1970. What it saw comes back whether or not it is written down.
    pub fn step(&mut self, now: f64, keep: bool, snap: Option<&Snapshot>, ship: Option<&Ship>, heard: &[Heard]) -> Vec<Moment> {
        let Some(s) = snap else { return Vec::new() };
        let secs = (now - self.last).clamp(0.0, 1.0);
        if self.now.is_none() || now - self.last > APART {
            self.write();
            (self.now, self.craft, self.trip) = (Some(Evening { at: now, ..Evening::default() }), None, None);
        }
        self.last = now;
        let mut seen = Vec::new();
        let e = self.now.as_mut().expect("made above");
        e.secs += secs;
        if let Some(m) = s.money {
            e.money = Some((e.money.map_or(m, |v| v.0), m));
        }
        if s.events.died && !self.dead {
            e.deaths += 1;
            seen.push(Moment::Died);
        }
        self.dead = s.events.died;
        for h in heard.iter().filter(|h| crate::extras::cards::fresh(h, now)) {
            match &h.news {
                News::Done { .. } => e.contracts += 1,
                News::Failed { .. } => e.failed += 1,
                News::Lost { ship, .. } => {
                    e.ships.entry(ship.clone()).or_default().lost += 1;
                    seen.push(Moment::Lost);
                }
                _ => {}
            }
        }
        if let Some(ship) = ship {
            let away = ship.quantum == Quantum::Traveling as i32;
            if !ship.landed || e.ships.contains_key(&ship.class) {
                let f = e.ships.entry(ship.class.clone()).or_default();
                if f.name != ship.name && !ship.name.is_empty() {
                    f.name.clone_from(&ship.name);
                }
                if !ship.landed && !away {
                    f.secs += secs;
                    f.metres += f64::from(ship.speed) * secs;
                    f.fastest = f.fastest.max(ship.speed);
                }
                let was = self.craft.as_ref().filter(|c| c.0 == ship.class).map(|c| c.1);
                if was == Some(false) && ship.landed && !ship.ground {
                    let sank = self.sinks.iter().map(|v| v.1).fold(0.0, f32::max);
                    f.landings += 1;
                    f.softest = Some(f.softest.map_or(sank, |v| v.min(sank)));
                    f.hardest = Some(f.hardest.map_or(sank, |v| v.max(sank)));
                    seen.push(Moment::Landed);
                }
            }
            self.craft = Some((ship.class.clone(), ship.landed));
            self.sinks.retain(|v| now - v.0 < 0.8);
            if !ship.landed {
                self.sinks.push((now, (-ship.climb).max(0.0)));
            }
            let fuel = ship.quantum_fuel.unwrap_or(0.0);
            if away {
                self.left = ship.distance.unwrap_or(self.left);
            }
            match (&mut self.trip, away) {
                (None, true) => {
                    let from = s.places.last().cloned().unwrap_or_default();
                    self.trip = Some((Trip { at: now, ship: ship.class.clone(), from, to: ship.destination.clone(), metres: ship.distance.unwrap_or(0.0), ..Trip::default() }, fuel));
                }
                (Some((trip, _)), true) => {
                    // The first frames may not know the way yet.
                    if trip.to.is_empty() {
                        trip.to.clone_from(&ship.destination);
                    }
                    trip.metres = trip.metres.max(ship.distance.unwrap_or(0.0));
                }
                (Some((trip, before)), false) => {
                    let mut trip = std::mem::take(trip);
                    (trip.secs, trip.fuel) = (now - trip.at, (*before - fuel).max(0.0));
                    self.trip = None;
                    // The last word before it ends can be most of a second old.
                    trip.cut = self.left > (trip.metres * 0.2).max(1e8);
                    if trip.cut {
                        trip.metres -= self.left;
                    }
                    self.left = 0.0;
                    // Shorter ones were a stumble.
                    if trip.secs > 4.0 {
                        if !trip.cut {
                            seen.push(Moment::Arrived);
                        }
                        e.trips.push(trip);
                    }
                }
                (None, false) => {}
            }
        } else {
            (self.craft, self.trip) = (None, None);
        }
        if keep && now - self.written > EVERY {
            self.written = now;
            self.write();
        }
        if !keep {
            // Switched on later, it begins there.
            self.written = f64::MAX;
        } else if self.written == f64::MAX {
            (self.written, self.now) = (now, None);
        }
        seen
    }

    pub fn write(&self) {
        let Some(e) = self.now.as_ref().filter(|e| !e.empty() && self.written != f64::MAX) else { return };
        let _ = std::fs::create_dir_all(&self.folder);
        let to = self.folder.join(format!("{}.json", e.at as u64));
        let part = to.with_extension("part");
        if serde_json::to_vec_pretty(e).is_ok_and(|all| std::fs::write(&part, all).is_ok()) {
            let _ = std::fs::rename(part, to);
        }
    }
}

/// Every evening in the folder, the newest first, for the page.
pub fn read(folder: &Path) -> Json {
    let mut all: Vec<(u64, Evening)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            let path = f.path();
            let id = path.file_stem()?.to_str()?.parse().ok()?;
            Some((id, serde_json::from_slice(&std::fs::read(&path).ok().filter(|_| path.extension().is_some_and(|e| e == "json"))?).ok()?))
        })
        .collect();
    all.sort_by_key(|v| std::cmp::Reverse(v.0));
    let nice = |class: &str, f: &Flown| if f.name.is_empty() { known(class) } else { f.name.clone() };
    all.iter()
        .map(|(id, e)| {
            let ships: Vec<Json> = e.ships.iter().map(|(class, f)| { let mut j = json!(f); j["class"] = json!(class); j["name"] = json!(nice(class, f)); j }).collect();
            let trips: Vec<Json> = e.trips.iter().map(|t| { let mut j = json!(t); j["ship"] = json!(e.ships.get(&t.ship).map_or_else(|| known(&t.ship), |f| nice(&t.ship, f))); j }).collect();
            json!({ "id": id.to_string(), "at": e.at, "secs": e.secs, "ships": ships, "trips": trips, "deaths": e.deaths, "contracts": e.contracts, "failed": e.failed, "money": e.money })
        })
        .collect()
}

/// "DRAK_Cutlass_Black" as a name: "Cutlass Black".
fn known(class: &str) -> String {
    class.split_once('_').map_or(class, |c| c.1).replace('_', " ")
}

/// Takes one evening out, by its number.
pub fn forget(folder: &Path, id: &str) -> Result<(), String> {
    let id: u64 = id.parse().map_err(|_| "no such evening")?;
    std::fs::remove_file(folder.join(format!("{id}.json"))).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-edge-logbook-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn an_evening_with_a_flight_a_jump_and_a_landing() {
        let dir = folder("one");
        let mut l = Logbook::new(dir.clone());
        let snap = Snapshot { money: Some(1000), places: vec!["Stanton".into(), "Port".into()], ..Snapshot::default() };
        let up = Ship { class: "DRAK_Cutter".into(), name: "Cutter".into(), speed: 100.0, quantum_fuel: Some(0.9), ..Ship::default() };
        let away = Ship { quantum: Quantum::Traveling as i32, destination: "Moon".into(), distance: Some(5e7), ..up.clone() };
        let down = Ship { climb: -3.0, speed: 5.0, quantum_fuel: Some(0.7), ..up.clone() };
        let mut t = 1_000_000.0;
        let mut told = Vec::new();
        let mut go = |ship: &Ship, secs: f64, snap: &Snapshot, told: &mut Vec<Moment>| {
            for _ in 0..(secs * 10.0) as usize {
                t += 0.1;
                told.extend(l.step(t, true, Some(snap), Some(ship), &[]));
            }
        };
        go(&up, 70.0, &snap, &mut told);
        go(&away, 30.0, &snap, &mut told);
        go(&down, 10.0, &snap, &mut told);
        go(&Ship { landed: true, climb: 0.0, ..down.clone() }, 2.0, &Snapshot { money: Some(1500), ..snap.clone() }, &mut told);
        assert_eq!(told, [Moment::Arrived, Moment::Landed]);
        l.write();
        let all = read(&dir);
        let e = &all[0];
        assert_eq!((&e["money"], &e["trips"][0]["to"], &e["trips"][0]["from"], &e["ships"][0]["landings"]), (&json!([1000, 1500]), &json!("Moon"), &json!("Port"), &json!(1)));
        assert!((e["ships"][0]["hardest"].as_f64().unwrap() - 3.0).abs() < 0.01 && (e["trips"][0]["fuel"].as_f64().unwrap() - 0.2).abs() < 0.01);
        assert!((e["ships"][0]["secs"].as_f64().unwrap() - 80.0).abs() < 1.0, "a jump is no flying: {}", e["ships"][0]["secs"]);
        forget(&dir, e["id"].as_str().unwrap()).unwrap();
        assert_eq!(read(&dir), json!([]));
        assert!(forget(&dir, "../x").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_jump_cut_short_is_no_arrival() {
        let dir = folder("cut");
        let mut l = Logbook::new(dir.clone());
        let snap = Snapshot::default();
        let at = |left: Option<f64>| Ship { class: "DRAK_Cutter".into(), destination: "Moon".into(), distance: left, quantum: if left.is_some() { Quantum::Traveling as i32 } else { Quantum::Idle as i32 }, ..Ship::default() };
        let mut told = Vec::new();
        for n in 0..900 {
            // Ten seconds of a jump out of forty, then all of one.
            let left = match n { 0..100 => None, 100..200 => Some(4e10 - f64::from(n - 100) * 1e8), 200..400 => None, 400..800 => Some(4e10 - f64::from(n - 400) * 1e8), _ => None };
            told.extend(l.step(9_000.0 + f64::from(n) * 0.1, true, Some(&snap), Some(&at(left)), &[]));
        }
        l.write();
        let trips = &read(&dir)[0]["trips"];
        assert_eq!((told, &trips[0]["cut"], &trips[1]["cut"]), (vec![Moment::Arrived], &json!(true), &json!(false)));
        assert!((trips[0]["metres"].as_f64().unwrap() - 0.99e10).abs() < 1e8 && trips[1]["metres"] == json!(4e10));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_death_counts_once_however_often_it_is_looked_at() {
        let dir = folder("death");
        let mut l = Logbook::new(dir.clone());
        let alive = Snapshot::default();
        let dead = Snapshot { events: crate::snapshot::Events { died: true, ..Default::default() }, ..Snapshot::default() };
        let mut told = Vec::new();
        for n in 0..400 {
            let snap = if (100..125).contains(&n) || (300..310).contains(&n) { &dead } else { &alive };
            told.extend(l.step(9_000.0 + f64::from(n) * 0.2, true, Some(snap), None, &[]));
        }
        l.write();
        assert_eq!((told, &read(&dir)[0]["deaths"]), (vec![Moment::Died; 2], &json!(2)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn switched_off_it_writes_nothing_and_begins_when_switched_on() {
        let dir = folder("off");
        let mut l = Logbook::new(dir.clone());
        let ship = Ship { class: "AEGS_Gladius".into(), speed: 100.0, ..Ship::default() };
        let snap = Snapshot::default();
        for n in 0..2000 {
            l.step(5_000.0 + f64::from(n) * 0.1, false, Some(&snap), Some(&ship), &[]);
        }
        l.write();
        assert_eq!(read(&dir), json!([]));
        for n in 0..1000 {
            l.step(5_200.0 + f64::from(n) * 0.1, true, Some(&snap), Some(&ship), &[]);
        }
        l.write();
        let e = &read(&dir)[0];
        assert!(e["secs"].as_f64().unwrap() < 101.0, "{e}");
        assert_eq!(e["ships"][0]["name"], "Gladius");
        let _ = std::fs::remove_dir_all(dir);
    }
}
