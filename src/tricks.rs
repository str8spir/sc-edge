//! What the HUD and the pad can do beyond showing and pressing, each switched on by itself on the page "Ideas": the
//! HUD of a fight, broken parts, one beat, words that go once you know them, the tank in a minute, shift lights, wind
//! and two reminders. Nothing here ever presses anything: a reminder names the button, the press is yours.

use crate::buttons::{self, Buttons};
use crate::engine::{self, Output};
use crate::extras::cards::fresh;
use crate::fight::{self, Fight};
use crate::hud::{Chip, Panel};
use crate::known;
use crate::knows::Knows;
use crate::news::{Heard, News};
use crate::settings::Settings;
use crate::snapshot::{Quantum, Ship};
use std::path::PathBuf;

const AMBER: [u8; 3] = [255, 178, 56];
const GREEN: [u8; 3] = [80, 255, 150];
/// The commands of the page that are played here and not by the cards.
pub const TRIES: [&str; 9] = ["battle", "broken", "beat", "soon", "shift", "wind", "tunnel", "gear_out", "forget"];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wants {
    pub battle: bool,
    pub broken: bool,
    pub beat: bool,
    /// Words go after so many presses.
    pub learns: Option<u32>,
    pub soon: bool,
    pub shift: bool,
    pub wind: bool,
    pub tunnel: bool,
    pub gear_out: bool,
}

impl Wants {
    pub fn read(s: &Settings) -> Wants {
        let on = |k: &str| s.flag(&format!("ideas.{k}"));
        Wants {
            battle: on("battle"),
            broken: on("broken"),
            beat: on("beat"),
            learns: on("learns").then(|| s.number("ideas.learns_after").clamp(5.0, 200.0) as u32),
            soon: on("soon"),
            shift: on("shift"),
            wind: on("wind"),
            tunnel: on("tunnel"),
            gear_out: on("gear_out"),
        }
    }
}

/// What there is to know this time round.
#[derive(Clone, Copy, Default)]
pub struct Round<'a> {
    /// Seconds since 1970, by which the log's lines are new or old.
    pub now: f64,
    /// The craft you are at the controls of, and whether you look out of it.
    pub ship: Option<&'a Ship>,
    pub steers: bool,
    pub on_foot: bool,
    pub armistice: bool,
    pub missile: bool,
    /// Shots so far, and whether you pull a gun's trigger past its point now.
    pub shots: u32,
    pub fires: bool,
    pub hurt: bool,
    /// A finger rests on the touchpad: every word is back.
    pub finger: bool,
    pub heard: &'a [Heard],
    /// The gear's own button.
    pub gear: Buttons,
    /// Minutes left in each tank.
    pub minutes: [Option<u16>; 2],
}

/// What others do with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Out {
    /// Middle, left, right, more.
    pub broken: [bool; 4],
    /// How far up the speed is, 0 to 1 and above, and whether the air is felt.
    pub shift: Option<f32>,
    pub wind: bool,
    /// Tries, which need no game: a speed for the lights, and how hard it blows.
    pub tries: (Option<f32>, Option<f32>),
    /// A fight that was more than a few shots has just ended.
    pub fought: bool,
}

impl Out {
    /// Puts a try on the pad, over what the game would have.
    pub fn on_pad(&self, t: f64, o: &mut Output) {
        if let Some(v) = self.tries.0 {
            o.lamps = Some(engine::climb(v));
            o.light = Some(if v >= engine::TOP { engine::FAST } else { [0, 80, 255] });
        }
        if let Some(v) = self.tries.1 {
            let blow = v * engine::gust(t * 1.5);
            o.motors = [o.motors[0].max((blow * 130.0) as u8), o.motors[1].max((blow * 55.0) as u8)];
        }
    }
}

pub struct Tricks {
    pub wants: Wants,
    read: u64,
    fight: Fight,
    knows: Knows,
    shots: u32,
    hit: i32,
    /// Since when it is fought.
    since: Option<f64>,
    /// The jump drive's word, and since when a jump point is near.
    drive: String,
    near: Option<f64>,
    /// Since when it flies fast with the gear out.
    out: Option<f64>,
    trying: Option<(String, f64)>,
}

/// So long a try goes on.
const TRY: f64 = 7.0;

/// The tank in a minute, in percent, at the rate of the last minutes. More than half an hour shows no difference.
pub fn soon(level: u8, minutes: Option<u16>) -> Option<u8> {
    let m = minutes.filter(|m| *m <= 30)?;
    Some((f32::from(level) * (1.0 - 1.0 / f32::from(m).max(1.0))).round() as u8)
}

/// Which parts of the HUD stand for something broken: the left one flies, the right one shoots, the middle is the hull.
pub fn broken(ship: &Ship) -> [bool; 4] {
    // 5 and 6 are great trouble; 2 is only switched off.
    let bad = |n: usize| (5..=6).contains(&ship.lamps[n]);
    [ship.health.is_some_and(|h| h < 0.25), bad(0) || bad(2) || bad(4), bad(1), false]
}

