//! Broken files and odd data: a slip in a file of yours, half a line of the game's log, a report cut short.
//! Whatever comes, the answer is an error or nothing, never the end of the app.
use sc_edge::dbox::{reader::{Event, Value}, Reader};
use sc_edge::engine::Engine;
use sc_edge::gamelog::{Hand, Held};
use sc_edge::item::classify;
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::pad::{self, Input};
use sc_edge::snapshot::{self, Ship, Snapshot, Weapon};
use sc_edge::{config, draw, gun, hud, look, rebinds, voice};

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16) % n as u64) as usize
    }
    /// A number the game or a file might hold, the bad ones included.
    fn number(&mut self) -> f32 {
        [0.0, 1.0, -1.0, 0.5, 0.03, 1e-9, 7.0, 255.0, 1e9, f32::MAX, f32::MIN, f32::INFINITY, f32::NEG_INFINITY, f32::NAN][self.below(14)]
    }
}

/// The text with a few slips in it: a bit gone, doubled, moved, or a strange sign put in.
fn slip(d: &mut Dice, text: &str) -> String {
    let mut all: Vec<char> = text.chars().collect();
    for _ in 0..1 + d.below(3) {
        if all.is_empty() {
            break;
        }
        let at = d.below(all.len());
        let end = (at + 1 + d.below(12)).min(all.len());
        match d.below(5) {
            0 => drop(all.drain(at..end)),
            1 => {
                let bit: Vec<char> = all[at..end].to_vec();
                let to = d.below(all.len());
                all.splice(to..to, bit);
            }
            2 => all.truncate(at),
            3 => all.insert(at, ['"', '\n', '[', ']', '=', '#', '\u{0}', '\u{feff}', 'é', '漢', '🙂', '-', '9', '+', '<'][d.below(15)]),
            _ => all[at] = ['"', '\n', '[', 'é', '漢', ' ', '0'][d.below(7)],
        }
    }
    all.into_iter().collect()
}

