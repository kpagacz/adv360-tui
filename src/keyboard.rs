//! Physical keys of the Advantage360 and what they do out of the box.
//!
//! Position tokens come from Appendix A of Kinesis' Direct Programming Guide,
//! default actions from section 5.6 of the user's manual.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Base,
    Keypad,
    Fn1,
    Fn2,
    Fn3,
}

impl Layer {
    pub const ALL: [Layer; 5] = [
        Layer::Base,
        Layer::Keypad,
        Layer::Fn1,
        Layer::Fn2,
        Layer::Fn3,
    ];

    /// The header that starts this layer in a layout file.
    pub fn header(self) -> &'static str {
        match self {
            Layer::Base => "<base>",
            Layer::Keypad => "<keypad>",
            Layer::Fn1 => "<function1>",
            Layer::Fn2 => "<function2>",
            Layer::Fn3 => "<function3>",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Layer::Base => "Base",
            Layer::Keypad => "Keypad",
            Layer::Fn1 => "Fn1",
            Layer::Fn2 => "Fn2",
            Layer::Fn3 => "Fn3",
        }
    }

    pub fn from_header(text: &str) -> Option<Layer> {
        Layer::ALL
            .into_iter()
            .find(|l| l.header().eq_ignore_ascii_case(text.trim()))
    }
}

/// A key, placed on a grid of key-sized cells. Columns 0-6 are the left
/// module, 8-14 the right one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub pos: &'static str,
    pub col: u16,
    pub row: u16,
    pub height: u16,
}

/// The one key that cannot be reprogrammed.
pub const SMARTSET: &str = "ss";

const fn k(pos: &'static str, col: u16, row: u16) -> Key {
    Key { pos, col, row, height: 1 }
}

const fn tall(pos: &'static str, col: u16, row: u16) -> Key {
    Key { pos, col, row, height: 2 }
}

#[rustfmt::skip]
pub const KEYS: &[Key] = &[
    // Left module
    k("eql", 0, 0), k("1", 1, 0), k("2", 2, 0), k("3", 3, 0), k("4", 4, 0), k("5", 5, 0), k("kp", 6, 0),
    k("tab", 0, 1), k("q", 1, 1), k("w", 2, 1), k("e", 3, 1), k("r", 4, 1), k("t", 5, 1), k("hk1", 6, 1),
    k("esc", 0, 2), k("a", 1, 2), k("s", 2, 2), k("d", 3, 2), k("f", 4, 2), k("g", 5, 2), k("hk2", 6, 2),
    k("lshf", 0, 3), k("z", 1, 3), k("x", 2, 3), k("c", 3, 3), k("v", 4, 3), k("b", 5, 3),
    k("lfn", 0, 4), k("grav", 1, 4), k("caps", 2, 4), k("left", 3, 4), k("rght", 4, 4),
    // Left thumb cluster
    k("lctr", 5, 4), k("lalt", 6, 4),
    tall("bspc", 4, 5), tall("del", 5, 5), k("home", 6, 5), k("end", 6, 6),
    // Right module
    k(SMARTSET, 8, 0), k("6", 9, 0), k("7", 10, 0), k("8", 11, 0), k("9", 12, 0), k("0", 13, 0), k("hyph", 14, 0),
    k("hk3", 8, 1), k("y", 9, 1), k("u", 10, 1), k("i", 11, 1), k("o", 12, 1), k("p", 13, 1), k("bsls", 14, 1),
    k("hk4", 8, 2), k("h", 9, 2), k("j", 10, 2), k("k", 11, 2), k("l", 12, 2), k("scol", 13, 2), k("apos", 14, 2),
    k("n", 9, 3), k("m", 10, 3), k("comm", 11, 3), k("perd", 12, 3), k("fsls", 13, 3), k("rshf", 14, 3),
    k("up", 10, 4), k("down", 11, 4), k("obrk", 12, 4), k("cbrk", 13, 4), k("rfn", 14, 4),
    // Right thumb cluster
    k("rwin", 8, 4), k("rctr", 9, 4),
    k("pgup", 8, 5), k("pgdn", 8, 6), tall("ent", 9, 5), tall("spc", 10, 5),
    // Optional foot pedal
    k("pedl", 14, 6),
];

pub fn key_index(pos: &str) -> Option<usize> {
    KEYS.iter().position(|k| k.pos.eq_ignore_ascii_case(pos))
}

