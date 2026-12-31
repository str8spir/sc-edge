//! The ships' engines: each kind and maker its own, working up with effort, quiet when there is nothing to tell.
use sc_edge::engine::Engine;
use sc_edge::gamelog::Held;
use sc_edge::hum::{engine, Hum, Own, Voice, Work, MAKERS};
use sc_edge::ship::category;
use sc_edge::snapshot::{Place, Quantum, Role, Ship, Snapshot};
use sc_edge::tables::SHIPS;

const CRUISE: Work = Work { running: true, landed: false, speed: 100.0, boost: 0.0, g: 1.0, cruise: 1.0 };

/// `secs` at 100 turns a second, with what the ship does at each moment.
fn play(class: &str, own: Own, secs: f64, work: impl Fn(f64) -> Work) -> Vec<[f32; 2]> {
    let (mut h, e) = (Hum::default(), engine(class, category(class, false)));
    (0..(secs * 100.0) as usize).map(|i| i as f64 / 100.0).map(|t| h.step(t, e, own, work(t))).collect()
}

fn top(x: &[[f32; 2]]) -> f32 {
    x.iter().flatten().copied().fold(0.0, f32::max)
}

fn mean(x: &[[f32; 2]]) -> f32 {
    x.iter().map(|m| m[0].max(m[1])).sum::<f32>() / x.len() as f32
}

