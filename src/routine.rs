//! Check lists for what you do with a ship every time: taking off, coming down, before a jump, leaving it. A line
//! ticks when the game says it is done, and the button for the next one is shown. You press every one of them.

use crate::snapshot::{Gear, Ship};

/// How long a list stays with nothing new in it, and once all of it is done.
const STAYS: f64 = 25.0;
const JUMP_STAYS: f64 = 12.0;
const DONE: f64 = 2.5;
/// Well under way: the take-off is over, ticked or not.
const AWAY: f32 = 400.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub word: &'static str,
    pub done: bool,
    /// The button's rows in the app's table that do it, the first found counts.
    pub by: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub title: &'static str,
    pub items: Vec<Item>,
}

impl List {
    /// The first thing not done yet.
    pub fn next(&self) -> Option<&Item> {
        self.items.iter().find(|i| !i.done)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Stage {
    #[default]
    None,
    TakeOff,
    Landing,
    Jump,
    Leaving,
}

#[derive(Default)]
pub struct Routine {
    stage: Stage,
    /// What was ticked when last looked, and since when that stands.
    ticked: Vec<bool>,
    since: f64,
    was_landed: Option<bool>,
    was_nav: bool,
    was_off: bool,
}

/// What a deployment state means for something that can be out or in.
fn out(state: Option<i32>) -> Option<bool> {
    state.filter(|s| *s != 0).map(|s| s == Gear::Deployed as i32 || s == Gear::Deploying as i32)
}

impl Routine {
    /// `ship` is the one you are at the controls of. `near`: coming down on something.
    pub fn step(&mut self, t: f64, ship: Option<&Ship>, near: bool) -> Option<List> {
        let Some(ship) = ship.filter(|s| !s.ground && !s.hover) else {
            *self = Routine::default();
            return None;
        };
        let nav = ship.nav() == Some(true);
        let on_the_way = ship.on_the_way().is_some() || ship.quantum_ready() || ship.eta.is_some();
        let was = (self.stage, self.was_landed);
        self.stage = match (self.was_landed, ship.landed) {
            (None, true) => Stage::TakeOff,
            (Some(false), true) => Stage::Leaving,
            // Off and on again: you stay for another flight.
            (Some(true), true) if self.stage == Stage::Leaving && self.was_off && !ship.engines_off => Stage::TakeOff,
            (Some(true), false) => Stage::TakeOff,
            (_, false) if self.stage == Stage::TakeOff && (ship.speed > 150.0 || ship.height.is_none_or(|h| h > AWAY)) => Stage::None,
            (_, false) if near && self.stage != Stage::TakeOff => Stage::Landing,
            (_, false) if self.stage == Stage::Landing && ship.height.is_none_or(|h| h > AWAY) => Stage::None,
            (_, false) if nav && !self.was_nav && self.stage != Stage::TakeOff => Stage::Jump,
            _ if self.stage == Stage::Jump && (!nav || on_the_way) => Stage::None,
            _ => self.stage,
        };
        (self.was_landed, self.was_nav, self.was_off) = (Some(ship.landed), nav, ship.engines_off);
        let gear = out(ship.gear);
        let item = |word, done, by| Some(Item { word, done, by });
        let shields = !crate::ship::unshielded(&ship.class);
        let (title, items) = match self.stage {
            Stage::None => return None,
            Stage::TakeOff => ("Take-off", vec![
                item("Power", !ship.engines_off, "ready state"),
                ship.doors.and_then(|open| item("Doors", !open, "all doors")),
                shields.then(|| item("Shields", !ship.shields_off, "shields on / off")).flatten(),
                item("Lift off", !ship.landed, "strafe up"),
                gear.and_then(|out| item("Gear up", !out, "gear")),
            ]),
            Stage::Landing => ("Landing", vec![gear.and_then(|out| item("Gear down", out, "gear")), item("Touch down", ship.landed, "strafe down")]),
            Stage::Jump => ("Jump", vec![
                item("NAV mode", nav, "master mode"),
                gear.and_then(|out| item("Gear up", !out, "gear")),
                item("Point at a target", on_the_way, ""),
            ]),
            Stage::Leaving => ("Leaving", vec![
                item("Power off", ship.engines_off, "power off / on"),
                ship.doors.and_then(|open| item("Doors", open, "all doors")),
                item("Leave the seat", false, "hold: leave seat"),
            ]),
        };
        let list = List { title, items: items.into_iter().flatten().collect() };
        let ticked: Vec<bool> = list.items.iter().map(|i| i.done).collect();
        if ticked != self.ticked || was.0 != self.stage {
            (self.ticked, self.since) = (ticked, t);
        }
        let stays = if list.next().is_none() { DONE } else if self.stage == Stage::Jump { JUMP_STAYS } else { STAYS };
        (t - self.since < stays).then_some(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parked() -> Ship {
        Ship { class: "AEGS_Gladius".into(), landed: true, engines_off: true, shields_off: true, doors: Some(true), gear: Some(Gear::Deployed as i32), height: Some(3.6), master: 2, ..Ship::default() }
    }

    fn says(l: &Option<List>) -> String {
        l.as_ref().map_or("-".into(), |l| format!("{}: {}", l.title, l.items.iter().map(|i| format!("{}{}", if i.done { "+" } else { "-" }, i.word)).collect::<Vec<_>>().join(" ")))
    }

    #[test]
    fn a_flight_from_seat_to_seat() {
        let mut r = Routine::default();
        let mut s = parked();
        let l = r.step(0.0, Some(&s), false);
        assert_eq!(says(&l), "Take-off: -Power -Doors -Shields -Lift off -Gear up");
        assert_eq!(l.unwrap().next().unwrap().by, "ready state");
        // Out of order is fine: the first one missing is next.
        (s.engines_off, s.shields_off) = (false, false);
        let l = r.step(3.0, Some(&s), false).unwrap();
        assert_eq!((l.next().unwrap().word, l.items[2].done), ("Doors", true));
        s.doors = Some(false);
        (s.landed, s.height, s.speed) = (false, Some(12.0), 6.0);
        assert_eq!(says(&r.step(9.0, Some(&s), false)), "Take-off: +Power +Doors +Shields +Lift off -Gear up");
        s.gear = Some(Gear::Retracting as i32);
        assert!(r.step(12.0, Some(&s), false).unwrap().next().is_none());
        assert_eq!(r.step(15.0, Some(&s), false), None, "all done, and gone after a moment");
        (s.speed, s.height) = (200.0, None);
        assert_eq!(r.step(40.0, Some(&s), false), None);
        // NAV: a hint until the drive is on its way.
        (s.master, s.quantum) = (1, crate::snapshot::Quantum::Idle as i32);
        assert_eq!(says(&r.step(50.0, Some(&s), false)), "Jump: +NAV mode +Gear up -Point at a target");
        (s.spool, s.calibration) = (0.6, 0.2);
        assert_eq!(r.step(52.0, Some(&s), false), None, "the drive's own tile has it from here");
        // And down again.
        (s.master, s.spool, s.calibration, s.speed, s.height) = (2, 0.0, 0.0, 20.0, Some(80.0));
        assert_eq!(says(&r.step(90.0, Some(&s), true)), "Landing: -Gear down -Touch down");
        s.gear = Some(Gear::Deployed as i32);
        assert_eq!(says(&r.step(95.0, Some(&s), true)), "Landing: +Gear down -Touch down");
        s.landed = true;
        assert_eq!(says(&r.step(110.0, Some(&s), false)), "Leaving: -Power off -Doors -Leave the seat");
        s.engines_off = true;
        assert_eq!(says(&r.step(112.0, Some(&s), false)), "Leaving: +Power off -Doors -Leave the seat");
        s.engines_off = false;
        assert!(says(&r.step(114.0, Some(&s), false)).starts_with("Take-off: +Power"));
        assert_eq!(r.step(115.0, None, false), None);
    }

    #[test]
    fn it_does_not_stand_there_for_ever() {
        let mut r = Routine::default();
        assert!(r.step(0.0, Some(&parked()), false).is_some());
        assert!(r.step(24.0, Some(&parked()), false).is_some());
        assert_eq!(r.step(26.0, Some(&parked()), false), None);
        // Something new brings it back.
        assert!(r.step(60.0, Some(&Ship { engines_off: false, ..parked() }), false).is_some());
        assert_eq!(r.step(61.0, Some(&Ship { ground: true, ..parked() }), false), None);
    }

    #[test]
    fn a_ship_without_doors_shields_or_gear_has_shorter_lists() {
        let bare = Ship { class: "GRIN_MXC".into(), doors: None, gear: None, ..parked() };
        let l = Routine::default().step(0.0, Some(&bare), false);
        assert!(says(&l).starts_with("Take-off: -Power") && !says(&l).contains("Doors") && !says(&l).contains("Gear"), "{}", says(&l));
        // Sitting down in one that flies already: nothing to tell.
        assert_eq!(Routine::default().step(0.0, Some(&Ship { landed: false, height: None, ..parked() }), false), None);
    }
}
