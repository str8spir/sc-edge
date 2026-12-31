//! Every finish on some designs, every change half way, and broken parts, as pictures: looks <folder> [finish|change|broken]
use sc_edge::draw::{self, change, liquid, moves, Picture};
use sc_edge::headset::sample;

fn save(p: &Picture, to: &std::path::Path) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(to).unwrap()), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(png::Compression::Fast);
    e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = std::path::PathBuf::from(&args[0]);
    std::fs::create_dir_all(&folder).unwrap();
    let wants = |w: &str| args.len() < 2 || args.iter().any(|a| a == w);
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.detail = draw::Detail::Full;
    let accent = [64, 224, 208];
    let mut one = |design: &str, finish: change::Finish, fight: bool, soon: bool| {
        fonts.design = draw::Design::named(design);
        let holds = liquid::holds(fonts.design);
        let mut p = sample::panel(holds).unwrap();
        if fight {
            sc_edge::fight::trim(&mut p);
        }
        if soon {
            p.soon = [Some(60), Some(35)];
        }
        let mut parts = draw::on_screen(&fonts, &p, 1.0, draw::WIDTH, false).map(|p| p.map(|p| finish.put(p, 1.0)));
        let levels = p.tanks.map(|t| t.map_or(0.0, |t| f32::from(t.1) / 100.0)).map(|v| (v, v));
        liquid::fill(&mut parts, (fonts.design, fonts.detail, false), &p.tanks, p.soon, levels, &liquid::Wave::default(), 1.0, 0.0, (finish, false));
        parts[0].take().unwrap()
    };
    if wants("finish") {
        for (name, f) in change::FINISHES.iter().filter(|f| ["worn", "comic", "ink"].contains(&f.0)) {
            for design in ["cluster", "ring", "compact", "keys", "rails", "core"] {
                save(&one(design, *f, false, design == "core"), &folder.join(format!("a-{name}-{design}.png")));
            }
        }
    }
    let glass = change::Finish::Glass;
    if wants("change") {
        let (old, new) = (one("cluster", glass, false, false), one("cluster", glass, true, false));
        for (name, c) in change::CHANGES.iter().skip(7).filter(|c| c.0 != "maker") {
            for k in [0.12, 0.3, 0.5, 0.75] {
                let began = std::time::Instant::now();
                let p = c.step(&old, &new, k, accent);
                eprintln!("{name} {k} {:?}", began.elapsed());
                save(&p, &folder.join(format!("b-{name}-{k}.png")));
            }
        }
    }
    if wants("broken") {
        for k in [0.4, 1.0] {
            save(&moves::cracked(&one("cluster", glass, false, false), k, 5, accent), &folder.join(format!("c-broken-{k}.png")));
        }
    }
}
