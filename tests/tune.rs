use sc_edge::dbox::Cue;
use sc_edge::engine::Engine;
use sc_edge::tune::{preview, weapon_key, Profile};

fn motors(e: &mut Engine, what: &str, row: &str, cue: Option<Cue>, pull: u8, t: f64) -> ([u8; 2], sc_edge::engine::Output) {
    let (s, held) = preview(what, row);
    if let Some(c) = cue {
        e.cues.push(c);
    }
    let out = e.step(t, Some(&s), &held, [0, pull]).out;
    (out.motors, out)
}

#[test]
fn a_weapons_profile_changes_its_shot_and_bump() {
    let class = "behr_rifle_ballistic_02";
    let (mut plain, mut mine) = (Engine::default(), Engine::default());
    mine.tune.weapons.insert(weapon_key(class), Profile { strength: 0.5, bump: -1, delay: 0.05, trigger: 1.0 });
    for e in [&mut plain, &mut mine] {
        motors(e, "weapon", class, None, 0, 0.0);
    }
    let (a, pa) = motors(&mut plain, "weapon", class, Some(Cue::Shot(1.0)), 0, 1.0);
    let (b, pb) = motors(&mut mine, "weapon", class, Some(Cue::Shot(1.0)), 0, 1.0);
    assert!(a[0] > 0);
    assert_eq!(b, [0, 0], "held back by the delay");
    assert_ne!(pa.r2, pb.r2, "the bump moved");
    let (late, _) = motors(&mut mine, "weapon", class, None, 0, 1.06);
    assert!(late[0] > 0 && late[0] < a[0], "later and weaker: {late:?} against {a:?}");
}

#[test]
fn a_test_needs_no_game_for_every_kind_of_row() {
    let mut e = Engine::default();
    motors(&mut e, "gun", "KLWE_LaserRepeater_S3", None, 0, 0.0);
    let (_, gun) = motors(&mut e, "gun", "KLWE_LaserRepeater_S3", None, 0, 1.0);
    assert_ne!(gun.r2, sc_edge::feel::Effect::Off);
    let mut e = Engine::default();
    motors(&mut e, "ship", "aegs_gladius", None, 0, 0.0);
    let (_, ship) = motors(&mut e, "ship", "aegs_gladius", None, 0, 1.0);
    assert!(ship.motors.iter().any(|&m| m > 0), "boost is felt");
}
