//! The helmet's visor as pictures: visor <folder> [design] [finish] [CLASS_Ship] [0.15,0.8,3.0,off0.3]
//! With "look" a part you look at, with "note" what the eye check says.
//! With "lines" every design of the rim, with "edit" what is seen while it is set up with the pad.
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
    let accent = fonts.maker.map_or([64, 224, 208], |m| m.colour());
    let mut b = sample::boxes(&fonts, finish, accent, 1.25);
    let look = draw::live::Look { fonts: fonts.clone(), accent, finish, scale: 1.0 };
    eprintln!("sample {:?}", began.elapsed());
    // "at70x40": another width and height.
    let (wide, tall) = args.iter().find_map(|a| a.strip_prefix("at")?.split_once('x')).map_or((95.0, 54.0), |(w, h)| (w.parse().unwrap(), h.parse().unwrap()));
    let set = Set { on: true, wide, tall, ..Set::default() };
    let (w, h, _) = set.points();
    let mut there = Power::default();
    there.step(true, 0.0);
    there.step(true, 9.0);
    if args.iter().any(|a| a == "lines") {
        for (name, lines) in draw::visor::LINES {
            let began = std::time::Instant::now();
            b.rim = Some(draw::visor::rim(&look, lines, (w, h)).into());
            eprintln!("{name} {:?}", began.elapsed());
            save(&visor::compose(&b, &set, there, 0.05, None, 1.0).unwrap(), &folder.join(format!("lines-{name}.png")));
        }
        return;
    }
    b.rim = Some(draw::visor::rim(&look, set.lines, (w, h)).into());
    if args.iter().any(|a| a == "edit") {
        use sc_edge::headset::edit::Edit;
        let mut e = Edit::new(set);
        let pad = |names: &[&str], sticks| sc_edge::pad::Input { buttons: names.iter().fold(0, |a, n| a | sc_edge::buttons::bit(n)), sticks, ..Default::default() };
        for n in 0..sc_edge::headset::edit::ALL {
            // Everything moved a little.
            (0..40).for_each(|_| { e.step(0.01, &pad(&[], [200, 90, 128, 100])); });
            let (title, which, how, keys) = e.words();
            let words = draw::visor::words(&look, title, &which, &how, &keys).into();
            let began = std::time::Instant::now();
            let p = visor::compose(&b, &e.now, there, 0.05, Some(&visor::Moving { spot: e.spot(), words, accent }), 1.0).unwrap();
            eprintln!("{n} {:?} {}x{}", began.elapsed(), p.w, p.h);
            save(&p, &folder.join(format!("edit-{n:02}.png")));
            e.step(0.01, &pad(&["right"], [128; 4]));
        }
        return;
    }
    if args.iter().any(|a| a == "look") {
        use sc_edge::headset::gaze::{Looked, Wish, DOTS};
        let show = |name: &str, looked: &Looked, dot| {
            let began = std::time::Instant::now();
            let (p, places) = visor::laid_out(&b, &set, there, 0.05, None, 1.0, looked, dot).unwrap();
            eprintln!("{name} {:?} {}x{}", began.elapsed(), p.w, p.h);
            save(&p, &folder.join(format!("look-{name}.png")));
            places
        };
        // "film": raw pictures to the standard output, with eyes that go from part to part.
        if args.iter().any(|a| a == "film") {
            use std::io::Write;
            let mut s = sc_edge::headset::stage::Stage::default();
            let mut now = std::time::Instant::now();
            s.rim(draw::visor::rim(&look, set.lines, (w, h)));
            s.setup(set);
            s.drawn(1.35);
            let long = |n: u64| std::time::Duration::from_millis(n);
            s.sample(sample::boxes(&fonts, finish, accent, 1.25 * 1.35), now + long(60_000));
            for n in 0..(17 * 30) {
                now += std::time::Duration::from_micros(33_333);
                if n == 60 {
                    s.try_eyes(now, now + long(13_500));
                }
                s.version(now);
                let f = s.steady().frame(|_| 0.05);
                s.placed(f.places);
                let p = f.picture.unwrap_or(Picture { w, h, rgba: vec![0; w * h * 4] });
                std::io::stdout().write_all(&p.rgba).unwrap();
            }
            return;
        }
        let wish = Wish::default();
        let places = show("none", &Looked::default(), None);
        for (name, n) in [("right", visor::RIGHT), ("left", visor::LEFT), ("cards", visor::CARDS), ("height", visor::HEIGHT)] {
            let mut looked = Looked { times: wish.times, inward: wish.inward, clear: wish.clear, ring: places[n].map(|[x, y, w, h]| [x + w / 2.0, y + h / 2.0]), ..Looked::default() };
            looked.grown[n] = 1.0;
            show(name, &looked, None);
        }
        let bare = sc_edge::headset::stage::Boxes { rim: b.rim.clone(), ..Default::default() };
        let p = visor::laid_out(&bare, &set, there, 0.05, None, 1.0, &Looked::default(), Some((DOTS[2], 0.6))).unwrap().0;
        save(&p, &folder.join("look-dot.png"));
        let lines: Vec<String> = ["The tracker had your gaze 2.2\u{b0} too far to the left and 1.4\u{b0} too far up. SC Edge now makes up for it.", "What is left is 0.4\u{b0} on average.", "For the game's own eye cursor, type these into its console, one by one:", "r_StereoEyeTrackingCalibrationX 0.039", "r_StereoEyeTrackingCalibrationY -0.024", "If the cursor gets worse, turn the signs round."].map(str::to_owned).into();
        save(&draw::visor::note(&look, "Eye check done", &lines), &folder.join("look-note.png"));
        return;
    }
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
        let p = visor::compose(&b, &set, power, 0.2, None, 1.0);
        eprintln!("{when} {:?}", began.elapsed());
        if let Some(p) = p {
            save(&p, &folder.join(format!("visor-{when}.png")));
        }
    }
}
