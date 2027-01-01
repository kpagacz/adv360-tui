//! Every action the SmartSet engine supports, from Kinesis' token list
//! (version 3-31-23).

use std::sync::LazyLock;

#[derive(Debug)]
pub struct Action {
    pub token: String,
    /// What to print on the key. At most four characters.
    pub label: String,
    pub name: String,
    pub group: &'static str,
}

/// token | label | name
#[rustfmt::skip]
const NAMED: &[(&str, &[&str])] = &[
    ("Editing", &[
        "ent|Entr|Enter", "esc|Esc|Escape", "bspc|Bksp|Backspace", "tab|Tab|Tab", "spc|Spc|Space",
        "del|Del|Delete", "ins|Ins|Insert", "caps|Caps|Caps Lock",
    ]),
    ("Modifiers", &[
        "lctr|LCtl|Left Ctrl", "lshf|LSft|Left Shift", "lalt|LAlt|Left Alt", "lwin|LWin|Left Super / Win / Cmd",
        "rctr|RCtl|Right Ctrl", "rshf|RSft|Right Shift", "ralt|RAlt|Right Alt (AltGr)", "rwin|RWin|Right Super / Win / Cmd",
        "hypr|Hypr|Hyper", "meh|Meh|Meh",
    ]),
    ("Symbols", &[
        "hyph|-|- and _ (hyphen)", "eql|=|= and + (equals)", "obrk|[|[ and { (open bracket)", "cbrk|]|] and } (close bracket)",
        "bsls|\\|\\ and | (backslash)", "scol|;|; and : (semicolon)", "apos|'|' and \" (apostrophe)",
        "grav|`|` and ~ (grave, backtick)", "comm|,|, and < (comma)", "perd|.|. and > (period, dot)",
        "fsls|/|/ and ? (slash)", "int#|i#|Non-US # and ~", "int\\|i\\|Non-US \\ and | (ISO key)",
    ]),
    ("Navigation", &[
        "left|←|Left Arrow", "rght|→|Right Arrow", "up|↑|Up Arrow", "down|↓|Down Arrow",
        "home|Home|Home", "end|End|End", "pgup|PgUp|Page Up", "pgdn|PgDn|Page Down",
    ]),
    ("Layers", &[
        "defs|BasH|Base layer while held", "deft|BasT|Base layer toggle",
        "keys|KpH|Keypad layer while held", "keyt|KpT|Keypad layer toggle",
        "fn1s|Fn1H|Fn1 layer while held", "fn1t|Fn1T|Fn1 layer toggle",
        "fn2s|Fn2H|Fn2 layer while held", "fn2t|Fn2T|Fn2 layer toggle",
        "fn3s|Fn3H|Fn3 layer while held", "fn3t|Fn3T|Fn3 layer toggle",
    ]),
    ("Media", &[
        "mute|Mute|Mute", "vol+|Vol+|Volume Up", "vol-|Vol-|Volume Down", "plpa|Pl/P|Play / Pause",
        "next|Next|Next Track", "prev|Prev|Previous Track", "play|Play|Play", "cpau|Paus|Pause playback",
        "stop|Stop|Stop playback", "fwrd|Fwd|Fast Forward", "rewd|Rew|Rewind", "recr|Rec|Record",
        "ejct|Ejct|Eject", "ranp|Rand|Random Play", "plsk|Pl/S|Play / Skip", "mmut|MicM|Microphone Mute",
        "calc|Calc|Calculator",
    ]),
    ("Mouse", &[
        "lmou|MsL|Left Click", "rmou|MsR|Right Click", "mmou|MsM|Middle Click",
        "4mou|Ms4|Mouse Button 4", "5mou|Ms5|Mouse Button 5",
        "sumo|Scr↑|Scroll Up", "sdmo|Scr↓|Scroll Down",
        "moul|Ms←|Move Mouse Left", "mour|Ms→|Move Mouse Right", "mouu|Ms↑|Move Mouse Up", "moud|Ms↓|Move Mouse Down",
    ]),
    ("System", &[
        "prnt|PrSc|Print Screen", "sclk|ScLk|Scroll Lock", "paus|Paus|Pause / Break", "app|Menu|Application / Menu",
        "powr|Powr|Power",
    ]),
    ("Number pad", &[
        "nmlk|NmLk|Num Lock", "kp/|k/|Keypad /", "kp*|k*|Keypad *", "kp-|k-|Keypad -", "kp+|k+|Keypad +",
        "kpen|kEnt|Keypad Enter", "kp.|k.|Keypad . / Delete", "kp=|k=|Keypad =",
    ]),
    ("Keyboard", &[
        "null|--|Nothing (disable key)", "ss|⚙|SmartSet key", "mstp|MStp|Stop Macro Playback",
        "ledt|LED|LEDs On / Off", "led+|LED+|LED Brightness Up", "led-|LED-|LED Brightness Down",
    ]),
    ("Modifier combos", &[
        "caws|CAWS|Ctrl + Alt + Win + Shift", "xaws|CAW|Ctrl + Alt + Win", "cxws|CWS|Ctrl + Win + Shift",
        "caxs|CAS|Ctrl + Alt + Shift", "cawx|AWS|Alt + Win + Shift", "caxx|C+A|Ctrl + Alt", "cxwx|C+W|Ctrl + Win",
        "cxxs|C+S|Ctrl + Shift", "xawx|A+W|Alt + Win", "xaxs|A+S|Alt + Shift", "xxws|W+S|Win + Shift",
    ]),
];

