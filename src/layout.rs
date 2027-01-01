//! Reading and editing layout files.
//!
//! The file is kept as its original lines, and edits touch only the lines for
//! the key being changed. Macros, disabled lines and anything we don't
//! understand therefore survive byte for byte.

use crate::keyboard::Layer;

/// What a key has been programmed to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binding {
    Single(String),
    TapHold { tap: String, ms: u16, hold: String },
}

impl Binding {
    fn to_line(&self, pos: &str) -> String {
        match self {
            Binding::Single(action) => format!("[{pos}]>[{action}]"),
            Binding::TapHold { tap, ms, hold } => format!("[{pos}]>[{tap}][t&h{ms}][{hold}]"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Header(Layer),
    Remap { pos: String, binding: Binding },
    Macro { trigger: String },
    /// Blank, or disabled with a leading asterisk.
    Ignored,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Lines including their original line endings.
    lines: Vec<String>,
}

impl Layout {
    pub fn parse(text: &str) -> Layout {
        Layout { lines: text.split_inclusive('\n').map(String::from).collect() }
    }

    pub fn text(&self) -> String {
        self.lines.concat()
    }

    /// Each line together with the layer it belongs to.
    fn classified(&self) -> impl Iterator<Item = (usize, Option<Layer>, Line)> {
        let mut layer = None;
        self.lines.iter().enumerate().map(move |(i, raw)| {
            let line = classify(raw);
            if let Line::Header(l) = line {
                layer = Some(l);
            }
            (i, layer, line)
        })
    }

    /// The remap in effect for a key. The last one in the file wins.
    pub fn binding(&self, layer: Layer, key: &str) -> Option<Binding> {
        self.classified()
            .filter_map(|(_, l, line)| match line {
                Line::Remap { pos, binding } if l == Some(layer) && pos.eq_ignore_ascii_case(key) => {
                    Some(binding)
                }
                _ => None,
            })
            .last()
    }

    /// Raw text of the macros triggered by a key.
    pub fn macros(&self, layer: Layer, key: &str) -> Vec<&str> {
        self.classified()
            .filter_map(|(i, l, line)| match line {
                Line::Macro { trigger } if l == Some(layer) && trigger.eq_ignore_ascii_case(key) => {
                    Some(self.lines[i].trim())
                }
                _ => None,
            })
            .collect()
    }

    /// Lines we can't interpret, including remaps above the first layer header.
    pub fn unknown_lines(&self) -> usize {
        self.classified()
            .filter(|(_, layer, line)| match line {
                Line::Unknown => true,
                Line::Remap { .. } | Line::Macro { .. } => layer.is_none(),
                _ => false,
            })
            .count()
    }

    /// Program a key, or restore its default with `None`.
    pub fn set(&mut self, layer: Layer, key: &str, binding: Option<&Binding>) {
        let existing: Vec<usize> = self
            .classified()
            .filter_map(|(i, l, line)| match line {
                Line::Remap { pos, .. } if l == Some(layer) && pos.eq_ignore_ascii_case(key) => Some(i),
                _ => None,
            })
            .collect();

        let mut stale = existing.as_slice();
        if let Some(binding) = binding {
            let line = binding.to_line(key);
            if let Some((&last, rest)) = existing.split_last() {
                let ending = line_ending(&self.lines[last]).to_string();
                self.lines[last] = line + &ending;
                stale = rest;
            } else {
                self.insert(layer, line);
            }
        }
        for &i in stale.iter().rev() {
            self.lines.remove(i);
        }
    }

    /// Add a line at the end of a layer, creating the layer if needed.
    fn insert(&mut self, layer: Layer, line: String) {
        // Blank lines can upset the keyboard, so go right below the last
        // non-blank line rather than after any trailing ones.
        let after = self
            .classified()
            .filter(|(i, l, _)| *l == Some(layer) && !self.lines[*i].trim().is_empty())
            .map(|(i, _, _)| i)
            .last();
        let eol = self
            .lines
            .iter()
            .map(|l| line_ending(l))
            .find(|e| !e.is_empty())
            .unwrap_or("\r\n")
            .to_string();
        let at = match after {
            Some(i) => i + 1,
            None => {
                self.terminate_last(&eol);
                self.lines.push(format!("{}{eol}", layer.header()));
                self.lines.len()
            }
        };
        if at == self.lines.len() {
            self.terminate_last(&eol);
        }
        self.lines.insert(at, line + &eol);
    }

    fn terminate_last(&mut self, eol: &str) {
        if let Some(last) = self.lines.last_mut()
            && line_ending(last).is_empty()
        {
            last.push_str(eol);
        }
    }
}

impl Default for Layout {
    /// What the keyboard generates for an unmodified profile: just headers.
    fn default() -> Self {
        Layout { lines: Layer::ALL.iter().map(|l| format!("{}\r\n", l.header())).collect() }
    }
}

fn line_ending(line: &str) -> &str {
    if line.ends_with("\r\n") {
        "\r\n"
    } else if line.ends_with('\n') {
        "\n"
    } else {
        ""
    }
}

fn classify(raw: &str) -> Line {
    let text = raw.trim_start_matches('\u{feff}').trim();
    if text.is_empty() || text.starts_with('*') {
        return Line::Ignored;
    }
    if let Some(layer) = Layer::from_header(text) {
        return Line::Header(layer);
    }
    parse_remap(text).or_else(|| parse_macro(text)).unwrap_or(Line::Unknown)
}

fn parse_remap(text: &str) -> Option<Line> {
    let (left, right) = text.split_once("]>")?;
    let pos = left.strip_prefix('[')?.to_string();
    let actions = tokens(right, '[', ']')?;
    let binding = match actions.as_slice() {
        [action] => Binding::Single(action.to_string()),
        [tap, delay, hold] => {
            let ms = delay
                .get(..3)
                .filter(|p| p.eq_ignore_ascii_case("t&h"))
                .and_then(|_| delay[3..].parse().ok())?;
            Binding::TapHold { tap: tap.to_string(), ms, hold: hold.to_string() }
        }
        _ => return None,
    };
    Some(Line::Remap { pos, binding })
}

fn parse_macro(text: &str) -> Option<Line> {
    let (left, _) = text.split_once("}>")?;
    // Co-triggers come first, the trigger key last: {lctr}{hk4}>...
    let trigger = left.rsplit('{').next().filter(|_| left.starts_with('{'))?;
    Some(Line::Macro { trigger: trigger.to_string() })
}

/// Split `[a][b]` into its tokens, or `None` if there is anything else in there.
fn tokens(mut text: &str, open: char, close: char) -> Option<Vec<&str>> {
    let mut out = Vec::new();
    while !text.trim().is_empty() {
        let (token, rest) = text.trim_start().strip_prefix(open)?.split_once(close)?;
        if token.is_empty() {
            return None;
        }
        out.push(token);
        text = rest;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "<base>\r\n[hk1]>[q]\r\n[ESC]>[caps]\r\n*[a]>[b]\r\n[caps]>[caps][t&h500][esc]\r\n\
        {lctr}{hk4}>{s9}{q}{w}\r\nwhat is this\r\n<keypad>\r\n<function1>\r\n[a]>[vol+]\r\n<function2>\r\n<function3>\r\n";

    fn single(a: &str) -> Binding {
        Binding::Single(a.into())
    }

    #[test]
    fn reads_the_examples_from_the_guide() {
        let l = Layout::parse(SAMPLE);
        assert_eq!(l.binding(Layer::Base, "hk1"), Some(single("q")));
        assert_eq!(l.binding(Layer::Base, "esc"), Some(single("caps")));
        assert_eq!(l.binding(Layer::Base, "a"), None, "disabled line");
        assert_eq!(l.binding(Layer::Fn1, "a"), Some(single("vol+")));
        assert_eq!(
            l.binding(Layer::Base, "caps"),
            Some(Binding::TapHold { tap: "caps".into(), ms: 500, hold: "esc".into() })
        );
        assert_eq!(l.macros(Layer::Base, "hk4"), ["{lctr}{hk4}>{s9}{q}{w}"]);
        assert_eq!(l.unknown_lines(), 1);
    }

    #[test]
    fn untouched_text_round_trips() {
        for text in [SAMPLE, "", "<base>", "<base>\n\n[a]>[b]", "\u{feff}<base>\r\n[a]>[b]\n"] {
            assert_eq!(Layout::parse(text).text(), text);
        }
    }

    #[test]
    fn edits_change_only_their_own_line() {
        let mut l = Layout::parse(SAMPLE);
        l.set(Layer::Base, "esc", Some(&single("tab")));
        assert_eq!(l.text(), SAMPLE.replace("[ESC]>[caps]", "[esc]>[tab]"));

        let mut l = Layout::parse(SAMPLE);
        l.set(Layer::Keypad, "a", Some(&single("b")));
        assert_eq!(l.text(), SAMPLE.replace("<keypad>\r\n", "<keypad>\r\n[a]>[b]\r\n"));
        l.set(Layer::Keypad, "a", None);
        assert_eq!(l.text(), SAMPLE);
    }

    #[test]
    fn last_duplicate_wins_and_edits_collapse_them() {
        let mut l = Layout::parse("<base>\n[a]>[b]\n[c]>[d]\n[a]>[e]\n");
        assert_eq!(l.binding(Layer::Base, "a"), Some(single("e")));
        l.set(Layer::Base, "a", Some(&single("f")));
        assert_eq!(l.text(), "<base>\n[c]>[d]\n[a]>[f]\n");
        l.set(Layer::Base, "a", None);
        assert_eq!(l.text(), "<base>\n[c]>[d]\n");
    }

    #[test]
    fn creates_missing_layers_and_line_endings() {
        let mut l = Layout::parse("<base>\n[a]>[b]");
        l.set(Layer::Base, "c", Some(&single("d")));
        l.set(Layer::Fn3, "x", Some(&single("y")));
        assert_eq!(l.text(), "<base>\n[a]>[b]\n[c]>[d]\n<function3>\n[x]>[y]\n");

        let mut l = Layout::parse("");
        l.set(Layer::Base, "a", Some(&single("b")));
        assert_eq!(l.text(), "<base>\r\n[a]>[b]\r\n");
    }

    #[test]
    fn inserts_above_trailing_blank_lines() {
        let mut l = Layout::parse("<base>\n[a]>[b]\n\n<keypad>\n");
        l.set(Layer::Base, "c", Some(&single("d")));
        assert_eq!(l.text(), "<base>\n[a]>[b]\n[c]>[d]\n\n<keypad>\n");
    }

    #[test]
    fn writes_tap_and_hold_like_the_guide() {
        let mut l = Layout::parse("<base>\n");
        let b = Binding::TapHold { tap: "caps".into(), ms: 500, hold: "esc".into() };
        l.set(Layer::Base, "caps", Some(&b));
        assert_eq!(l.text(), "<base>\n[caps]>[caps][t&h500][esc]\n");
        assert_eq!(l.binding(Layer::Base, "caps"), Some(b));
    }
}
