//! Pictures of the box for speech: the list of commands and the pad's keyboard. spoken <folder>
use sc_edge::voice::{commands, dictate::Now, Verdict};
use sc_edge::draw::{self, Fonts, Picture, Spoken};

fn save(folder: &str, name: &str, p: &Picture) {
    let file = std::fs::File::create(format!("{folder}/{name}.png")).unwrap();
    let mut e = png::Encoder::new(file, p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
}

fn main() {
    let to = std::env::args().nth(1).expect("a folder");
    let fonts = Fonts::load().unwrap();
    let all = commands::read(commands::BUILT_IN).unwrap();
    let on = |id: &str| match id { "lights" | "engines" | "shields" | "helmet" => Some(true), "gear" | "guns" | "wings" | "vtol" | "doors" | "torch" => Some(false), _ => None };
    for (name, place, verdict) in [("ship", "ship", None), ("ship-done", "ship", Some(Verdict::Sent(1))), ("foot", "foot", None), ("foot-unsure", "foot", Some(Verdict::Unsure(3))), ("foot-nothing", "foot", Some(Verdict::Nothing)), ("seated", "seated", None)] {
        let mut list: Vec<_> = all.iter().filter(|c| c.places.iter().any(|p| p == place)).cloned().collect();
        if place == "foot" { list[2] = commands::with_phrase(&list[2], Some(&"clean my windscreen please".to_string())); }
        save(&to, &format!("say-{name}"), &draw::spoken::commands(&fonts, &list, true, verdict, on, [86, 214, 255], 1.0));
    }
    for (name, now, line, back) in [("idle", Now::Idle, "", false), ("listening", Now::Listening, "Meet me at Seraphim Station, I have a", false), ("long", Now::Listening, "Meet me at Seraphim Station, I have a Cutlass Black full of quantanium and nobody to watch my back", false), ("writing", Now::Thinking, "Meet me at Seraphim Station", false), ("back", Now::Idle, "", true), ("files", Now::Idle, "needs its files: run \"Get dictation files.cmd\"", false)] {
        save(&to, &format!("keys-{name}"), &draw::keyboard(&fonts, (4, 1), &Spoken { now, line: line.into(), back }, 1.0));
    }
}
