//! Application state and what each key press does to it.

use crate::actions::{self, Action};
use crate::drive::Store;
use crate::keyboard::{self, Direction, KEYS, Key, Layer, SMARTSET};
use crate::layout::{Binding, Layout};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};

pub const DEFAULT_HOLD_MS: u16 = 250;

pub struct Profile {
    /// File contents as last read or written; `None` if there is no file.
    pub on_disk: Option<String>,
    pub layout: Layout,
    undo: Vec<Layout>,
}

impl Profile {
    pub fn dirty(&self) -> bool {
        match &self.on_disk {
            Some(text) => *text != self.layout.text(),
            None => self.layout != Layout::default(),
        }
    }
}

/// What the action picker's choice will be used for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Purpose {
    Remap,
    Tap,
    Hold { tap: String },
}

pub struct Picker {
    pub purpose: Purpose,
    pub query: String,
    pub results: Vec<&'static Action>,
    pub selected: usize,
}

impl Picker {
    fn new(purpose: Purpose) -> Self {
        Picker { purpose, query: String::new(), results: actions::search(""), selected: 0 }
    }

    fn edit(&mut self, change: impl FnOnce(&mut String)) {
        change(&mut self.query);
        self.results = actions::search(&self.query);
        self.selected = 0;
    }

    fn step(&mut self, by: isize) {
        let last = self.results.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(by).min(last);
    }
}

pub enum Mode {
    Browse,
    Pick(Picker),
    /// Typing the tap-and-hold delay.
    Delay { tap: String, hold: String, ms: String },
    /// Choosing the second key of a swap.
    Swap { from: usize },
    ConfirmQuit,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Quit,
    Ejected,
}

/// Where things were last drawn, so that mouse clicks can find them.
#[derive(Default)]
pub struct HitMap {
    pub keys: Vec<Rect>,
    pub layers: Vec<Rect>,
    pub profiles: Vec<Rect>,
}

pub struct App {
    pub store: Store,
    /// Profiles 1-9, at indexes 0-8.
    pub profiles: Vec<Profile>,
    pub profile: usize,
    pub layer: Layer,
    pub selected: usize,
    pub mode: Mode,
    pub status: String,
    pub hits: HitMap,
    pub exit: Option<Exit>,
}

impl App {
    pub fn new(store: Store) -> Result<App, String> {
        let profiles = (1..=9)
            .map(|n| {
                let on_disk = store.read(n)?;
                let layout = on_disk.as_deref().map_or_else(Layout::default, Layout::parse);
                Ok(Profile { on_disk, layout, undo: Vec::new() })
            })
            .collect::<Result<_, String>>()?;
        let mut app = App {
            store,
            profiles,
            profile: 0,
            layer: Layer::Base,
            selected: keyboard::key_index("caps").unwrap_or(0),
            mode: Mode::Browse,
            status: String::new(),
            hits: HitMap::default(),
            exit: None,
        };
        app.select_profile(0);
        Ok(app)
    }

    pub fn current(&self) -> &Profile {
        &self.profiles[self.profile]
    }

    pub fn key(&self) -> Key {
        KEYS[self.selected]
    }

    pub fn any_dirty(&self) -> bool {
        self.profiles.iter().any(Profile::dirty)
    }

    /// What a key does, and whether that differs from its default.
    pub fn effective(&self, key: usize) -> (Option<Binding>, bool) {
        let pos = KEYS[key].pos;
        let default = keyboard::default_action(self.layer, pos).map(|a| Binding::Single(a.into()));
        match self.current().layout.binding(self.layer, pos) {
            Some(b) => {
                let changed = Some(&b) != default.as_ref();
                (Some(b), changed)
            }
            None => (default, false),
        }
    }

    fn select_profile(&mut self, index: usize) {
        self.profile = index;
        let unknown = self.current().layout.unknown_lines();
        self.status = if unknown > 0 {
            format!("Profile {}: {unknown} line(s) not understood. They will be kept as they are.", index + 1)
        } else {
            format!("Editing profile {}", index + 1)
        };
    }