/// How near the most it can do a craft flies: in combat its combat speed, in NAV its top speed.
pub fn shift(ship: &Ship) -> Option<f32> {
    let [combat, _, most] = known::of(&ship.class)?.speeds;
    let of = if ship.nav() == Some(true) { most } else { combat };
    (of > 1.0 && !ship.landed && !ship.ground && ship.quantum != Quantum::Traveling as i32).then(|| ship.speed / of)
}

impl Tricks {
    pub fn new(file: PathBuf) -> Tricks {
        Tricks { wants: Wants::default(), read: u64::MAX, fight: Fight::default(), knows: Knows::new(file), shots: 0, hit: 0, since: None, drive: String::new(), near: None, out: None, trying: None }
    }

    /// Adds to the panel what is wished for, and says the rest.
    pub fn step(&mut self, t: f64, settings: &Settings, p: &mut Panel, r: &Round) -> Out {
        if self.read != settings.revision() {
            self.read = settings.revision();
            self.wants = Wants::read(settings);
        }
        for c in settings.take("ideas", |n| TRIES.contains(&n)) {
            if c.name == "forget" { self.knows.forget() } else { self.trying = Some((c.name, t)) }
        }
        let trying = self.trying.take_if(|_| true).filter(|(_, since)| t - since < TRY);
        let at = |name: &str| trying.as_ref().filter(|(n, _)| n == name).map(|(_, since)| t - since);
        let w = self.wants;
        let mut out = Out::default();

        let hit = r.ship.map_or(0, |s| s.lamps[8]);
        let sign = r.missile || r.hurt || r.fires || r.shots > self.shots || hit >= 3 && hit > self.hit;
        (self.shots, self.hit) = (r.shots, hit);
        let on = self.fight.step(t, sign, r.armistice || !r.steers && !r.on_foot);
        if on {
            self.since.get_or_insert(t);
        } else if let Some(since) = self.since.take() {
            // It counts as one for a while after the last shot.
            out.fought = t - since > 15.0;
        }
        if w.battle && on || at("battle").is_some_and(|a| a < 5.0) {
            fight::trim(p);
        }

        let danger = if r.missile { 1.0 } else { f32::from(u8::from(on)) * 0.4 + r.ship.and_then(|s| s.health).map_or(0.0, |h| (0.6 - h).max(0.0)) };
        let danger = at("beat").map_or(danger, |a| if a < 3.0 { 0.0 } else { 1.0 });
        crate::beat::set(w.beat || at("beat").is_some(), danger);
        if at("beat").is_some() {
            p.glow = Some((p.chips.iter().take(4).fold(0, |a, c| a | c.buttons), AMBER));
            p.beat = crate::beat::of(t as f32) < 0.5;
        }

        if let Some(ship) = r.ship.filter(|_| w.broken && r.steers) {
            out.broken = broken(ship);
        }
        if let Some(a) = at("broken") {
            out.broken = [a > 3.5, a < 5.5, (1.5..5.5).contains(&a), false];
        }
        self.knows.step(t, p, w.learns.filter(|_| !r.finger));

        if w.soon && r.steers {
            p.soon = std::array::from_fn(|n| p.tanks[n].and_then(|tank| soon(tank.1, r.minutes[n])));
        }
        if at("soon").is_some() {
            p.soon = p.tanks.map(|tank| tank.map(|t| (f32::from(t.1) * 0.75) as u8));
        }

        out.shift = r.ship.filter(|_| w.shift && r.steers).and_then(shift);
        out.wind = w.wind;
        out.tries = (at("shift").map(|a| (a / 4.5).min(1.05) as f32), at("wind").map(|a| (std::f64::consts::PI * a / TRY).sin().max(0.0) as f32));

        self.tunnel(t, r);
        self.remind(t, p, r, at("tunnel"), at("gear_out"));
        self.trying = trying;
        out
    }

    /// What the log says about jump points.
    fn tunnel(&mut self, t: f64, r: &Round) {
        for h in r.heard {
            match &h.news {
                News::Afresh => (self.near, self.drive) = (None, String::new()),
                News::Tunnel(on) => self.near = on.then(|| self.near.unwrap_or(if fresh(h, r.now) { t } else { f64::MIN })),
                News::Jump(state) => self.drive.clone_from(state),
                _ => {}
            }
        }
    }

