//! Drawing. Uses the terminal's own palette so it follows your theme.

use crate::actions;
use crate::app::{App, Mode, Picker, Purpose, describe};
use crate::keyboard::{self, KEYS, Layer};
use crate::layout::Binding;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph, Wrap};

const ROWS: u16 = 7;
const MODULE_GAP: u16 = 4;
/// Everything except the keyboard: tabs, details, status and key hints.
const CHROME: u16 = 10;
const MIN_WIDTH: u16 = 14 * 5 + MODULE_GAP;

/// How big to draw keys, chosen to fit the terminal.
#[derive(Clone, Copy)]
struct Scale {
    w: u16,
    h: u16,
}

impl Scale {
    fn fit(area: Rect) -> Option<Scale> {
        let w = [7, 6, 5].into_iter().find(|w| 14 * w + MODULE_GAP <= area.width)?;
        let h = [3, 2, 1].into_iter().find(|h| ROWS * h + CHROME <= area.height)?;
        // Outlined keys need room for a four-character label.
        Some(Scale { w, h: if w < 6 { h.min(2) } else { h } })
    }

    fn width(self) -> u16 {
        14 * self.w + MODULE_GAP
    }

    fn key(self, origin: Rect, key: keyboard::Key) -> Rect {
        let x = if key.col < 7 { key.col * self.w } else { 7 * self.w + MODULE_GAP + (key.col - 8) * self.w };
        let outlined = self.h == 3;
        Rect {
            x: origin.x + x,
            y: origin.y + key.row * self.h,
            width: if outlined { self.w } else { self.w - 1 },
            height: if outlined { key.height * self.h } else { (key.height - 1) * self.h + 1 },
        }
    }
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let area = f.area();
    app.hits = Default::default();
    let Some(scale) = Scale::fit(area) else {
        let text = format!(
            "The terminal is too small to draw the keyboard.\nNeeds at least {MIN_WIDTH}x{}, this is {}x{}.",
            ROWS + CHROME, area.width, area.height
        );
        f.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), area);
        return;
    };
    let [tabs, _, board, details, status, hints] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(ROWS * scale.h),
        Constraint::Length(5),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let centre = |r: Rect| Rect {
        x: r.x + (r.width - scale.width()) / 2,
        width: scale.width(),
        ..r
    };

    draw_tabs(f, app, centre(tabs));
    draw_keyboard(f, app, centre(board), scale);
    draw_details(f, app, centre(details));
    f.render_widget(Line::from(app.status.as_str()).cyan(), centre(status));
    let text = match app.mode {
        Mode::Swap { .. } => "arrows move  Enter swap  Esc cancel",
        _ => "Enter remap  t tap/hold  w swap  x reset  s save  e eject  ? help  q quit",
    };
    f.render_widget(Line::from(text).dim(), centre(hints));

    match &app.mode {
        Mode::Pick(picker) => draw_picker(f, app, picker),
        Mode::Delay { tap, hold, ms } => {
            let lines = vec![
                Line::from(format!("Tap:  {}", actions::name(tap))),
                Line::from(format!("Hold: {}", actions::name(hold))),
                Line::default(),
                Line::from(vec!["Count as held after ".into(), ms.as_str().bold(), "▏".into(), " ms".into()]),
                Line::from("Enter to accept, Esc to cancel").dim(),
            ];
            popup(f, "Tap and hold", lines, 50);
        }
        Mode::ConfirmQuit => {
            let lines = vec![
                Line::from("s    Save and quit"),
                Line::from("d    Discard changes and quit"),
                Line::from("Esc  Keep editing"),
            ];
            popup(f, "You have unsaved changes", lines, 40);
        }
        Mode::Help => popup(f, "Help", help(), 70),
        Mode::Browse | Mode::Swap { .. } => {}
    }
}

fn draw_tabs(f: &mut Frame, app: &mut App, area: Rect) {
    let active = Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD);
    let mut row = |y: u16, title: &str, tabs: Vec<(String, bool)>| -> Vec<Rect> {
        let mut x = area.x;
        let mut put = |text: String, style: Style| {
            let rect = Rect::new(x, area.y + y, text.chars().count() as u16, 1).intersection(area);
            f.render_widget(Span::styled(text, style), rect);
            x = rect.right();
            rect
        };
        put(format!("{title:<9}"), Style::new().dim());
        tabs.into_iter()
            .map(|(text, on)| put(format!(" {text} "), if on { active } else { Style::new() }))
            .collect()
    };
    let profiles = app
        .profiles
        .iter()
        .enumerate()
        .map(|(i, p)| (format!("{}{}", i + 1, if p.dirty() { "*" } else { "" }), i == app.profile))
        .collect();
    let layers = Layer::ALL.iter().map(|l| (l.title().to_string(), *l == app.layer)).collect();
    app.hits.profiles = row(0, "Profile", profiles);
    app.hits.layers = row(1, "Layer", layers);
}

