//! What came with 0.30.0, as a film: the visor, liquid in the rim, finishes, changes, broken parts, instruments.
//! tour [from=0 to=20] > frames, 1280 by 720 at 30 a second as raw RGB; tour at=3.2,8.5 dir=<folder> gives single pictures.
use sc_edge::draw::{self, change, liquid, live::Look, moves, Picture};
use sc_edge::extras::{shows, stage as extra};
use sc_edge::headset::{sample, visor::{self, Power, Set}};
use sc_edge::{fight, overlay, sway};
use std::io::Write;

const W: usize = 1280;
const H: usize = 720;
const STEP: f32 = 1.0 / 30.0;
const FINISHES: [(&str, &str, &str); 3] = [("worn", "keys", "Finish: worn"), ("comic", "ring", "Finish: comic"), ("ink", "orbit", "Finish: ink")];
const CHANGES: [&str; 7] = ["flip", "drop", "glide", "lock", "rise", "lens", "ink"];
const SHOWS: [(&str, f32, &str); 9] = [
    ("arcs", 8.0, "A quantum jump as arcs"), ("names", 5.4, "Large names of places"), ("scales", 4.5, "Rolling scales"), ("spark", 3.6, "A spark from the hit to your hand"), ("holo", 5.0, "Your ship as a hologram"),
    ("far-ring", 5.0, "How far you are seen (an estimate)"), ("thirty", 3.6, "The last thirty seconds of a lost fight"), ("cargo", 4.0, "Run sheet for hauling"), ("mist", 4.6, "Frost on the visor"),
];

fn sky(x: f32, y: f32, t: f32) -> [u8; 3] {
    let x = x + t * 14.0;
    let ridge = 470.0 + 34.0 * (x * 0.0061).sin() + 13.0 * (x * 0.019 + 1.0).sin() + 4.0 * (x * 0.061).sin();
    if y > ridge {
        let k = ((y - ridge) / 260.0).min(1.0);
        return [(74.0 - 44.0 * k) as u8, (64.0 - 38.0 * k) as u8, (66.0 - 36.0 * k) as u8];
    }
    let k = (y / 470.0).clamp(0.0, 1.0);
    let star = ((x as i32).wrapping_mul(7919) + (y as i32).wrapping_mul(104_729)).rem_euclid(2213) == 0 && k < 0.6;
    if star { [190, 200, 220] } else { [(12.0 + 110.0 * k * k) as u8, (18.0 + 84.0 * k * k) as u8, (38.0 + 78.0 * k) as u8] }
}

/// Lays a picture with its middle and bottom there.
fn lay(rgb: &mut [u8], p: &Picture, (mid, edge): (i32, i32), level: f32) {
    let (left, top) = (mid - p.w as i32 / 2, edge - p.h as i32);
    for (n, px) in p.rgba.chunks_exact(4).enumerate() {
        let (x, y) = (left + (n % p.w) as i32, top + (n / p.w) as i32);
        if px[3] == 0 || x < 0 || y < 0 || x >= W as i32 || y >= H as i32 {
            continue;
        }
        let (a, at) = (f32::from(px[3]) / 255.0 * level, (y as usize * W + x as usize) * 3);
        for i in 0..3 {
            rgb[at + i] = (f32::from(px[i]) * a + f32::from(rgb[at + i]) * (1.0 - a)) as u8;
        }
    }
}

/// To another width, each point the mean of what it covers.
fn sized(p: &Picture, w: usize) -> Picture {
    let h = p.h * w / p.w;
    let mut rgba = vec![0; w * h * 4];
    let by = p.w as f32 / w as f32;
    for (n, out) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n % w) as f32 * by, (n / w) as f32 * by);
        let (mut sum, mut all) = ([0.0f32; 4], 0.0);
        for j in 0..3 {
            for i in 0..3 {
                let at = (((y + by * (j as f32 + 0.5) / 3.0) as usize).min(p.h - 1) * p.w + ((x + by * (i as f32 + 0.5) / 3.0) as usize).min(p.w - 1)) * 4;
                let a = f32::from(p.rgba[at + 3]);
                (0..3).for_each(|c| sum[c] += f32::from(p.rgba[at + c]) * a);
                sum[3] += a;
                all += 1.0;
            }
        }
        if sum[3] > 0.0 {
            (0..3).for_each(|c| out[c] = (sum[c] / sum[3]) as u8);
            out[3] = (sum[3] / all) as u8;
        }
    }
    Picture { w, h, rgba }
}

