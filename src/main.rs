mod actions;
mod app;
mod drive;
mod keyboard;
mod layout;
mod ui;

use app::{App, Exit};
use drive::Store;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use std::io::{self, stdout};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
Remap the keys of a Kinesis Advantage360 (SmartSet model).

Usage: adv360-tui [FOLDER]

Without FOLDER, finds the keyboard's own drive. Open it first by holding the
SmartSet key (gear icon) and tapping Hotkey 3.

FOLDER can be a mounted v-Drive, a copy of one, or any folder in which to keep
layout1.txt ... layout9.txt.";

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let store = match args.as_slice() {
        [] => Store::detect()?,
        [arg] if arg == "-h" || arg == "--help" => {
            println!("{USAGE}");
            return Ok(());
        }
        [arg] if arg == "-V" || arg == "--version" => {
            println!("adv360-tui {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        [arg] if !arg.to_string_lossy().starts_with('-') => Store::open(Path::new(arg))?,
        _ => return Err(USAGE.into()),
    };
    let mut app = App::new(store)?;

    let mut terminal = ratatui::try_init().map_err(|e| format!("could not set up the terminal: {e}"))?;
    let _ = execute!(stdout(), EnableMouseCapture);
    let result = run(&mut terminal, &mut app);
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();

    if result.map_err(|e| e.to_string())? == Exit::Ejected {
        println!(
            "Ejected. To finish, on the keyboard:\n  \
             1. Hold SmartSet and tap Hotkey 3 to close the drive.\n  \
             2. Hold SmartSet and tap {} to load the profile you edited.",
            app.profile + 1
        );
    }
    Ok(())
}

fn run(terminal: &mut DefaultTerminal, app: &mut App) -> io::Result<Exit> {
    loop {
        terminal.draw(|f| ui::draw(f, app))?;
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => app.on_key(key),
            Event::Mouse(mouse) => app.on_mouse(mouse),
            _ => {}
        }
        if let Some(exit) = app.exit {
            return Ok(exit);
        }
    }
}
