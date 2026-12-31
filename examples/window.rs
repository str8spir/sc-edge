//! The settings window without the app: `window <folder with pages and ui, or none> <your folder>`.
//! The phone panel works too, with a ship that is not there.
use sc_edge::{home::{self, Home}, journal::Journal, look, panel, phone::{Phone, View}, settings::Settings, snapshot::{Ship, Snapshot}};
use serde_json::json;
use std::time::Duration;

fn main() {
    let mut a = std::env::args().skip(1).map(std::path::PathBuf::from);
    let (dir, user) = (a.next().expect("a folder"), a.next().expect("your folder"));
    look::set_up(&user).unwrap();
    let s = Settings::open(&home::pages(&dir), &user.join("settings"), |e| println!("{e}"));
    let parts: Vec<_> = sc_edge::headset::visor::SPOTS.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect();
    s.publish("vr", json!({ "steamvr": sc_edge::headset::steam_shows(), "seen": true, "parts": parts, "eyes": "working", "live": true, "game": sc_edge::headset::gaze::for_the_game([2.0, -1.0]) }));
    s.publish("general", json!({ "line": "Preview without the game" }));
    let home = Home { program: dir, user };
    let (path, file) = home.new_log().unwrap();
    let journal = Journal::to(path, file);
    journal.say("SC Edge preview: no game, no controller.");
    journal.say("WARNING: this line shows how a warning looks.");
    let phone = Phone::start(home.user.join("phone-key.txt"), |l| eprintln!("{l}"));
    println!("{}", panel::start(panel::Panel { settings: s.clone(), home, journal, token: panel::token() }).unwrap());
    let snap = Snapshot::default();
    let (mut n, mut lights) = (0.0_f32, false);
    loop {
        std::thread::sleep(Duration::from_millis(300));
        n += 0.3;
        phone.set(s.flag("phone.on").then(|| s.text("phone.port").parse().ok()).flatten());
        if !s.take("phone", |c| c == "renew").is_empty() {
            phone.renew();
        }
        s.publish("phone", phone.status_at(Some(std::net::Ipv4Addr::new(192, 168, 1, 20))));
        for id in phone.take_pressed() {
            eprintln!("pressed: {id}");
            lights ^= id == "lights";
        }
        let ship = Ship { class: "DRAK_Cutter".into(), name: "Cutter".into(), shields: Some(0.7), faces: vec![0.92, 0.35 + 0.3 * n.sin().abs()], health: Some(0.81), hydrogen: Some(0.44), quantum_fuel: Some(0.19), speed: 214.0 + 20.0 * n.sin(), height: Some(1480.0 + 100.0 * n.cos()), decoys: Some(12), noise: Some(3), ..Ship::default() };
        phone.tell(&View {
            place: "SCM", accent: [255, 178, 56], snap: Some(&snap), ship: Some(&ship), on_foot: false, minutes: [Some(41), Some(12)],
            notes: vec![(true, "A missile is coming".into()), (false, "Orison, 1 208 km".into())],
            buttons: vec![("gear", "Landing gear", Some(false)), ("lights", "Lights", Some(lights)), ("quantum", "Quantum mode", None), ("doors", "All doors", None), ("landing", "Request landing", None), ("engines", "Engines on / off", Some(true)), ("shields", "Power to shields", None), ("vtol", "VTOL", None)],
        }.json());
    }
}