fn draw_keyboard(f: &mut Frame, app: &mut App, area: Rect, scale: Scale) {
    for (i, key) in KEYS.iter().enumerate() {
        let rect = scale.key(area, *key);
        app.hits.keys.push(rect);

        let (binding, changed) = app.effective(i);
        let has_macro = !app.current().layout.macros(app.layer, key.pos).is_empty();
        let (label, hold) = match &binding {
            // Name keys that do nothing, so they can still be told apart.
            None => (key.pos.to_string(), None),
            Some(Binding::Single(a)) => (actions::label(a), None),
            Some(Binding::TapHold { tap, hold, .. }) => (actions::label(tap), Some(actions::label(hold))),
        };
        let colour = if has_macro {
            Color::Green
        } else if hold.is_some() {
            Color::Magenta
        } else if changed {
            Color::Yellow
        } else {
            Color::Reset
        };
        let swap_source = matches!(app.mode, Mode::Swap { from } if from == i);
        let selected = i == app.selected;
        // Marks that don't rely on colour.
        let mark = if has_macro { "M" } else if changed { "•" } else { "" };

        if scale.h == 3 {
            let mut style = Style::new().fg(colour);
            if binding.is_none() {
                style = style.dim();
            }
            if selected || swap_source {
                style = style.add_modifier(Modifier::BOLD);
            }
            let (kind, border) = if selected {
                (BorderType::Thick, Style::new().fg(Color::Cyan).bold())
            } else if swap_source {
                (BorderType::Double, Style::new().fg(Color::Blue).bold())
            } else if colour == Color::Reset {
                (BorderType::Rounded, Style::new().dim())
            } else {
                (BorderType::Rounded, style)
            };
            let mut block = Block::bordered().border_type(kind).border_style(border).title(mark);
            if let Some(hold) = hold {
                block = block.title_bottom(Line::from(hold).right_aligned());
            }
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            let middle = Rect { y: inner.y + (inner.height - 1) / 2, height: 1, ..inner };
            f.render_widget(Paragraph::new(label).style(style).alignment(Alignment::Center), middle);
        } else {
            let style = if selected {
                Style::new().bg(Color::Cyan).fg(Color::Black).bold()
            } else if swap_source {
                Style::new().bg(Color::Blue).fg(Color::White).bold()
            } else if colour != Color::Reset {
                Style::new().bg(colour).fg(Color::Black)
            } else if binding.is_none() {
                Style::new().bg(Color::DarkGray).fg(Color::Gray).italic()
            } else {
                Style::new().bg(Color::DarkGray).fg(Color::White)
            };
            f.render_widget(Paragraph::new(label).style(style).alignment(Alignment::Center), rect);
        }
    }
}

fn draw_details(f: &mut Frame, app: &App, area: Rect) {
    let pos = app.key().pos;
    let (binding, changed) = app.effective(app.selected);
    let nothing = || "nothing".to_string();
    let default = keyboard::default_action(app.layer, pos).map_or_else(nothing, actions::name);
    let sends = binding.as_ref().map_or_else(nothing, describe);

    let mut lines = vec![Line::from(vec![
        "Sends    ".dim(),
        if changed { sends.yellow().bold() } else { sends.bold() },
    ])];
    lines.push(Line::from(vec!["Default  ".dim(), default.into()]));
    let macros = app.current().layout.macros(app.layer, pos);
    if !macros.is_empty() {
        lines.push(Line::from(vec!["Macro    ".dim(), macros.join("  ").green()]));
    }
    let title = format!(" {} [{pos}] on {} layer ", keyboard::position_name(pos), app.layer.title());
    f.render_widget(Paragraph::new(lines).block(Block::bordered().border_style(Style::new().dim()).title(title)), area);
}

