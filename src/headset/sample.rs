//! A visor filled with examples, to set its size and place without the game.

use super::stage::Boxes;
use crate::draw::{self, change::Finish, liquid, live::Look, visor, Fonts, Parts};
use crate::extras::{shows, stage as extra};
use crate::hud::{self, Facts, Hud, Panel};
use crate::live;
use crate::map::{self, Context, Mapper, Place};
use crate::pad::Input;

/// The HUD in the seat of a ship, all well.
pub fn panel(tanks: bool) -> Option<Panel> {
    let mut m = Mapper::new(map::read(map::OWN).ok()?);
    let mut screen = Hud::default();
    let place = Place { context: Context::Ship, tags: vec!["flying"], ..Default::default() };
    let mut p = None;
    for n in 0..30 {
        let t = 1.0 + f64::from(n) * 0.02;
        m.step(t, &Input { sticks: [128; 4], ..Default::default() }, place.clone());
        p = Some(screen.step(t, 0, &m, true, false));
    }
    let mut p = p?;
    let on = Some(true);
    hud::mark(&mut p, &Facts { lights: on, engines: on, guns: on, shields: on, power: on, decoys: Some(24), noise: Some(4), nav: Some(false), faces: vec![90, 100, 100, 60], tanks: if tanks { [Some(("Hydrogen", 72)), Some(("Quantum", 44))] } else { [None; 2] }, ..Facts::default() });
    p.status = "EDGE OK".into();
    Some(Panel { pops: Vec::new(), steps: None, bars: Vec::new(), beat: true, ..p })
}

/// `scale` is the headset's. The lines are not among it: they go by the visor's own shape.
pub fn boxes(fonts: &Fonts, finish: Finish, accent: [u8; 3], scale: f32) -> Boxes {
    let look = Look { fonts: fonts.clone(), accent, finish, scale };
    let holds = liquid::holds(fonts.design);
    let split = fonts.design != draw::Design::Rails;
    let parts = panel(holds).map_or_else(Parts::default, |p| {
        let mut parts = draw::on_screen(fonts, &p, scale, draw::WIDTH, split).map(|p| p.map(|p| finish.put(p, scale)));
        let levels = p.tanks.map(|t| t.map_or(0.0, |t| f32::from(t.1) / 100.0)).map(|v| (v, v));
        liquid::fill(&mut parts, (fonts.design, fonts.detail, split), &p.tanks, p.soon, levels, &liquid::Wave::default(), scale, 0.0, (finish, false));
        parts
    });
    let mut craft = live::Stage::new(live::How { look: look.clone(), rest: None, moves: false, headset: None });
    craft.told(live::Now { pull: None, ..live::sample(&live::Wishes { craft: Some(true), height: Some(5_000.0), pull_up: false, soon: false }, holds) });
    let mut b = Boxes { parts: parts.map(|p| p.map(Into::into)), rim: None, heading: Some(visor::heading(&look, 74.0).into()), ..Boxes::default() };
    let mut extras = extra::Stage::new(extra::How { look, headset: None, screen: (extra::BOXES, extra::BOXES) });
    let mut scene = shows::scene("cargo", 3.0).unwrap_or_default();
    for name in ["holo", "far-ring"] {
        scene.side.extend(shows::scene(name, 2.0).unwrap_or_default().side);
    }
    extras.told(scene);
    for _ in 0..20 {
        for (to, new) in b.live.iter_mut().zip(craft.step(0.1)) {
            if let Some(new) = new {
                *to = new.map(Into::into);
            }
        }
        for (to, new) in b.extras.iter_mut().zip(extras.step(0.1)) {
            if let Some(new) = new {
                *to = new.map(Into::into);
            }
        }
    }
    b
}
