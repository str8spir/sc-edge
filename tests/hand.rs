//! The hand, on logs a real game wrote (August 2026; from PetitCastor/inventory-tracker, MIT).
use sc_edge::gamelog::{Hand, Tail};
use sc_edge::item::Kind;
use std::io::Write;

fn changes(log: &str) -> Vec<(String, Kind)> {
    let (mut hand, mut out, mut was) = (Hand::default(), Vec::new(), Kind::Empty);
    for line in log.lines() {
        hand.line(line);
        let now = hand.held().kind;
        if now != was {
            out.push((line.get(12..20).unwrap_or("").to_owned(), now));
            was = now;
        }
    }
    out
}

#[test]
fn a_real_log_step_by_step() {
    let logs = [include_str!("data/sample1.log"), include_str!("data/sample2.log"), include_str!("data/sample3.log")];
    let all: Vec<_> = logs.iter().map(|l| changes(l)).collect();
    for c in &all {
        println!("{c:?}");
    }
    let first: Vec<(&str, Kind)> = all[0].iter().map(|(t, k)| (t.as_str(), *k)).take(16).collect();
    use Kind::*;
    assert_eq!(
        first,
        [
            ("14:28:32", Salvage), ("14:28:34", Empty), ("14:28:35", Tractor), ("14:29:04", Empty),
            ("14:29:29", Rifle), ("14:29:40", Empty), ("14:29:40", Sniper), ("14:30:16", Empty),
            ("14:30:16", Medical), ("14:30:20", Empty), ("14:30:20", Rifle), ("14:30:32", Empty),
            ("14:30:36", Rifle), ("14:31:01", Empty), ("14:31:01", Medical), ("14:31:05", Empty),
        ]
    );
    // Magazines and hard drives were carried too: never a gun, and never a tool.
    assert!(all[0].iter().any(|(_, k)| *k == Other));
    assert!(all.iter().flatten().all(|(_, k)| *k != Gun && *k != Tool));
}

/// Lines of the live 5.0 build 13468618 (19-20 December 2026), with names and ids replaced.
#[test]
fn the_live_5_0_log_reads_the_same() {
    let c = changes(include_str!("data/live-5.0.log"));
    println!("{c:?}");
    use Kind::*;
    // The extract begins mid-session: the first head is named one line after its tool.
    assert_eq!((&c[0].1, &c[1].1, &c[0].0), (&Tool, &Tractor, &c[1].0));
    let count = |k| c.iter().filter(|(_, x)| *x == k).count();
    println!("tractor {} rifle {} medical {} other {} empty {}", count(Tractor), count(Rifle), count(Medical), count(Other), count(Empty));
    assert!(count(Tractor) > 10 && count(Rifle) > 10 && count(Medical) >= 3);
    assert!(c[1..].iter().all(|(_, k)| *k != Gun && *k != Tool));
}

#[test]
fn a_log_that_grows_and_then_begins_anew() {
    let path = std::env::temp_dir().join(format!("sc-edge-{}.log", std::process::id()));
    let line = |class: &str, id: u32, port: &str| {
        format!("<2026-08-04T14:28:32.804Z> [Notice] <AttachmentReceived> Player[Pilot] Attachment[{class}_{id}, {class}, {id}] Status[persistent] Port[{port}] Elapsed[1.0]\r\n")
    };
    std::fs::write(&path, format!("Log started one\r\n{}", line("klwe_pistol_energy_01", 1, "weapon_attach_hand_right"))).unwrap();
    let mut tail = Tail::new(path.clone());
    assert!(tail.poll());
    assert_eq!((tail.hand.held().kind, tail.lag), (Kind::Pistol, None), "old lines say nothing of the delay");

    let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    let (a, b) = (line("klwe_pistol_energy_01", 1, "wep_sidearm"), line("crlf_medgun_01", 2, "weapon_attach_hand_right"));
    // Half a line first, as a read can come in the middle of a write.
    write!(file, "{a}{}", &b[..90]).unwrap();
    assert!(tail.poll());
    assert_eq!(tail.hand.held().kind, Kind::Empty);
    write!(file, "{}", &b[90..]).unwrap();
    assert!(tail.poll());
    assert_eq!(tail.hand.held().kind, Kind::Medical);
    assert!(tail.lag.is_some());
    drop(file);

    // The game starts again: a new file, even a longer one, with nothing in the hand.
    std::fs::rename(&path, path.with_extension("old")).unwrap();
    std::fs::write(&path, format!("Log started two\r\n{}", "nothing\r\n".repeat(500))).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(tail.poll());
    assert_eq!(tail.hand.held().kind, Kind::Empty);
    let _ = std::fs::remove_file(path.with_extension("old"));
    let _ = std::fs::remove_file(path);
}

/// The pens of the real log, as they are in the hand, are pens and not guns.
#[test]
fn a_real_logs_med_pen_is_no_gun() {
    let mut hand = Hand::default();
    let mut seen = 0;
    for line in include_str!("data/live-5.0.log").lines() {
        hand.line(line);
        if line.contains("crlf_consumable") && line.contains("Port[weapon_attach_hand_right]") {
            seen += 1;
            assert_eq!(hand.held().kind, Kind::Injector, "{line}");
            assert!(!sc_edge::gun::held(&hand.held()).kick.is_some());
        }
    }
    assert!(seen > 0);
}