#[test]
fn a_slip_in_a_file_of_yours_does_no_harm() {
    let mut d = Dice(11);
    // A piece of the table: enough of every kind of row, and quick to read.
    let rows: Vec<&str> = map::OWN.split("[[bind]]").collect();
    let fonts = draw::Fonts::load().unwrap();
    let mut taken = 0;
    for n in 0..2500 {
        let from = 1 + d.below(rows.len() - 9);
        let text = format!("[timing]\nhold = 0.3\nlatch = 2.0\n[[bind]]{}", rows[from..from + 8].join("[[bind]]"));
        let text = slip(&mut d, &text);
        let _ = map::timing(&text);
        if let Ok(binds) = map::read(&text) {
            taken += 1;
            let mut m = Mapper::new(binds);
            let mut screen = hud::Hud::default();
            let place = Place { context: [Context::Foot, Context::Ship, Context::Car, Context::Mobi][n % 4], ..Place::default() };
            for i in 0..40 {
                let t = 1.0 + f64::from(i) * 0.05;
                let input = Input { buttons: 1 << d.below(31) | 1 << d.below(31), pull: [d.below(256) as u8, d.below(256) as u8], sticks: [128; 4], touch: None, motion: None, clock: None };
                m.step(t, &input, place.clone());
                if i == 39 && n % 40 == 0 {
                    draw::strip(&fonts, &screen.step(t, input.buttons, &m, true, false), 0.4);
                }
            }
        }
    }
    assert!(taken > 200, "only {taken} still read: the slips are too coarse to test what comes after");

    let hud_file = "scale = 0.8\nhide = [\"Torch\", \"lamp\"]\n[colours]\nmed = \"#102030\"\nship = \"#46e682\"\n[icons]\npistol = \"mine\"\n";
    let xml = "<ActionMaps><actionmap name=\"player\"><action name=\"jump\"><rebind input=\"kb1_np_0\"/></action><action name=\"crouch\"><rebind input=\"kb1_lalt+c\"/></action></actionmap></ActionMaps>";
    let own = map::read(map::OWN).unwrap();
    for _ in 0..3000 {
        let _ = look::Look::read(&slip(&mut d, hud_file)).map(|l| (l.scale(), l.hidden(), l.colour("med", [0; 3])));
        let yours = rebinds::read(&slip(&mut d, xml));
        rebinds::apply(&mut own[..60].to_vec(), &yours, |_| {});
        let _ = voice::commands::read(&slip(&mut d, voice::commands::BUILT_IN));
    }

    let dir = std::env::temp_dir().join(format!("sc-edge-odd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sc-edge.toml");
    let _ = std::fs::remove_file(&file);
    config::load(&file).unwrap();
    let first = std::fs::read_to_string(&file).unwrap();
    for _ in 0..600 {
        std::fs::write(&file, slip(&mut d, &first)).unwrap();
        let _ = config::load(&file).map(|c| config::virtual_keys(&c.hud_key));
    }
    // Saved by an editor in another encoding, and in none at all.
    std::fs::write(&file, [0xFF, 0xFE, b'a', 0, 0xC3]).unwrap();
    assert!(config::load(&file).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn half_a_line_of_the_games_log_is_no_news() {
    let mut d = Dice(12);
    let log = String::from_utf8_lossy(&std::fs::read("tests/data/sample1.log").unwrap()).into_owned();
    let lines: Vec<&str> = log.lines().filter(|l| l.contains("Attachment") || l.contains("Inventory") || l.len() > 80).take(400).collect();
    assert!(lines.len() > 50);
    let mut hand = Hand::default();
    for _ in 0..20_000 {
        let line = lines[d.below(lines.len())];
        hand.line(&slip(&mut d, line));
        let _ = hand.held();
    }
    for _ in 0..5000 {
        let name = slip(&mut d, "KLWE_LaserRepeater_S5_1010359210049");
        let _ = (gun::look_up(&name), classify(&name, Some(&name)), draw::maker(&name), sc_edge::ship::profile(&name, true));
    }
}

#[test]
fn a_report_cut_short_is_no_press() {
    let mut d = Dice(13);
    for _ in 0..50_000 {
        let r: Vec<u8> = (0..d.below(100)).map(|n| if n == 0 { [1, 0x31, 0x36, 0][d.below(4)] } else { d.below(256) as u8 }).collect();
        for bluetooth in [false, true] {
            let _ = (pad::pulls(&r, bluetooth), pad::touch(&r, bluetooth), pad::sticks(&r, bluetooth), sc_edge::buttons::read(&r, bluetooth));
        }
        let _ = pad::sound(&r);
    }
}

#[test]
fn odd_numbers_from_the_game_are_felt_as_nothing_worse() {
    let mut d = Dice(14);
    let (mut reader, mut engine, mut cues) = (Reader::default(), Engine::default(), Vec::new());
    let held = [Held::empty(), Held { kind: classify("behr_rifle_ballistic_01", None), class: "behr_rifle_ballistic_01".into(), ..Held::empty() }];
    let mut last = Default::default();
    for n in 0..60_000 {
        let t = f64::from(n) * 0.01;
        let key = d.below(20) as u32;
        let fields = (0..d.below(5)).map(|_| {
            let v = match d.below(5) {
                0 => Value::Int([0, 1, 2, -1, i32::MAX, i32::MIN][d.below(6)]),
                1 => Value::Text("x".into()),
                2 => Value::Vector([d.number(), d.number(), d.number()]),
                3 => Value::Other,
                _ => Value::Float(d.number()),
            };
            ([1, 9, 38, 39, 40, 42, 54, 104, 171][d.below(9)], v)
        });
        let event = Event { key, fields: fields.collect() };
        reader.read(&event, t, &mut cues);
        engine.cues.append(&mut cues);
        let mut part = || d.number().clamp(0.0, 1.0);
        let ship = Ship {
            name: "M80".into(), class: "ORIG_m80".into(), guns: part() > 0.2, dry: part() > 0.8, boost: part(), boost_left: Some(part()), hydrogen: Some(part()), shields: Some(part()), health: Some(part()),
            spool: part(), calibration: part(), faces: vec![part(); 4], weapons: vec![Weapon { name: "x".into(), powered: true, selected: true }], ..Ship::default()
        };
        let mut s = Snapshot { in_game: d.below(40) > 0, menu: d.below(20) == 0, health: Some(d.number().clamp(0.0, 1.0)), heart: d.below(200) as f32, mode: d.below(13) as i32, ..Snapshot::default() };
        if n / 500 % 2 == 0 {
            (s.place, s.ship) = (snapshot::Place::Seat, Some(Ship { quantum: d.below(6) as i32, master: d.below(4) as i32, ground: d.below(9) == 0, landed: d.below(9) == 0, ..ship }));
        }
        let pull = [d.below(256) as u8, d.below(256) as u8];
        last = engine.step(t, Some(&s), &held[d.below(2)], pull).out;
    }
    let _ = last;
    // Then all is quiet, on foot with empty hands: nothing hums or shakes on.
    let calm = Snapshot { in_game: true, health: Some(1.0), heart: 70.0, ..Snapshot::default() };
    for n in 0..1000 {
        let out = engine.step(600.0 + f64::from(n) * 0.01, Some(&calm), &held[0], [0, 0]).out;
        assert!(n < 500 || out.motors == [0, 0] && out.r2 == sc_edge::feel::Effect::Off, "still felt after {} s: {out:?}", n / 100);
    }
}