/// Human name for a physical key whose token isn't also an action token.
pub fn position_name(pos: &str) -> String {
    match pos {
        "kp" => "Keypad layer key".into(),
        "lfn" => "Left Fn key".into(),
        "rfn" => "Right Fn key".into(),
        "hk1" => "Hotkey 1".into(),
        "hk2" => "Hotkey 2".into(),
        "hk3" => "Hotkey 3".into(),
        "hk4" => "Hotkey 4".into(),
        "pedl" => "Foot pedal".into(),
        SMARTSET => "SmartSet key".into(),
        other => crate::actions::name(other),
    }
}

/// The action a key performs with no remap, or `None` if it does nothing.
pub fn default_action(layer: Layer, pos: &'static str) -> Option<&'static str> {
    match pos {
        "hk1" | "hk2" | "hk3" | "hk4" | "pedl" => return None,
        "lfn" | "rfn" => return Some("fn1s"),
        "kp" if layer == Layer::Keypad => return Some("deft"),
        "kp" => return Some("keyt"),
        _ => {}
    }
    Some(match layer {
        Layer::Base => pos,
        Layer::Keypad => match pos {
            "7" => "nmlk",
            "8" => "kp=",
            "9" => "kp/",
            "0" => "kp*",
            "u" => "kp7",
            "i" => "kp8",
            "o" => "kp9",
            "p" => "kp-",
            "j" => "kp4",
            "k" => "kp5",
            "l" => "kp6",
            "scol" => "kp+",
            "m" => "kp1",
            "comm" => "kp2",
            "perd" => "kp3",
            "fsls" => "kpen",
            "obrk" => "kp.",
            "spc" => "kp0",
            _ => pos,
        },
        Layer::Fn1 | Layer::Fn2 | Layer::Fn3 => match pos {
            "eql" => "f1",
            "1" => "f2",
            "2" => "f3",
            "3" => "f4",
            "4" => "f5",
            "5" => "f6",
            "6" => "f7",
            "7" => "f8",
            "8" => "f9",
            "9" => "f10",
            "0" => "f11",
            "hyph" => "f12",
            _ => pos,
        },
    })
}

#[derive(Clone, Copy, Debug)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// The closest key in a direction, strongly preferring the same row or column.
pub fn neighbour(from: usize, dir: Direction) -> Option<usize> {
    let gap = |a0: u16, a1: u16, b0: u16, b1: u16| -> u16 {
        if b0 >= a1 {
            b0 - a1 + 1
        } else if a0 >= b1 {
            a0 - b1 + 1
        } else {
            0
        }
    };
    let a = KEYS[from];
    KEYS.iter()
        .enumerate()
        .filter(|(_, b)| match dir {
            Direction::Up => b.row + b.height <= a.row,
            Direction::Down => b.row >= a.row + a.height,
            Direction::Left => b.col < a.col,
            Direction::Right => b.col > a.col,
        })
        .min_by_key(|(_, b)| {
            let dx = gap(a.col, a.col + 1, b.col, b.col + 1);
            let dy = gap(a.row, a.row + a.height, b.row, b.row + b.height);
            match dir {
                Direction::Up | Direction::Down => dy + 4 * dx,
                Direction::Left | Direction::Right => dx + 20 * dy,
            }
        })
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn keys_are_unique_and_do_not_overlap() {
        let mut tokens = HashSet::new();
        let mut cells = HashSet::new();
        for key in KEYS {
            assert!(tokens.insert(key.pos), "duplicate {}", key.pos);
            for row in key.row..key.row + key.height {
                assert!(cells.insert((key.col, row)), "overlap at {}", key.pos);
            }
        }
        // 76 keys plus the foot pedal.
        assert_eq!(KEYS.len(), 77);
    }

    #[test]
    fn every_default_is_a_known_action() {
        for layer in Layer::ALL {
            for key in KEYS {
                if let Some(action) = default_action(layer, key.pos) {
                    assert!(crate::actions::find(action).is_some(), "{action}");
                }
            }
        }
    }

    #[test]
    fn every_key_is_reachable_with_arrows() {
        let mut seen = HashSet::from([0usize]);
        let mut queue = vec![0usize];
        while let Some(i) = queue.pop() {
            for dir in [Direction::Up, Direction::Down, Direction::Left, Direction::Right] {
                if let Some(n) = neighbour(i, dir)
                    && seen.insert(n)
                {
                    queue.push(n);
                }
            }
        }
        let missed: Vec<_> = (0..KEYS.len())
            .filter(|i| !seen.contains(i))
            .map(|i| KEYS[i].pos)
            .collect();
        assert!(missed.is_empty(), "unreachable: {missed:?}");
    }
}