    fn remind(&mut self, t: f64, p: &mut Panel, r: &Round, tunnel: Option<f64>, gear: Option<f64>) {
        let r2 = buttons::bit("r2");
        let mut say = |button: Buttons, how: &str, text: &str, colour: [u8; 3], beat: bool| {
            p.pops.push(Chip::new(button, how, text));
            if button != 0 {
                p.glow = Some((p.glow.map_or(0, |g| g.0) | button, colour));
                p.beat = beat;
            }
        };
        let lit = crate::beat::of(t as f32) < 0.5;
        let word = match tunnel {
            Some(a) if a < 2.5 => Some("near"),
            Some(a) if a < 5.5 => Some("Tuning"),
            Some(_) => Some("RequestingJump"),
            None if !self.wants.tunnel || !r.steers => None,
            None => match self.drive.as_str() {
                "Tuning" | "RequestingJump" => Some(self.drive.as_str()),
                // That one is near is told for a while, not for as long as you stay.
                _ => self.near.filter(|since| t - since < 12.0).map(|_| "near"),
            },
        };
        match word {
            Some("near") => say(0, "", "Jump point in reach", GREEN, false),
            // Whether the tuning is done the log does not say: the press is offered all the while.
            Some("Tuning") => say(r2, "", "Jump point: tuning, then press to open", GREEN, lit),
            Some(_) => say(0, "", "The jump point opens", GREEN, false),
            None => {}
        }
        // Fast, off the ground for a while, and the gear hangs out.
        let hangs = |s: &Ship| matches!(s.gear, Some(2 | 3)) && !s.landed && !s.ground && !s.hover && s.speed > 90.0 && s.height.is_none_or(|h| h > 150.0) && s.climb > -5.0;
        let on = self.wants.gear_out && r.steers && r.ship.is_some_and(hangs);
        self.out = if on { Some(self.out.unwrap_or(t)) } else { None };
        if gear.is_some() || self.out.is_some_and(|since| t - since > 3.0) {
            say(r.gear, "", "Gear is still out", AMBER, lit);
        }
    }

    pub fn write(&mut self) {
        self.knows.write();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tricks(wants: Wants) -> Tricks {
        Tricks { wants, ..Tricks::new(std::env::temp_dir().join("sc-edge-no-such-file.txt")) }
    }

    #[test]
    fn a_minute_shows_only_when_it_matters() {
        assert_eq!((soon(80, Some(10)), soon(80, Some(31)), soon(80, None), soon(6, Some(0))), (Some(72), None, None, Some(0)));
    }

    #[test]
    fn what_is_broken_and_where() {
        let mut s = Ship { health: Some(0.6), ..Ship::default() };
        assert_eq!(broken(&s), [false; 4]);
        s.lamps[1] = 6;
        s.lamps[2] = 2;
        assert_eq!(broken(&s), [false, false, true, false], "switched off is not broken");
        s.lamps[4] = 5;
        s.health = Some(0.2);
        assert_eq!(broken(&s), [true, true, true, false]);
    }

    #[test]
    fn the_gear_is_named_after_a_while_and_never_pressed() {
        let mut k = tricks(Wants { gear_out: true, ..Wants::default() });
        let up = buttons::bit("up");
        let s = Ship { gear: Some(3), speed: 150.0, ..Ship::default() };
        let mut go = |t: f64, s: &Ship| {
            let mut p = Panel::default();
            k.remind(t, &mut p, &Round { ship: Some(s), steers: true, gear: up, ..Round::default() }, None, None);
            p
        };
        assert!(go(0.0, &s).pops.is_empty());
        let p = go(3.5, &s);
        assert_eq!((p.pops[0].label.as_str(), p.glow.map(|g| g.0)), ("Gear is still out", Some(up)));
        assert!(go(3.6, &Ship { height: Some(40.0), ..s.clone() }).pops.is_empty(), "near the ground it belongs out");
        assert!(go(3.7, &s).pops.is_empty(), "and it starts anew");
    }

    #[test]
    fn a_jump_point_step_by_step() {
        let mut k = tricks(Wants { tunnel: true, ..Wants::default() });
        let mut go = |t: f64, news: &[News]| {
            let heard: Vec<Heard> = news.iter().map(|n| Heard { at: 1000.0 + t, news: n.clone() }).collect();
            let r = Round { now: 1000.0 + t, steers: true, heard: &heard, ..Round::default() };
            k.tunnel(t, &r);
            let mut p = Panel::default();
            k.remind(t, &mut p, &r, None, None);
            p.pops.first().map(|c| c.label.clone())
        };
        assert_eq!(go(1.0, &[News::Tunnel(true)]).as_deref(), Some("Jump point in reach"));
        assert_eq!(go(20.0, &[]), None);
        assert!(go(21.0, &[News::Jump("Tuning".into())]).is_some_and(|l| l.contains("tuning")));
        assert!(go(30.0, &[News::Jump("RequestingJump".into())]).is_some_and(|l| l.contains("opens")));
        assert_eq!(go(40.0, &[News::Jump("Transiting".into()), News::Tunnel(false)]), None);
    }

    #[test]
    fn the_lamps_follow_the_speed_that_counts() {
        let class = known::all()[0].class;
        let speeds = known::all()[0].speeds;
        let s = |master, speed| Ship { class: class.into(), master, speed, ..Ship::default() };
        assert!((shift(&s(2, speeds[0])).unwrap() - 1.0).abs() < 0.01);
        assert!((shift(&s(1, speeds[2] / 2.0)).unwrap() - 0.5).abs() < 0.01);
        assert_eq!(shift(&Ship { landed: true, ..s(2, 10.0) }), None);
        assert_eq!(shift(&Ship { class: "NOBODY".into(), ..s(2, 10.0) }), None);
    }
}
