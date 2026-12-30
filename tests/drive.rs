//! What the game says of the quantum drive, and what the HUD makes of it. The figures are from play, 30 Dec 2026.
use sc_edge::drive::Drive;
use sc_edge::snapshot::{Quantum, Ship};

struct Rig {
    d: Drive,
    t: f64,
}

impl Rig {
    /// A second of the game saying this, ten times; what the last one is taken for.
    fn say(&mut self, state: Quantum, spool: f32, calibration: f32, speed: f32, distance: Option<f64>) -> Ship {
        let mut last = Ship::default();
        for _ in 0..10 {
            self.t += 0.1;
            last = Ship { quantum: state as i32, spool, calibration, speed, distance, master: 1, ..Ship::default() };
            self.d.fix(self.t, Some(&mut last));
        }
        last
    }
}

fn rig() -> Rig {
    Rig { d: Drive::default(), t: 0.0 }
}

#[test]
fn ready_on_the_screen_is_ready_here() {
    let mut r = rig();
    // In NAV with no target, moving and standing: "ONLINE".
    assert!(!r.say(Quantum::Idle, 1.0, 0.0, 1139.0, None).quantum_ready());
    assert!(!r.say(Quantum::Idle, 1.0, 0.0, 0.0, None).quantum_ready());
    // A target, calibrating, though the drive still says idle.
    assert_eq!(r.say(Quantum::Idle, 1.0, 0.43, 0.0, None).on_the_way().as_deref(), Some("Calibrating 40%"));
    // "READY", drive code 2, no distance.
    let ready = r.say(Quantum::Idle, 1.0, 1.0, 0.0, None);
    assert!(ready.quantum_ready() && ready.on_the_way().is_none());
    // The target dropped.
    assert!(!r.say(Quantum::Idle, 1.0, 0.0, 0.0, None).quantum_ready());
}

#[test]
fn waiting_with_a_distance_is_not_a_jump() {
    let mut r = rig();
    // Drive code 4 with 662 km and 20.8 s while the ship stood and the screen said READY.
    r.say(Quantum::Idle, 1.0, 1.0, 0.0, None);
    r.say(Quantum::Traveling, 1.0, 1.0, 0.0, Some(662e3));
    let waits = r.say(Quantum::Traveling, 1.0, 1.0, 0.0, Some(662e3));
    assert!(waits.quantum_ready() && waits.quantum != Quantum::Traveling as i32);
    // It goes: the distance shrinks.
    r.say(Quantum::Traveling, 1.0, 1.0, 0.0, Some(600e3));
    let going = r.say(Quantum::Traveling, 1.0, 1.0, 0.0, Some(500e3));
    assert!(!going.quantum_ready() && going.quantum == Quantum::Traveling as i32);
}

#[test]
fn nothing_is_offered_after_an_arrival_until_it_calibrates_again() {
    let mut r = rig();
    r.say(Quantum::Aligning, 1.0, 1.0, 0.0, None);
    for left in [90e9, 60e9, 30e9, 1e6] {
        let s = r.say(Quantum::Traveling, 1.0, 1.0, 9e6, Some(left));
        assert!(s.quantum == Quantum::Traveling as i32);
    }
    // Arrived: spool and calibration stay full with nowhere to go.
    assert!(!r.say(Quantum::Cooldown, 1.0, 1.0, 0.0, None).quantum_ready());
    let there = r.say(Quantum::Idle, 1.0, 1.0, 0.0, None);
    assert!(!there.quantum_ready() && there.on_the_way().is_none());
    // Another target.
    r.say(Quantum::Idle, 1.0, 0.3, 0.0, None);
    assert!(r.say(Quantum::Idle, 1.0, 1.0, 0.0, None).quantum_ready());
}

#[test]
fn a_jump_that_tells_no_distance_is_still_a_jump() {
    let mut r = rig();
    r.say(Quantum::Idle, 1.0, 1.0, 0.0, None);
    for _ in 0..4 {
        assert!(!r.say(Quantum::Traveling, 1.0, 1.0, 0.0, None).quantum_ready());
    }
    // Out of the ship and back in: from the start.
    r.d.fix(r.t, None);
    assert!(r.say(Quantum::Idle, 1.0, 1.0, 0.0, None).quantum_ready());
}

#[test]
fn getting_up_and_sitting_down_again_does_not_make_it_ready() {
    let mut r = rig();
    r.say(Quantum::Idle, 1.0, 1.0, 0.0, None);
    r.say(Quantum::Traveling, 1.0, 1.0, 9.0e7, Some(4.0e9));
    // Arrived, spool and calibration still full.
    assert!(!r.say(Quantum::Idle, 1.0, 1.0, 0.0, None).quantum_ready());
    r.d.fix(r.t, None);
    assert!(!r.say(Quantum::Idle, 1.0, 1.0, 0.0, None).quantum_ready(), "the same seat, nowhere to go");
    r.say(Quantum::Idle, 1.0, 0.2, 0.0, None);
    assert!(r.say(Quantum::Idle, 1.0, 1.0, 0.0, None).quantum_ready(), "another target");
    // Out of the seat on the way, and back in after the arrival.
    r.say(Quantum::Traveling, 1.0, 1.0, 9.0e7, Some(4.0e9));
    r.d.fix(r.t, None);
    assert!(!r.say(Quantum::Idle, 1.0, 1.0, 0.0, None).quantum_ready());
    // Another ship starts afresh.
    let mut other = Ship { class: "AEGS_Gladius".into(), quantum: Quantum::Idle as i32, spool: 1.0, calibration: 1.0, master: 1, ..Ship::default() };
    r.d.fix(r.t + 1.0, Some(&mut other));
    assert!(other.quantum_ready());
}
