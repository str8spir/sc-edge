//! The cards and instruments of the page "Ideas" as pictures: ideas <folder> [maker] [finish] [x0.75]
use sc_edge::draw::{self, change, extras as d, live::Look, Picture};
use sc_edge::extras::{shows, stage::{How, Stage}};

fn save(p: &Picture, to: &std::path::Path) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(to).unwrap()), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fonts = draw::Fonts::load().unwrap();
    let class = args.iter().skip(1).find(|a| a.contains('_')).map_or("DRAK_Cutlass_Black", String::as_str);
    fonts.maker = draw::maker(class);
    let finish = change::FINISHES.iter().find(|c| args.iter().any(|a| a == c.0)).map_or(change::FINISHES[2].1, |c| c.1);
    let scale = args.iter().find_map(|a| a.strip_prefix('x')?.parse().ok()).unwrap_or(1.0);
    let look = Look { accent: fonts.maker.map_or([64, 224, 208], |m| m.colour()), fonts, finish, scale };
    let folder = std::path::PathBuf::from(&args[0]);
    std::fs::create_dir_all(&folder).unwrap();
    let _ = d::CARD;
    for (name, at) in [("who", 1.0), ("gear", 1.0), ("law", 1.0), ("thirty", 1.0), ("way_home", 1.0), ("injury", 1.0), ("cargo", 3.0), ("quiet", 1.0), ("far", 1.0), ("far-ring", 3.2), ("far-edge", 3.2), ("arcs", 2.4), ("arcs", 4.2), ("arcs", 6.0), ("holo", 3.0), ("trigger", 1.0), ("bobble", 1.3), ("names", 2.5), ("lamps", 5.0), ("compass", 0.6), ("spark", 2.25), ("noise", 3.8), ("heart", 5.0), ("scales", 2.0), ("mist", 2.0)] {
        let mut stage = Stage::new(How { look: look.clone(), headset: None, screen: (1920, 1080) });
        let mut last: Vec<Option<Picture>> = vec![None; 9];
        for n in 0..=(at * 50.0) as usize {
            let t = n as f64 / 50.0;
            let (turn, lift) = shows::turn(name, t).unwrap_or_default();
            sc_edge::sway::set(turn, 0.0, lift);
            stage.told(shows::scene(name, t).unwrap_or_default());
            for (n, p) in stage.step(0.02).into_iter().enumerate() {
                if let Some(p) = p {
                    last[n] = p;
                }
            }
        }
        for p in last.iter().flatten() {
            save(p, &folder.join(format!("{name}-{at}.png")));
        }
    }
}
