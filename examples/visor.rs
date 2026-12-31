//! The helmet's visor as pictures: visor <folder> [design] [finish] [CLASS_Ship] [0.15,0.8,3.0,off0.3]
use sc_edge::draw::{self, change, Picture};
use sc_edge::headset::{sample, visor::{self, Power, Set}};

fn save(p: &Picture, to: &std::path::Path) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(to).unwrap()), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_compression(png::Compression::Fast);
    e.write_header().unwrap().write_image_data(&p.rgba).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut fonts = draw::Fonts::load().unwrap();
    fonts.design = draw::DESIGNS.iter().find(|d| args.iter().skip(1).any(|a| a == d.0)).map_or(draw::Design::Cluster, |d| d.1);
    fonts.detail = draw::Detail::Full;
    fonts.maker = draw::maker(args.iter().skip(1).find(|a| a.contains('_')).map_or("DRAK_Cutlass_Black", String::as_str));
    let finish = change::FINISHES.iter().find(|c| args.iter().any(|a| a == c.0)).map_or(change::FINISHES[2].1, |c| c.1);
    let folder = std::path::PathBuf::from(&args[0]);
    std::fs::create_dir_all(&folder).unwrap();
    let began = std::time::Instant::now();
    let b = sample::boxes(&fonts, finish, fonts.maker.map_or([64, 224, 208], |m| m.colour()), 1.25);
    eprintln!("sample {:?}", began.elapsed());
    let set = Set { on: true, ..Set::default() };
    for when in args.last().filter(|a| a.contains(',')).map_or("0.35,0.8,3.0,off0.3", String::as_str).split(',') {
        let (on, t) = when.strip_prefix("off").map_or((true, when), |t| (false, t));
        let t: f32 = t.parse().unwrap();
        let mut power = Power::default();
        power.step(true, 0.0);
        if !on {
            power.step(true, 9.0);
            power.step(false, 0.0);
        }
        power.step(on, t);
        let began = std::time::Instant::now();
        let p = visor::compose(&b, &set, power, 0.2);
        eprintln!("{when} {:?}", began.elapsed());
        if let Some(p) = p {
            save(&p, &folder.join(format!("visor-{when}.png")));
        }
    }
}