    fn step_layer(&mut self, by: usize) {
        let i = Layer::ALL.iter().position(|l| *l == self.layer).unwrap_or(0);
        self.layer = Layer::ALL[(i + by) % Layer::ALL.len()];
    }

    /// Apply an edit to the current profile, remembering how to undo it.
    fn edit(&mut self, change: impl FnOnce(&mut Layout)) -> bool {
        let profile = &mut self.profiles[self.profile];
        let before = profile.layout.clone();
        change(&mut profile.layout);
        let changed = profile.layout != before;
        if changed {
            profile.undo.push(before);
        }
        changed
    }

    /// Bind a key, dropping the line entirely if that's what it does anyway.
    fn bind(layout: &mut Layout, layer: Layer, pos: &'static str, binding: &Binding) {
        let default = keyboard::default_action(layer, pos);
        let redundant = matches!(binding, Binding::Single(a) if Some(a.as_str()) == default);
        layout.set(layer, pos, (!redundant).then_some(binding));
    }

    fn assign(&mut self, binding: Binding) {
        let (layer, pos) = (self.layer, self.key().pos);
        self.edit(|l| Self::bind(l, layer, pos, &binding));
        self.status = format!("{} now sends {}", keyboard::position_name(pos), describe(&binding));
        if !self.current().layout.macros(layer, pos).is_empty() {
            self.status += ". Note: this key also has a macro, which takes priority";
        }
    }

    fn reset(&mut self) {
        let (layer, pos) = (self.layer, self.key().pos);
        let name = keyboard::position_name(pos);
        self.status = if self.edit(|l| l.set(layer, pos, None)) {
            format!("{name} is back to its default")
        } else {
            format!("{name} is not remapped on this layer")
        };
    }

    fn swap(&mut self, from: usize) {
        let to = self.selected;
        self.mode = Mode::Browse;
        if from == to {
            self.status = "Swap cancelled".into();
            return;
        }
        let nothing = || Binding::Single("null".into());
        let a = self.effective(from).0.unwrap_or_else(nothing);
        let b = self.effective(to).0.unwrap_or_else(nothing);
        let layer = self.layer;
        self.edit(|l| {
            Self::bind(l, layer, KEYS[from].pos, &b);
            Self::bind(l, layer, KEYS[to].pos, &a);
        });
        self.status = format!(
            "Swapped {} and {}",
            keyboard::position_name(KEYS[from].pos),
            keyboard::position_name(KEYS[to].pos)
        );
    }

    fn undo(&mut self) {
        let profile = &mut self.profiles[self.profile];
        self.status = match profile.undo.pop() {
            Some(before) => {
                profile.layout = before;
                "Undone".into()
            }
            None => "Nothing to undo".into(),
        };
    }

    fn save(&mut self) -> bool {
        let mut saved = Vec::new();
        for (i, p) in self.profiles.iter_mut().enumerate() {
            if !p.dirty() {
                continue;
            }
            if let Err(e) = self.store.write(i + 1, p.on_disk.as_deref(), &p.layout) {
                self.status = format!("Save failed: {e}");
                return false;
            }
            p.on_disk = Some(p.layout.text());
            saved.push((i + 1).to_string());
        }
        self.status = if saved.is_empty() {
            "Nothing to save".into()
        } else if self.store.is_keyboard() {
            format!("Saved profile {}. Press e to eject and finish", saved.join(", "))
        } else {
            format!("Saved profile {} to {}", saved.join(", "), self.store.dir().display())
        };
        true
    }

    fn eject(&mut self) {
        if self.any_dirty() {
            self.status = "You have unsaved changes. Press s to save them first".into();
            return;
        }
        match self.store.eject() {
            Ok(()) => self.exit = Some(Exit::Ejected),
            Err(e) => self.status = format!("Could not eject: {e}"),
        }
    }