/// How often it comes up through its middle, a second.
fn beats(x: &[[f32; 2]]) -> f32 {
    let v: Vec<f32> = x.iter().map(|m| m[0] + m[1]).collect();
    let (low, high) = v.iter().fold((9.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    let mid = (low + high) / 2.0;
    v.windows(2).filter(|w| w[0] < mid && w[1] >= mid).count() as f32 / (x.len() as f32 / 100.0)
}

#[test]
fn small_ships_are_quick_and_light_and_big_ones_slow_and_heavy() {
    let of = |class| play(class, Own::default(), 10.0, |_| CRUISE)[200..].to_vec();
    let (gladius, hammerhead) = (of("AEGS_Gladius"), of("AEGS_Hammerhead"));
    assert!(beats(&gladius) > 2.0 * beats(&hammerhead), "{} {}", beats(&gladius), beats(&hammerhead));
    let light = |x: &[[f32; 2]]| x.iter().map(|m| m[1]).sum::<f32>() / x.iter().map(|m| m[0]).sum::<f32>();
    assert!(light(&gladius) > 3.0 * light(&hammerhead));
}

#[test]
fn every_maker_runs_in_its_own_way() {
    // The same kind of ship from each: no two makers hum alike, but for spellings of one.
    let kind = category("AEGS_Gladius", false);
    let all: Vec<_> = MAKERS.iter().map(|(m, _)| (*m, engine(&format!("{m}_Test"), kind))).collect();
    let same: Vec<_> = all.iter().enumerate().flat_map(|(i, a)| all[..i].iter().filter(move |b| a.1 == b.1).map(move |b| (b.0, a.0))).collect();
    assert!(same.iter().all(|(a, b)| ["espr", "vncl", "glsn"].contains(a) && ["espr", "vncl", "glsn"].contains(b) || ["banu", "gama", "xnaa"].contains(a) && ["banu", "gama", "xnaa"].contains(b)), "{same:?}");
    // Every maker of a ship in the game's list has a row in the settings.
    for (class, _) in SHIPS {
        let m = sc_edge::hum::maker(class);
        assert!(!class.contains('_') || MAKERS.iter().any(|(id, _)| *id == m), "{class}");
    }
    // Smooth hardly moves, rough is never twice the same.
    let of = |class| play(class, Own::default(), 12.0, |_| CRUISE)[200..].to_vec();
    let depth = |x: &[[f32; 2]]| x.iter().map(|m| m[0]).fold(9.0, f32::min) / top(x);
    let (orig, drake) = (of("ORIG_300i"), of("DRAK_Cutlass_Black"));
    assert!(depth(&orig) > 0.6 && depth(&drake) < 0.2, "{} {}", depth(&orig), depth(&drake));
}

#[test]
fn it_works_up_with_effort_and_never_shouts() {
    for (class, _) in SHIPS.iter().filter(|(c, _)| !matches!(category(c, false), sc_edge::ship::Category::Rover | sc_edge::ship::Category::Armour)) {
        let boost = play(class, Own::default(), 10.0, |t| Work { boost: if t > 5.0 { 1.0 } else { 0.0 }, ..CRUISE });
        let (before, during) = (&boost[250..500], &boost[650..1000]);
        assert!(mean(during) > 1.3 * mean(before), "{class}: {} {}", mean(before), mean(during));
        // Felt at all, and well under a shot or a hit.
        assert!(top(before) > 0.04 && top(during) < 0.35, "{class}: {} {}", top(before), top(during));
    }
    // Gaining speed counts as work as well: 40 m/s more every second.
    let steady = play("ANVL_Hornet_F7C_Mk2", Own::default(), 10.0, |_| CRUISE);
    let gaining = play("ANVL_Hornet_F7C_Mk2", Own::default(), 10.0, |t| Work { speed: 100.0 + 40.0 * (t * 5.0).floor() as f32 / 5.0, ..CRUISE });
    assert!(mean(&gaining[500..]) > 1.3 * mean(&steady[500..]));
}

#[test]
fn it_starts_steps_back_and_stops() {
    let out = play("AEGS_Avenger_Titan", Own::default(), 40.0, |t| Work { running: (1.0..35.0).contains(&t), cruise: 0.15, ..CRUISE });
    assert_eq!(top(&out[..90]), 0.0, "engines off");
    assert!(top(&out[110..160]) < 0.7 * top(&out[250..400]), "it catches slowly");
    assert!(mean(&out[900..3400]) < 0.3 * mean(&out[250..400]), "almost still at a steady speed");
    assert_eq!(top(&out[3600..]), 0.0, "off again");
    // Slowing down brings it back.
    let brake = play("AEGS_Avenger_Titan", Own::default(), 20.0, |t| Work { speed: if t < 12.0 { 100.0 } else { 100.0 - 5.0 * ((t - 12.0) * 4.0).floor() as f32 / 4.0 }, cruise: 0.15, ..CRUISE });
    assert!(mean(&brake[1600..2000]) > 2.0 * mean(&brake[900..1200]), "{} {}", mean(&brake[1600..2000]), mean(&brake[900..1200]));
    // Your own changes.
    let half = play("AEGS_Avenger_Titan", Own { strength: 0.5, ..Own::default() }, 8.0, |_| CRUISE);
    let full = play("AEGS_Avenger_Titan", Own::default(), 8.0, |_| CRUISE);
    assert!((mean(&half) / mean(&full) - 0.5).abs() < 0.01);
    let quick = play("AEGS_Avenger_Titan", Own { speed: 2.0, voice: Some(Voice::Quick), ..Own::default() }, 8.0, |_| CRUISE);
    assert!(beats(&quick[200..]) > 1.6 * beats(&full[200..]));
}

#[test]
fn the_engine_gives_way_to_warnings_and_to_the_jump() {
    let mut e = Engine::default();
    let none = Held::empty();
    let mut fly = |from: f64, secs: f64, ship: Ship| -> Vec<[u8; 2]> {
        let s = Snapshot { in_game: true, health: Some(1.0), heart: 70.0, place: Place::Seat, role: Role::Pilot as i32, ship: Some(ship), ..Snapshot::default() };
        (0..(secs * 100.0) as usize).map(|i| e.step(from + i as f64 / 100.0, Some(&s), &none, [0; 2]).out.motors).collect()
    };
    let ship = || Ship { name: "Hornet".into(), class: "ANVL_Hornet_F7C_Mk2".into(), speed: 100.0, g: 1.0, master: 2, quantum: Quantum::Idle as i32, ..Ship::default() };
    let hum = fly(0.0, 6.0, ship());
    let most = |x: &[[u8; 2]]| x.iter().flatten().copied().max().unwrap();
    assert!((12..60).contains(&most(&hum[300..])), "{}", most(&hum[300..]));
    // With a missile coming only the warning is felt: silence between its beats.
    let missile = fly(6.0, 3.0, Ship { missile: true, ..ship() });
    assert!(missile.contains(&[0, 0]) && most(&missile) > 100);
    // Long under way in a jump, nothing.
    let jump = fly(9.0, 14.0, Ship { quantum: Quantum::Traveling as i32, ..ship() });
    assert_eq!(most(&jump[1200..]), 0);
    // A ground vehicle has its pedal instead.
    let car = fly(23.0, 6.0, Ship { class: "TMBL_Cyclone".into(), ground: true, speed: 0.0, ..ship() });
    assert_eq!(most(&car[300..]), 0);
}
