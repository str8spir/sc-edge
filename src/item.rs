//! What the held item is, from its class name in Game.log.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Empty,
    Pistol,
    Smg,
    Rifle,
    Lmg,
    Shotgun,
    Sniper,
    Launcher,
    Railgun,
    /// Looks like a gun, but of no known type.
    Gun,
    Medical,
    Tractor,
    Salvage,
    Mining,
    Cutter,
    Extinguisher,
    /// A multi-tool with no known head.
    Tool,
    Melee,
    Grenade,
    /// A med pen or the like.
    Injector,
    /// Food, magazines, boxes, grenades, pens: nothing for the trigger.
    Other,
}

impl Kind {
    pub fn is_gun(self) -> bool {
        use Kind::*;
        matches!(self, Pistol | Smg | Rifle | Lmg | Shotgun | Sniper | Launcher | Railgun | Gun)
    }

    /// A tool with a beam, which fires no rounds.
    pub fn beams(self) -> bool {
        use Kind::*;
        matches!(self, Tractor | Salvage | Mining | Cutter | Extinguisher)
    }

    pub fn name(self) -> &'static str {
        use Kind::*;
        match self {
            Empty => "empty hand",
            Pistol => "pistol",
            Smg => "SMG",
            Rifle => "rifle",
            Lmg => "machine gun",
            Shotgun => "shotgun",
            Sniper => "sniper rifle",
            Launcher => "launcher",
            Railgun => "railgun",
            Gun => "gun (unknown type)",
            Medical => "medical gun",
            Tractor => "tractor beam",
            Salvage => "salvage / repair tool",
            Mining => "mining tool",
            Cutter => "cutter",
            Extinguisher => "fire extinguisher",
            Tool => "multi-tool",
            Melee => "knife",
            Grenade => "grenade",
            Injector => "med pen",
            Other => "other item",
        }
    }
}

/// `module` is the class of the head fitted to a multi-tool, if the log named one.
pub fn classify(class: &str, module: Option<&str>) -> Kind {
    let c = class.to_ascii_lowercase();
    let parts: Vec<&str> = c.split('_').collect();
    let has = |p: &str| parts.contains(&p);
    if c.is_empty() || c == "default" {
        return Kind::Empty;
    }
    if (has("gren") || has("grenade")) && !has("mag") && !has("ammo") && !has("glauncher") {
        return Kind::Grenade;
    }
    if (c.starts_with("crlf_consumable") || c.starts_with("rrs_consumable")) && !has("vial") {
        return Kind::Injector;
    }
    // Parts and refills carry the name of what they belong to.
    if ["mag", "vial", "resource", "consumable", "ammo", "module", "optics", "barrel", "ubarrel"].iter().any(|p| has(p)) {
        return Kind::Other;
    }
    if has("medgun") {
        return Kind::Medical;
    }
    if has("multitool") {
        // The tool's own name can say its head ("..._default_salvage_repair"); the fitted one counts more.
        return module.and_then(head).or_else(|| head(&c)).unwrap_or(Kind::Tool);
    }
    if c.contains("tractor") {
        return Kind::Tractor;
    }
    if has("extinguisher") {
        return Kind::Extinguisher;
    }
    if has("melee") {
        return Kind::Melee;
    }
    if c.starts_with("apar_special_ballistic_01") {
        return Kind::Railgun;
    }
    // Weapon names are <maker>_<type>_..., so only the second part counts: armour can hold such words later on.
    match parts.get(1).copied().unwrap_or("") {
        "pistol" => Kind::Pistol,
        "smg" => Kind::Smg,
        "rifle" | "carbine" => Kind::Rifle,
        "lmg" | "hmg" => Kind::Lmg,
        "shotgun" => Kind::Shotgun,
        "sniper" => Kind::Sniper,
        "glauncher" | "launcher" | "special" => Kind::Launcher,
        "salvage" => Kind::Salvage,
        _ if has("ballistic") || has("energy") => Kind::Gun,
        _ => Kind::Other,
    }
}

fn head(class: &str) -> Option<Kind> {
    let c = class.to_ascii_lowercase();
    [("tractor", Kind::Tractor), ("healing", Kind::Medical), ("salvage", Kind::Salvage), ("mining", Kind::Mining), ("cutter", Kind::Cutter)]
        .into_iter()
        .find_map(|(word, kind)| c.contains(word).then_some(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_class_names() {
        for (class, module, kind) in [
            ("behr_rifle_ballistic_03_tint03", None, Kind::Rifle),
            ("none_rifle_multi_01", None, Kind::Rifle),
            ("behr_sniper_ballistic_01", None, Kind::Sniper),
            ("klwe_pistol_energy_01", None, Kind::Pistol),
            ("volt_lmg_energy_01", None, Kind::Lmg),
            ("apar_hmg_ballistic_01", None, Kind::Lmg),
            ("gmni_smg_ballistic_01", None, Kind::Smg),
            ("behr_shotgun_ballistic_01", None, Kind::Shotgun),
            ("behr_glauncher_ballistic_01", None, Kind::Launcher),
            ("apar_special_ballistic_01", None, Kind::Railgun),
            ("apar_special_ballistic_02", None, Kind::Launcher),
            ("newb_blaster_energy_01", None, Kind::Gun),
            ("crlf_medgun_01_red01", None, Kind::Medical),
            ("grin_tractor_01_msn_rwd01", None, Kind::Tractor),
            ("grin_salvage_01", None, Kind::Salvage),
            ("grin_multitool_01_orange01", Some("grin_multitool_01_tractorbeam"), Kind::Tractor),
            ("grin_multitool_01_orange01", Some("grin_multitool_01_healing"), Kind::Medical),
            ("grin_multitool_01_orange01", Some("grin_multitool_01_mining"), Kind::Mining),
            ("grin_multitool_01_orange01", Some("grin_multitool_01_cutter"), Kind::Cutter),
            ("grin_multitool_01_default_salvage_repair", None, Kind::Salvage),
            ("grin_multitool_01_default_salvage_repair", Some("grin_multitool_01_tractorbeam"), Kind::Tractor),
            ("grin_multitool_01_red01", None, Kind::Tool),
            ("kegr_fire_extinguisher_01", None, Kind::Extinguisher),
            ("utfl_melee_01", None, Kind::Melee),
            ("Default", None, Kind::Empty),
            // Parts, refills and things that are only carried.
            ("behr_rifle_ballistic_03_mag", None, Kind::Other),
            ("grin_multitool_resource_salvage_repair_01_filled", None, Kind::Other),
            ("crlf_medgun_vial_01", None, Kind::Other),
            ("crlf_consumable_healing_01", None, Kind::Injector),
            ("behr_gren_frag_01", None, Kind::Grenade),
            ("FPS_Consumable_HardDrive_Generic", None, Kind::Other),
            ("Drink_bottle_smoothie_02_a", None, Kind::Other),
        ] {
            assert_eq!(classify(class, module), kind, "{class} with {module:?}");
        }
    }
}