    /// Whether the selected key can be programmed; explains itself if not.
    fn programmable(&mut self) -> bool {
        let ok = self.key().pos != SMARTSET;
        if !ok {
            self.status = "The SmartSet key cannot be reprogrammed".into();
        }
        ok
    }

    fn open_picker(&mut self, purpose: Purpose) {
        if self.programmable() {
            self.mode = Mode::Pick(Picker::new(purpose));
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.request_quit();
            return;
        }
        match &mut self.mode {
            Mode::Browse | Mode::Swap { .. } => self.on_browse_key(key.code),
            Mode::Help => self.mode = Mode::Browse,
            Mode::ConfirmQuit => match key.code {
                KeyCode::Char('s') => {
                    self.mode = Mode::Browse;
                    if self.save() {
                        self.exit = Some(Exit::Quit);
                    }
                }
                KeyCode::Char('d') => self.exit = Some(Exit::Quit),
                KeyCode::Esc => self.mode = Mode::Browse,
                _ => {}
            },
            Mode::Pick(picker) => match key.code {
                KeyCode::Esc => self.mode = Mode::Browse,
                KeyCode::Up => picker.step(-1),
                KeyCode::Down => picker.step(1),
                KeyCode::Char('p') if ctrl => picker.step(-1),
                KeyCode::Char('n') if ctrl => picker.step(1),
                KeyCode::PageUp => picker.step(-10),
                KeyCode::PageDown => picker.step(10),
                KeyCode::Char('u') if ctrl => picker.edit(String::clear),
                KeyCode::Backspace => picker.edit(|q| {
                    q.pop();
                }),
                KeyCode::Char(c) if !ctrl => picker.edit(|q| q.push(c)),
                KeyCode::Enter => self.pick(),
                _ => {}
            },
            Mode::Delay { tap, hold, ms } => match key.code {
                KeyCode::Esc => self.mode = Mode::Browse,
                KeyCode::Backspace => {
                    ms.pop();
                }
                KeyCode::Char(c) if c.is_ascii_digit() && ms.len() < 3 => ms.push(c),
                KeyCode::Enter => match ms.parse() {
                    Ok(ms) if ms > 0 => {
                        let binding = Binding::TapHold { tap: tap.clone(), ms, hold: hold.clone() };
                        self.mode = Mode::Browse;
                        self.assign(binding);
                    }
                    _ => self.status = "The delay must be between 1 and 999 ms".into(),
                },
                _ => {}
            },
        }
    }

    fn pick(&mut self) {
        let Mode::Pick(picker) = &self.mode else { return };
        let Some(action) = picker.results.get(picker.selected) else { return };
        let token = action.token.clone();
        match picker.purpose.clone() {
            Purpose::Remap => {
                self.mode = Mode::Browse;
                self.assign(Binding::Single(token));
            }
            Purpose::Tap => self.open_picker(Purpose::Hold { tap: token }),
            Purpose::Hold { tap } => {
                self.mode = Mode::Delay { tap, hold: token, ms: DEFAULT_HOLD_MS.to_string() };
            }
        }
    }