fn draw_picker(f: &mut Frame, app: &App, picker: &Picker) {
    let key = keyboard::position_name(app.key().pos);
    let title = match &picker.purpose {
        Purpose::Remap => format!(" What should {key} send? "),
        Purpose::Tap => format!(" {key}: when tapped "),
        Purpose::Hold { .. } => format!(" {key}: when held "),
    };
    let area = centred(f.area(), 64, 22);
    f.render_widget(Clear, area);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().cyan())
        .title(title)
        .title_bottom(" type to search  ↑↓ choose  Enter accept  Esc cancel ");
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [input, _, list] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    f.render_widget(Line::from(vec!["> ".cyan(), picker.query.as_str().bold(), "▏".into()]), input);

    if picker.results.is_empty() {
        f.render_widget(Line::from("No matching action").dim(), list);
        return;
    }
    let items = picker.results.iter().map(|a| {
        ListItem::new(Line::from(vec![
            format!(" {:<5}", a.label).bold(),
            format!("{:<38}", a.name).into(),
            a.group.dim(),
        ]))
    });
    let mut state = ListState::default().with_selected(Some(picker.selected));
    let widget = List::new(items).highlight_style(Style::new().add_modifier(Modifier::REVERSED));
    f.render_stateful_widget(widget, list, &mut state);
}

fn help() -> Vec<Line<'static>> {
    [
        "arrows, hjkl    Move between keys (or click one)",
        "Tab, Shift+Tab  Next / previous layer",
        "1 - 9           Switch profile",
        "",
        "Enter           Choose what the key sends",
        "t               Different actions for tap and hold",
        "w               Swap with another key",
        "x               Back to default",
        "u               Undo",
        "",
        "s               Save every changed profile (old files are backed up)",
        "e               Eject the keyboard's drive and quit",
        "",
        "Yellow • remapped   Magenta tap/hold   Green M macro",
    ]
    .into_iter()
    .map(Line::from)
    .collect()
}

fn popup(f: &mut Frame, title: &str, lines: Vec<Line>, width: u16) {
    let area = centred(f.area(), width, lines.len() as u16 + 2);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().cyan())
        .title(format!(" {title} "));
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn centred(area: Rect, width: u16, height: u16) -> Rect {
    area.centered(Constraint::Length(width.min(area.width)), Constraint::Length(height.min(area.height)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{app, press, type_text};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

    const SAMPLE: &str = "<base>\n[caps]>[esc][t&h200][lctr]\n[hk1]>[vol+]\n{hk2}>{h}{i}\n";

    fn render(app: &mut App, w: u16, h: u16) -> String {
        let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
        t.draw(|f| draw(f, app)).unwrap();
        t.backend().to_string()
    }

    #[test]
    fn renders_at_every_size() {
        let (mut app, _tmp) = app(SAMPLE);
        for (w, h) in [(120, 40), (102, 31), (90, 31), (80, 24), (74, 17)] {
            let screen = render(&mut app, w, h);
            println!("{w}x{h}\n{screen}");
            for text in ["PgDn", "Vol+", "Caps Lock [caps] on Base", "Left Ctrl when held", "hk3", "q quit"] {
                assert!(screen.contains(text), "{text} missing at {w}x{h}\n{screen}");
            }
        }
        assert!(render(&mut app, 60, 20).contains("too small"));
        render(&mut app, 1, 1);
    }

    #[test]
    fn popups_render() {
        let (mut app, _tmp) = app(SAMPLE);
        press(&mut app, &[KeyCode::Enter]);
        type_text(&mut app, "vol");
        let screen = render(&mut app, 104, 32);
        println!("{screen}");
        assert!(screen.contains("What should Caps Lock send?") && screen.contains("Volume Up"));
        press(&mut app, &[KeyCode::Esc, KeyCode::Char('?')]);
        let screen = render(&mut app, 80, 24);
        println!("{screen}");
        assert!(screen.contains("Swap with another key"));
    }

    #[test]
    fn clicking_selects_then_opens() {
        let (mut app, _tmp) = app(SAMPLE);
        render(&mut app, 104, 32);
        let target = keyboard::key_index("j").unwrap();
        let rect = app.hits.keys[target];
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + 1,
            row: rect.y + 1,
            modifiers: KeyModifiers::NONE,
        };
        app.on_mouse(click);
        assert_eq!(app.selected, target);
        assert!(matches!(app.mode, Mode::Browse));
        app.on_mouse(click);
        assert!(matches!(app.mode, Mode::Pick(_)));
    }
}
