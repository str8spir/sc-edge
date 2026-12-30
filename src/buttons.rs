//! Every button of the DualSense Edge, and where it sits in the pad's report.

pub const NAMES: [(&str, &str); 31] = [
    ("cross", "Cross"), ("circle", "Circle"), ("square", "Square"), ("triangle", "Triangle"),
    ("l1", "L1"), ("r1", "R1"), ("l2", "L2"), ("r2", "R2"),
    ("create", "Create"), ("options", "Options"), ("l3", "L3"), ("r3", "R3"),
    ("ps", "PS"), ("touchpad", "Touchpad"), ("mute", "Mute"),
    ("fn-left", "Fn L"), ("fn-right", "Fn R"), ("back-left", "Back L"), ("back-right", "Back R"),
    ("up", "D-pad up"), ("down", "D-pad down"), ("left", "D-pad left"), ("right", "D-pad right"),
    ("ls-up", "L stick up"), ("ls-down", "L stick down"), ("ls-left", "L stick left"), ("ls-right", "L stick right"),
    ("rs-up", "R stick up"), ("rs-down", "R stick down"), ("rs-left", "R stick left"), ("rs-right", "R stick right"),
];

/// A set of buttons, one bit for each of `NAMES`.
pub type Buttons = u32;

pub fn named(name: &str) -> Option<usize> {
    NAMES.iter().position(|(n, _)| n.eq_ignore_ascii_case(name.trim()))
}

pub fn bit(name: &str) -> Buttons {
    named(name).map_or(0, |i| 1 << i)
}

pub fn each(set: Buttons) -> impl Iterator<Item = usize> {
    (0..NAMES.len()).filter(move |i| set & (1 << i) != 0)
}

pub fn label(set: Buttons) -> String {
    each(set).map(|i| NAMES[i].1).collect::<Vec<_>>().join(" + ")
}

/// The buttons in a full report of the pad. The short Bluetooth one has none of the Edge's own.
pub fn read(r: &[u8], bluetooth: bool) -> Option<Buttons> {
    let at = match (r.first()?, bluetooth) {
        (0x31, true) => 2,
        (0x01, false) if r.len() >= 11 => 1,
        _ => return None,
    };
    let b = r.get(at + 7..at + 10)?;
    let mut set = 0u32;
    let mut put = |on: bool, name: &str| {
        if on {
            set |= bit(name);
        }
    };
    put(b[0] & 0x10 != 0, "square");
    put(b[0] & 0x20 != 0, "cross");
    put(b[0] & 0x40 != 0, "circle");
    put(b[0] & 0x80 != 0, "triangle");
    let hat = b[0] & 0x0F;
    put(matches!(hat, 7 | 0 | 1), "up");
    put(matches!(hat, 1..=3), "right");
    put(matches!(hat, 3..=5), "down");
    put(matches!(hat, 5..=7), "left");
    for (i, name) in ["l1", "r1", "l2", "r2", "create", "options", "l3", "r3"].iter().enumerate() {
        put(b[1] & (1 << i) != 0, name);
    }
    for (bits, name) in [(0x01, "ps"), (0x02, "touchpad"), (0x04, "mute"), (0x10, "fn-left"), (0x20, "fn-right"), (0x40, "back-left"), (0x80, "back-right")] {
        put(b[2] & bits != 0, name);
    }
    // A stick counts as a direction when pushed most of the way.
    for (i, stick) in ["ls", "rs"].iter().enumerate() {
        let (x, y) = (r[at + 2 * i], r[at + 2 * i + 1]);
        put(x < 48, &format!("{stick}-left"));
        put(x > 208, &format!("{stick}-right"));
        put(y < 48, &format!("{stick}-up"));
        put(y > 208, &format!("{stick}-down"));
    }
    Some(set)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(bluetooth: bool, hat: u8, b1: u8, b2: u8) -> Vec<u8> {
        let mut r = vec![0; if bluetooth { 78 } else { 64 }];
        r[0] = if bluetooth { 0x31 } else { 0x01 };
        let at = if bluetooth { 2 } else { 1 };
        r[at..at + 4].fill(128);
        (r[at + 7], r[at + 8], r[at + 9]) = (hat, b1, b2);
        r
    }

    #[test]
    fn the_edge_buttons_over_both_ways() {
        for bt in [true, false] {
            assert_eq!(read(&report(bt, 8, 0, 0), bt), Some(0));
            assert_eq!(read(&report(bt, 8, 0, 0x10), bt), Some(bit("fn-left")));
            assert_eq!(read(&report(bt, 8 | 0x20, 0x01, 0xA0), bt), Some(bit("cross") | bit("l1") | bit("fn-right") | bit("back-right")));
            assert_eq!(read(&report(bt, 1, 0x10, 0), bt), Some(bit("up") | bit("right") | bit("create")));
        }
        assert_eq!(read(&[0x01; 10], true), None, "the short report says nothing");
    }
}