    fn on_browse_key(&mut self, code: KeyCode) {
        let swapping = match self.mode {
            Mode::Swap { from } => Some(from),
            _ => None,
        };
        match (code, swapping) {
            (KeyCode::Left | KeyCode::Char('h'), _) => self.go(Direction::Left),
            (KeyCode::Right | KeyCode::Char('l'), _) => self.go(Direction::Right),
            (KeyCode::Up | KeyCode::Char('k'), _) => self.go(Direction::Up),
            (KeyCode::Down | KeyCode::Char('j'), _) => self.go(Direction::Down),
            (KeyCode::Esc, Some(_)) => {
                self.mode = Mode::Browse;
                self.status = "Swap cancelled".into();
            }
            (KeyCode::Enter | KeyCode::Char('w'), Some(from)) => {
                if self.programmable() {
                    self.swap(from);
                }
            }
            // Changing layer or profile halfway through a swap would be confusing.
            (_, Some(_)) => {}
            (KeyCode::Tab, _) => self.step_layer(1),
            (KeyCode::BackTab, _) => self.step_layer(Layer::ALL.len() - 1),
            (KeyCode::Char(c @ '1'..='9'), _) => self.select_profile(c as usize - '1' as usize),
            (KeyCode::Enter, _) => self.open_picker(Purpose::Remap),
            (KeyCode::Char('t'), _) => self.open_picker(Purpose::Tap),
            (KeyCode::Char('w'), _) => {
                if self.programmable() {
                    self.mode = Mode::Swap { from: self.selected };
                    self.status = "Move to the other key and press Enter to swap, or Esc to cancel".into();
                }
            }
            (KeyCode::Char('x') | KeyCode::Delete | KeyCode::Backspace, _) => self.reset(),
            (KeyCode::Char('u'), _) => self.undo(),
            (KeyCode::Char('s'), _) => {
                self.save();
            }
            (KeyCode::Char('e'), _) => self.eject(),
            (KeyCode::Char('?'), _) => self.mode = Mode::Help,
            (KeyCode::Char('q'), _) => self.request_quit(),
            _ => {}
        }
    }

    fn go(&mut self, dir: Direction) {
        if let Some(i) = keyboard::neighbour(self.selected, dir) {
            self.selected = i;
        }
    }

