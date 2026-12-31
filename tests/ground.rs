//! The ground: ticks on the way down, and the pull up warning.

use sc_edge::engine::Engine;
use sc_edge::feel::Effect;
use sc_edge::gamelog::Held;
use sc_edge::snapshot::{Gear, Place, Role, Ship, Snapshot};

fn flying(height: f32, fall: f32, gear: Gear) -> Snapshot {
    let ship = Ship { class: "AEGS_Gladius".into(), height: Some(height), fall, speed: 30.0, gear: Some(gear as i32), ..Ship::default() };
    Snapshot { in_game: true, place: Place::Seat, role: Role::Pilot.into(), ship: Some(ship), ..Snapshot::default() }
}

#[test]
fn a_dive_shakes_l2_and_beats_the_grips() {
    let mut e = Engine::default();
    let held = Held::empty();
    let dive = flying(150.0, 40.0, Gear::Retracted);
    let mut hard = 0;
    for i in 0..100 {
        let step = e.step(f64::from(i) * 0.01, Some(&dive), &held, [0; 2]);
        assert!(i < 30 || matches!(step.out.l2, Effect::Shake { hz: 14, .. }), "{:?}", step.out.l2);
        hard += usize::from(step.out.motors.iter().any(|&m| m > 150));
    }
    assert!(e.pull_up.is_some() && hard > 30, "{hard}");
    e.step(1.0, Some(&flying(150.0, 0.0, Gear::Retracted)), &held, [0; 2]);
    assert!(e.pull_up.is_none());
}

#[test]
fn each_landing_tick_is_told_once_and_is_strong() {
    let mut e = Engine::default();
    let held = Held::empty();
    let down = flying(20.0, 4.0, Gear::Deployed);
    let (mut told, mut hard) = (0, 0);
    for i in 0..200 {
        let step = e.step(f64::from(i) * 0.01, Some(&down), &held, [0; 2]);
        told += usize::from(e.landing_tick);
        if e.landing_tick {
            assert!(matches!(step.out.l2, Effect::Shake { hz: 40, .. }) && step.out.light == Some([0, 255, 60]), "{i} {:?} {:?} {:?}", step.layer, step.out.l2, step.out.light);
        }
        hard += usize::from(step.out.motors.iter().any(|&m| m > 120));
    }
    assert!((4..20).contains(&told) && hard >= told * 5, "{told} {hard}");
}