struct Hud {
    fonts: draw::Fonts,
    accent: [u8; 3],
}

impl Hud {
    fn new(class: &str) -> Hud {
        let mut fonts = draw::Fonts::load().unwrap();
        fonts.detail = draw::Detail::Full;
        fonts.maker = draw::maker(class);
        let accent = fonts.maker.map_or([64, 224, 208], |m| m.colour());
        Hud { fonts, accent }
    }

    fn strip(&mut self, design: &str, finish: change::Finish, fighting: bool, rim: bool, wave: &liquid::Wave) -> Picture {
        self.fonts.design = draw::Design::named(design);
        let mut p = sample::panel(liquid::holds(self.fonts.design)).unwrap();
        if fighting {
            fight::trim(&mut p);
        }
        let mut parts = draw::on_screen(&self.fonts, &p, 1.0, draw::WIDTH, false).map(|p| p.map(|p| finish.put(p, 1.0)));
        let levels = p.tanks.map(|t| t.map_or(0.0, |t| f32::from(t.1) / 100.0)).map(|v| (v, v));
        liquid::fill(&mut parts, (self.fonts.design, self.fonts.detail, false), &p.tanks, p.soon, levels, wave, 1.0, 0.0, (finish, rim));
        parts[0].take().unwrap()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let of = |w: &str| args.iter().find_map(|a| a.strip_prefix(w));
    let stills: Vec<f32> = of("at=").map_or_else(Vec::new, |a| a.split(',').map(|v| v.parse().unwrap()).collect());
    let (from, to) = (of("from=").map_or(0.0, |v| v.parse::<f32>().unwrap()), of("to=").map_or(f32::MAX, |v| v.parse::<f32>().unwrap()));
    let mut hud = Hud::new("DRAK_Cutlass_Black");
    let mut other = Hud::new("");
    let glass = change::Finish::Glass;
    let hologram = change::Finish::named("hologram");

    // When each piece begins.
    let visor_long = 9.5;
    let rim_at = visor_long;
    let looks_at = rim_at + 6.0;
    let changes_at = looks_at + 2.4 * FINISHES.len() as f32;
    let broken_at = changes_at + 1.7 * CHANGES.len() as f32;
    let shows_at = broken_at + 4.0;
    let mut starts = Vec::new();
    let mut end = shows_at;
    for s in SHOWS {
        starts.push(end);
        end += s.1;
    }

    let mut boxes = None;
    let mut wave = liquid::Wave::default();
    let plain = hud.strip("cluster", glass, false, false, &wave);
    let fought = hud.strip("cluster", glass, true, false, &wave);
    let finishes: Vec<Picture> = FINISHES.iter().map(|f| other.strip(f.1, change::Finish::named(f.0), false, false, &wave)).collect();
    let mut stage: Option<(usize, extra::Stage, Vec<Option<Picture>>)> = None;
    let mut out = std::io::stdout().lock();
    for n in 0..(end * 30.0) as usize {
        let t = n as f32 * STEP;
        let wanted = (from..to).contains(&t) && (stills.is_empty() || stills.iter().any(|s| (s - t).abs() < 0.017));
        if !wanted && !(rim_at..looks_at).contains(&t) && t < shows_at {
            continue;
        }
        let mut rgb = vec![0u8; if wanted { W * H * 3 } else { 0 }];
        for (n, px) in rgb.chunks_exact_mut(3).enumerate() {
            px.copy_from_slice(&sky((n % W) as f32, (n / W) as f32, t));
        }
        let foot = (W as i32 / 2, H as i32 - 14);
        let mut words = String::new();
        if t < visor_long {
            let mut power = Power::default();
            let (on, off) = (0.9, 7.0);
            words = if t < off { "Helmet on: the visor starts up".into() } else { "Helmet off: it fades".into() };
            if t >= on {
                power.step(true, 0.0);
                power.step(true, t.min(off) - on);
                if t >= off {
                    power.step(false, 0.0);
                    power.step(false, t - off);
                }
                let b = boxes.get_or_insert_with(|| {
                    hud.fonts.design = draw::Design::Cluster;
                    {
                        let look = draw::live::Look { fonts: hud.fonts.clone(), accent: hud.accent, finish: hologram, scale: 1.0 };
                        let set = Set::default();
                        let (w, h, _) = set.points();
                        sc_edge::headset::stage::Boxes { rim: Some(draw::visor::rim(&look, set.lines, (w, h)).into()), ..sample::boxes(&hud.fonts, hologram, hud.accent, 1.25) }
                    }
                });
                if let Some(p) = visor::compose(b, &Set { on: true, ..Set::default() }, power, 0.2, None, 1.0) {
                    let p = sized(&p, W);
                    lay(&mut rgb, &p, (W as i32 / 2, H as i32 / 2 + p.h as i32 / 2), 1.0);
                }
            }
        } else if t < looks_at {
            words = "Liquid in the rim only".into();
            let a = t - rim_at;
            sway::set(0.9 * (a * 1.7).sin() * (1.0 - a / 7.0), 0.0, 0.0);
            wave.step(STEP);
            if wanted {
                lay(&mut rgb, &hud.strip("cluster", glass, false, true, &wave), foot, 1.0);
            }
        } else if t < changes_at {
            let k = ((t - looks_at) / 2.4) as usize;
            words = FINISHES[k].2.into();
            lay(&mut rgb, &finishes[k], foot, 1.0);
        } else if t < broken_at {
            let k = ((t - changes_at) / 1.7) as usize;
            let c = change::Change::named(CHANGES[k]);
            let a = (t - changes_at - k as f32 * 1.7 - 0.5) / c.lasts();
            words = format!("Change: {}", CHANGES[k]);
            let (old, new) = if k % 2 == 0 { (&plain, &fought) } else { (&fought, &plain) };
            let p = if a <= 0.0 { old.clone() } else if a >= 1.0 { new.clone() } else { c.step(old, new, a, hud.accent) };
            lay(&mut rgb, &p, foot, 1.0);
        } else if t < shows_at {
            words = "The HUD cracks where the ship is broken".into();
            let a = t - broken_at - 0.8;
            let k = if a < 1.9 { (a / 0.16).clamp(0.0, 1.0) } else { (1.0 - (a - 1.9) / 0.35).max(0.0) };
            lay(&mut rgb, &moves::cracked(&plain, k, 5, hud.accent), foot, 1.0);
        } else {
            let k = starts.iter().rposition(|s| *s <= t).unwrap();
            let (name, _, said) = SHOWS[k];
            let a = f64::from(t - starts[k]);
            words = said.into();
            if stage.as_ref().is_none_or(|s| s.0 != k) {
                let look = Look { fonts: hud.fonts.clone(), accent: hud.accent, finish: hologram, scale: 1.0 };
                stage = Some((k, extra::Stage::new(extra::How { look, headset: None, screen: (W, H) }), vec![None; extra::BOXES]));
            }
            let (_, s, last) = stage.as_mut().unwrap();
            let (turn, lift) = shows::turn(name, a).unwrap_or_default();
            sway::set(turn, 0.0, lift);
            s.told(shows::scene(name, a).unwrap_or_default());
            for (to, new) in last.iter_mut().zip(s.step(STEP)) {
                if let Some(new) = new {
                    *to = new;
                }
            }
            if wanted {
                let slots = [(extra::MIST, overlay::MIST), (extra::CARDS, overlay::CARDS), (extra::NAME, overlay::TITLE), (extra::ARCS, overlay::ARCS), (extra::SIDE, overlay::SIDE), (extra::LAMPS, overlay::LAMPS), (extra::SCALES, overlay::SCALES), (extra::AIM, overlay::AIM), (extra::TAPE, overlay::TAPE)];
                for (n, slot) in slots {
                    if let Some(p) = &last[n] {
                        let p = if n == extra::MIST { sized(p, W) } else { p.clone() };
                        let at = overlay::unmoved(slot, "bottom", overlay::Stand::Whole, (W as i32, H as i32), (p.w as i32, p.h as i32), 0);
                        // The cards hang from their top, the rest stands on its foot.
                        lay(&mut rgb, &p, if n == extra::CARDS { (at.0, at.1 + p.h as i32) } else { at }, 1.0);
                    }
                }
                lay(&mut rgb, &plain, foot, 1.0);
            }
        }
        if !wanted {
            continue;
        }
        let said = draw::boxed(&hud.fonts, &words, false, 1.25);
        // The names of places stand at the top themselves.
        lay(&mut rgb, &said, (if words == SHOWS[1].2 { said.w as i32 / 2 + 24 } else { W as i32 / 2 }, said.h as i32 + 42), 0.95);
        if stills.is_empty() {
            out.write_all(&rgb).unwrap();
        } else {
            let file = std::fs::File::create(std::path::Path::new(of("dir=").unwrap()).join(format!("tour-{t:05.1}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), W as u32, H as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&rgb).unwrap();
        }
    }
    eprintln!("{end} s long");
}
