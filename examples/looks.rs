//! Every look in a few situations, whole in each finish and in its parts, as see-through pictures: looks <folder>
use sc_edge::draw::{self, change, DESIGNS};
use sc_edge::map::{self, Context, Mapper, Place};
use sc_edge::{buttons::bit, hud, pad::Input};

fn save(dir: &std::path::Path, name: &str, p: &draw::Picture) {
    let mut e = png::Encoder::new(std::fs::File::create(dir.join(format!("{name}.png"))).unwrap(), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(png::Compression::Fast);
    e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let cases: [(&str, bool, &str); 5] = [("foot", false, ""), ("foot-l1", false, "l1"), ("ship", true, ""), ("ship-r1", true, "r1"), ("ship-hold", true, "up")];
    let scale = 1.5;
    std::thread::scope(|all| {
        for (look, design) in DESIGNS {
            let dir = &dir;
            all.spawn(move || {
                let mut fonts = draw::Fonts::load().unwrap();
                fonts.design = design;
                for (case, ship, held) in cases {
                    let mut m = Mapper::new(map::read(map::OWN).unwrap());
                    let mut screen = hud::Hud::default();
                    let place = if ship { Place { context: Context::Ship, tags: vec!["flying"], ..Default::default() } } else { Place { context: Context::Foot, tags: vec!["weapon"], ..Default::default() } };
                    let down = if held.is_empty() { 0 } else { bit(held) };
                    let mut p = None;
                    for n in 0..if held == "up" { 9 } else { 60 } {
                        let t = 1.0 + f64::from(n) * 0.02;
                        m.step(t, &Input { buttons: down, sticks: [128; 4], ..Default::default() }, place.clone());
                        p = Some(screen.step(t, down, &m, true, false));
                    }
                    let mut p = p.unwrap();
                    let mut facts = hud::Facts { torch: true, helmet: Some(true), lights: Some(true), engines: Some(true), guns: Some(true), shields: Some(true), decoys: Some(24), noise: Some(4), gear: Some(false), lit: true, wings: Some(true), doors: Some(false), ..Default::default() };
                    facts.gauges = if ship { vec![("Shields", 80), ("Hull", 100), ("Fuel", 45)] } else { vec![("Health", 100), ("Water", 60), ("Food", 70)] };
                    if ship {
                        (facts.nav, facts.group, facts.faces) = (Some(false), Some("all weapons".into()), vec![90, 65, 100, 80]);
                    }
                    hud::mark(&mut p, &facts);
                    (p.status, p.beat) = ("EDGE OK".into(), true);
                    let whole = draw::strip_on(&fonts, &p, scale, 1920.0);
                    for (name, f) in change::FINISHES {
                        save(dir, &format!("{look}.{case}.{name}"), &f.put(whole.clone(), scale));
                    }
                    for (part, pic) in draw::PARTS.iter().zip(draw::apart(&fonts, &p, scale, 1920.0)) {
                        if let Some(pic) = pic {
                            save(dir, &format!("{look}.{case}.part-{part}"), &pic);
                        }
                    }
                }
            });
        }
    });
}