    fn request_quit(&mut self) {
        if self.any_dirty() {
            self.mode = Mode::ConfirmQuit;
        } else {
            self.exit = Some(Exit::Quit);
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        if let Mode::Pick(picker) = &mut self.mode {
            match mouse.kind {
                MouseEventKind::ScrollUp => picker.step(-1),
                MouseEventKind::ScrollDown => picker.step(1),
                _ => {}
            }
            return;
        }
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let at = Position::new(mouse.column, mouse.row);
        let hit = |rects: &[Rect]| rects.iter().position(|r| r.contains(at));
        let swapping = matches!(self.mode, Mode::Swap { .. });
        if !swapping && !matches!(self.mode, Mode::Browse) {
            return;
        }
        if let Some(i) = hit(&self.hits.keys) {
            // Clicking the selected key again acts like Enter.
            if self.selected == i || swapping {
                self.selected = i;
                self.on_browse_key(KeyCode::Enter);
            } else {
                self.selected = i;
            }
        } else if swapping {
        } else if let Some(i) = hit(&self.hits.layers) {
            self.layer = Layer::ALL[i];
        } else if let Some(i) = hit(&self.hits.profiles) {
            self.select_profile(i);
        }
    }
}

pub fn describe(binding: &Binding) -> String {
    match binding {
        Binding::Single(a) => actions::name(a),
        Binding::TapHold { tap, ms, hold } => format!(
            "{} when tapped, {} when held for {ms} ms",
            actions::name(tap),
            actions::name(hold)
        ),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    pub fn app(layout1: &str) -> (App, TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("layouts");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("layout1.txt"), layout1).unwrap();
        let store = Store::for_test(&dir, &tmp.path().join("backups"));
        (App::new(store).unwrap(), tmp)
    }

    pub fn press(app: &mut App, codes: &[KeyCode]) {
        for c in codes {
            app.on_key(KeyEvent::new(*c, KeyModifiers::NONE));
        }
    }

    pub fn type_text(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, &[KeyCode::Char(c)]);
        }
    }

    fn select(app: &mut App, pos: &str) {
        app.selected = keyboard::key_index(pos).unwrap();
    }

    fn file(tmp: &TempDir, n: usize) -> String {
        fs::read_to_string(tmp.path().join(format!("layouts/layout{n}.txt"))).unwrap()
    }

    const EMPTY: &str = "<base>\r\n<keypad>\r\n<function1>\r\n<function2>\r\n<function3>\r\n";

    #[test]
    fn remap_and_save() {
        let (mut app, tmp) = app(EMPTY);
        press(&mut app, &[KeyCode::Enter]);
        type_text(&mut app, "escape");
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.any_dirty());
        press(&mut app, &[KeyCode::Char('s')]);
        assert!(!app.any_dirty(), "{}", app.status);
        assert_eq!(file(&tmp, 1), EMPTY.replace("<base>\r\n", "<base>\r\n[caps]>[esc]\r\n"));
        assert!(!tmp.path().join("layouts/layout2.txt").exists(), "untouched profiles are not written");
    }

    #[test]
    fn tap_and_hold_flow() {
        let (mut app, _tmp) = app(EMPTY);
        press(&mut app, &[KeyCode::Char('t')]);
        type_text(&mut app, "esc");
        press(&mut app, &[KeyCode::Enter]);
        type_text(&mut app, "left ctrl");
        press(&mut app, &[KeyCode::Enter, KeyCode::Backspace, KeyCode::Backspace, KeyCode::Backspace]);
        press(&mut app, &[KeyCode::Enter]);
        assert!(matches!(app.mode, Mode::Delay { .. }), "an empty delay is refused");
        type_text(&mut app, "200");
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.current().layout.text().contains("[caps]>[esc][t&h200][lctr]\r\n"));
    }

    #[test]
    fn swap_then_swap_back_leaves_no_trace() {
        let (mut app, _tmp) = app(EMPTY);
        for _ in 0..2 {
            select(&mut app, "caps");
            press(&mut app, &[KeyCode::Char('w')]);
            select(&mut app, "esc");
            press(&mut app, &[KeyCode::Enter]);
            if app.any_dirty() {
                let text = app.current().layout.text();
                assert!(text.contains("[caps]>[esc]") && text.contains("[esc]>[caps]"));
            }
        }
        assert!(!app.any_dirty());
    }

    #[test]
    fn layers_profiles_reset_and_undo() {
        let (mut app, tmp) = app(EMPTY);
        press(&mut app, &[KeyCode::Char('3'), KeyCode::Tab, KeyCode::Tab, KeyCode::Enter]);
        type_text(&mut app, "volume up");
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.effective(app.selected).1);
        press(&mut app, &[KeyCode::Char('x')]);
        assert!(!app.any_dirty());
        press(&mut app, &[KeyCode::Char('u'), KeyCode::Char('s')]);
        assert!(file(&tmp, 3).contains("<function1>\r\n[caps]>[vol+]\r\n"));
        assert_eq!(file(&tmp, 1), EMPTY);
    }

    #[test]
    fn smartset_key_is_protected() {
        let (mut app, _tmp) = app(EMPTY);
        select(&mut app, "caps");
        press(&mut app, &[KeyCode::Char('w')]);
        select(&mut app, SMARTSET);
        press(&mut app, &[KeyCode::Enter, KeyCode::Esc]);
        for c in [KeyCode::Enter, KeyCode::Char('t'), KeyCode::Char('w')] {
            press(&mut app, &[c]);
            assert!(matches!(app.mode, Mode::Browse));
        }
        assert!(!app.any_dirty());
    }

    #[test]
    fn quitting_with_changes_asks_first() {
        let (mut app, tmp) = app(EMPTY);
        press(&mut app, &[KeyCode::Enter]);
        type_text(&mut app, "esc");
        press(&mut app, &[KeyCode::Enter, KeyCode::Char('q')]);
        assert_eq!(app.exit, None);
        press(&mut app, &[KeyCode::Esc, KeyCode::Char('e')]);
        assert_eq!(app.exit, None);
        press(&mut app, &[KeyCode::Char('q'), KeyCode::Char('s')]);
        assert_eq!(app.exit, Some(Exit::Quit));
        assert!(file(&tmp, 1).contains("[caps]>[esc]"));
    }
}
