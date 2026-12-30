//! What you can change without a new version, in the sc-user folder beside the versions' folders:
//! hud.toml (size, colours, which picture goes with which word), icons\\*.png, and my-controls.toml.

use crate::draw::{self, Picture};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// The HUD's size beside what it was before 0.16.
pub const SCALE: f32 = 0.75;

#[derive(Clone, Default)]
pub struct Look {
    pub scale: Option<f32>,
    /// A word in a label, and the picture for it.
    pub icons: BTreeMap<String, String>,
    colours: BTreeMap<String, [u8; 3]>,
    /// The pictures in the icons folder.
    pub pictures: BTreeMap<String, Picture>,
    hide: Option<Vec<String>>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct File {
    scale: Option<f32>,
    icons: BTreeMap<String, String>,
    colours: BTreeMap<String, String>,
    hide: Option<Vec<String>>,
}

/// The modes' own colours, by name.
const MODES: [(&str, [u8; 3]); 7] = [
    ("normal", [86, 214, 255]), ("weapon", [255, 181, 71]), ("aiming", [255, 107, 107]), ("comms", [111, 227, 154]),
    ("tractor", [183, 156, 255]), ("car", [255, 178, 56]), ("alert", [255, 82, 70]),
];

fn rgb(text: &str) -> Option<[u8; 3]> {
    let t = text.trim().trim_start_matches('#');
    if t.len() != 6 || !t.is_ascii() {
        return None;
    }
    let v = u32::from_str_radix(t, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

impl Look {
    pub fn read(text: &str) -> Result<Self, String> {
        let f: File = toml::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let colours = f
            .colours
            .into_iter()
            .map(|(k, v)| rgb(&v).map(|c| (k, c)).ok_or_else(|| format!("\"{v}\" is not a colour like #46e682")))
            .collect::<Result<_, _>>()?;
        let icons = f.icons.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
        Ok(Look { scale: f.scale, icons, colours, pictures: BTreeMap::new(), hide: f.hide })
    }

    pub fn scale(&self) -> f32 {
        self.scale.unwrap_or(SCALE).clamp(0.4, 2.0)
    }

    /// The tiles not to show.
    pub fn hidden(&self) -> Vec<String> {
        self.hide.clone().unwrap_or_else(|| crate::hud::HIDDEN.map(str::to_owned).to_vec())
    }

    pub fn colour(&self, name: &str, otherwise: [u8; 3]) -> [u8; 3] {
        self.colours.get(name).copied().unwrap_or(otherwise)
    }

    /// A mode's colour as you want it.
    pub fn accent(&self, built_in: [u8; 3]) -> [u8; 3] {
        MODES.iter().find(|m| m.1 == built_in).map_or(built_in, |m| self.colour(m.0, built_in))
    }

    /// Reads hud.toml and the pictures. What cannot be read is told and left out.
    pub fn load(user: &Path, mut say: impl FnMut(String)) -> Result<Self, String> {
        let file = user.join("hud.toml");
        let mut look = match std::fs::read_to_string(&file) {
            Ok(text) => Look::read(&text).map_err(|e| format!("{}: {e}", file.display()))?,
            Err(_) => Look::default(),
        };
        for entry in std::fs::read_dir(user.join("icons")).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
                let name = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
                match png_read(&path) {
                    Ok(p) => drop(look.pictures.insert(name, p)),
                    Err(e) => say(format!("{}: {e}", path.display())),
                }
            }
        }
        Ok(look)
    }
}

fn png_read(path: &Path) -> Result<Picture, String> {
    let mut decoder = png::Decoder::new(std::fs::File::open(path).map_err(|e| e.to_string())?);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w > 512 || h > 512 {
        return Err("larger than 512 by 512".to_owned());
    }
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    data.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::GrayscaleAlpha => data.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        other => return Err(format!("a kind of PNG that is not read ({other:?})")),
    };
    Ok(Picture { w, h, rgba })
}

fn png_write(path: &Path, p: &Picture) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(file, p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().and_then(|mut w| w.write_image_data(&p.rgba)).map_err(|e| e.to_string())
}

const HUD_HELP: &str = "# The HUD's look. Saved changes show within a second or two.
# scale = 0.75                  # the whole HUD's size; 1.0 is as it was before 0.16
# hide = [\"lean\", \"crouch\", \"jump\", \"prone\"]   # tiles not shown (the buttons still work); [] shows all
#
# [colours]                     # normal weapon aiming comms tractor car alert med grenade
# med = \"#46e682\"
# grenade = \"#ff8028\"
#
# [icons]                       # a word in a button's label = a picture's name (a file in the icons folder)
# \"pistol\" = \"my-pistol\"
";

const CONTROLS_HELP: &str = "# Your own buttons and waits. They win over sc-controls.toml and carry over into new versions.
# Same form as sc-controls.toml, for example:
#
# [timing]
# hold = 0.6
# latch = 2.0
#
# [[bind]]
# b = \"circle\"
# do = \"key:t\"
# t = \"flashlight\"
# in = [\"foot\"]
";

/// Makes the folder with its two files and the built-in pictures, once; nothing of yours is written over.
pub fn set_up(user: &Path) -> Result<(), String> {
    let icons = user.join("icons");
    let new_icons = !icons.exists();
    std::fs::create_dir_all(&icons).map_err(|e| e.to_string())?;
    for (name, text) in [("hud.toml", HUD_HELP), ("my-controls.toml", CONTROLS_HELP)] {
        if !user.join(name).exists() {
            std::fs::write(user.join(name), text).map_err(|e| e.to_string())?;
        }
    }
    // The built-in pictures to copy from. They are not in the icons folder itself, so that a better built-in
    // one in a new version is not hidden by an old copy.
    let originals = user.join("icons-built-in");
    std::fs::create_dir_all(&originals).map_err(|e| e.to_string())?;
    for name in draw::ART {
        png_write(&originals.join(format!("{name}.png")), &draw::built_in(name, 64))?;
    }
    if new_icons {
        std::fs::write(icons.join("readme.txt"), "Put a PNG here with the name of one in icons-built-in to replace it (up to 512 x 512, with transparency).\r\nWhite takes the mode's colour; other colours stay.\r\n").map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_made_once_and_your_picture_is_read_back() {
        let dir = std::env::temp_dir().join(format!("sc-user-test-{}", std::process::id()));
        set_up(&dir).unwrap();
        std::fs::write(dir.join("hud.toml"), "scale = 0.6\n[colours]\nmed = \"#102030\"").unwrap();
        std::fs::copy(dir.join("icons-built-in/med.png"), dir.join("icons/med.png")).unwrap();
        set_up(&dir).unwrap();
        let look = Look::load(&dir, |e| panic!("{e}")).unwrap();
        assert_eq!((look.scale(), look.colour("med", [0; 3]), look.pictures.len()), (0.6, [16, 32, 48], 1));
        assert!(look.pictures["med"].rgba.iter().any(|&v| v == 255));
        assert!(Look::read("sacle = 1").is_err() && Look::read(HUD_HELP).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