/// Rarely used HID keys, whose tokens are `kh` plus the usage id.
const HID: &str = "74 Execute|75 Help|76 Menu|77 Select|78 Stop|79 Again|7A Undo|7B Cut|7C Copy|7D Paste|7E Find|\
7F Mute|80 Volume Up|81 Volume Down|82 Locking Caps|83 Locking Num|84 Locking Scroll|85 Keypad Comma|\
86 Keypad Equal Sign|99 Alternate Erase|9A SysReq/Attention|9B Cancel|9C Clear|9D Prior|9E Return|9F Separator|\
A0 Out|A1 Oper|A2 Clear/Again|A3 CrSel/Props|A4 ExSel|B0 Keypad 00|B1 Keypad 000|B2 Thousands Separator|\
B3 Decimal Separator|B4 Currency Unit|B5 Currency Sub-unit|B6 Keypad (|B7 Keypad )|B8 Keypad {|B9 Keypad }|\
BA Keypad Tab|BB Keypad Backspace|BC Keypad A|BD Keypad B|BE Keypad C|BF Keypad D|C0 Keypad E|C1 Keypad F|\
C2 Keypad XOR|C3 Keypad ^|C4 Keypad %|C5 Keypad <|C6 Keypad >|C7 Keypad &|C8 Keypad &&|CA Keypad double pipe|\
CB Keypad :|CC Keypad #|CD Keypad Space|CE Keypad @|CF Keypad !|D0 Memory Store|D1 Memory Recall|D2 Memory Clear|\
D3 Memory Add|D4 Memory Subtract|D5 Memory Multiply|D6 Memory Divide|D7 Keypad +/-|D8 Keypad Clear|\
D9 Keypad Clear Entry|DA Keypad Binary|DB Keypad Octal|DC Keypad Decimal|DD Keypad Hexadecimal";

pub static ACTIONS: LazyLock<Vec<Action>> = LazyLock::new(|| {
    let mut all = Vec::new();
    let mut add = |token: String, label: String, name: String, group| {
        all.push(Action { token, label, name, group });
    };
    for c in 'a'..='z' {
        add(c.into(), c.to_uppercase().collect(), c.to_uppercase().collect(), "Letters");
    }
    for (c, shifted) in "1234567890".chars().zip("!@#$%^&*()".chars()) {
        add(c.into(), c.into(), format!("{c} and {shifted}"), "Numbers");
    }
    for (group, entries) in NAMED {
        for entry in *entries {
            // Names may themselves contain '|', so only split off two fields.
            let mut parts = entry.splitn(3, '|');
            let mut next = || parts.next().expect("token|label|name").to_string();
            add(next(), next(), next(), group);
        }
    }
    for n in 1..=24 {
        add(format!("f{n}"), format!("F{n}"), format!("F{n}"), "Function keys");
    }
    for n in 0..=9 {
        add(format!("kp{n}"), format!("k{n}"), format!("Keypad {n}"), "Number pad");
    }
    for n in 0..=9 {
        add(format!("pro{n}"), format!("Pro{n}"), format!("Load Profile {n}"), "Profiles");
    }
    for n in 1..=9 {
        add(format!("int{n}"), format!("Int{n}"), format!("International {n}"), "International");
        add(format!("lng{n}"), format!("Lng{n}"), format!("Language {n}"), "International");
    }
    for entry in HID.split('|') {
        let (code, name) = entry.split_once(' ').expect("code name");
        add(format!("kh{code}"), format!("kh{code}"), name.into(), "Other HID");
    }
    add("khC9".into(), "khC9".into(), "Keypad |".into(), "Other HID");
    all
});

pub fn find(token: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.token.eq_ignore_ascii_case(token))
}

/// Short text for a keycap; falls back to the raw token.
pub fn label(token: &str) -> String {
    find(token).map_or_else(|| token.chars().take(4).collect(), |a| a.label.clone())
}

pub fn name(token: &str) -> String {
    find(token).map_or_else(|| format!("unknown action \"{token}\""), |a| a.name.clone())
}

/// Actions matching every word of the query, best match first.
pub fn search(query: &str) -> Vec<&'static Action> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return ACTIONS.iter().collect();
    }
    let mut hits: Vec<(u8, &Action)> = ACTIONS
        .iter()
        .filter_map(|a| {
            let token = a.token.to_lowercase();
            let name = a.name.to_lowercase();
            let haystack = format!("{token} {} {name} {}", a.label, a.group).to_lowercase();
            if !query.split_whitespace().all(|w| haystack.contains(w)) {
                return None;
            }
            let rank = if token == query || name == query || a.label.to_lowercase() == query {
                0
            } else if name.starts_with(&query) {
                1
            } else if name.split_whitespace().any(|w| w.starts_with(&query)) {
                2
            } else if token.starts_with(&query) {
                3
            } else {
                4
            };
            Some((rank, a))
        })
        .collect();
    hits.sort_by_key(|(rank, _)| *rank);
    hits.into_iter().map(|(_, a)| a).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn tokens_are_unique_and_labels_fit() {
        let mut seen = HashSet::new();
        for a in ACTIONS.iter() {
            assert!(seen.insert(a.token.to_lowercase()), "duplicate {}", a.token);
            assert!(a.label.chars().count() <= 4, "{}", a.label);
            assert!(!a.label.is_empty() && !a.name.is_empty());
        }
    }

    #[test]
    fn search_puts_the_obvious_answer_first() {
        for (query, token) in [
            ("a", "a"),
            ("escape", "esc"),
            ("esc", "esc"),
            ("left ctrl", "lctr"),
            ("volume up", "vol+"),
            ("[", "obrk"),
            ("f1", "f1"),
            ("\\", "bsls"),
        ] {
            assert_eq!(search(query)[0].token, token, "query {query}");
        }
        assert!(search("zzzz").is_empty());
    }
}
