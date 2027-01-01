# adv360-tui

Remap the keys of a [Kinesis Advantage360](https://kinesis-ergo.com/support/kb360/)
from the terminal. Kinesis' SmartSet App only runs on Windows and macOS; this
edits the same layout files on Linux.

For the **SmartSet** model only. The Advantage360 Pro uses ZMK and works differently.

```
╭─────╮╭─────╮╭─────╮╭─────╮╭─────╮╭─────╮╭•────╮
│ Tab ││  Q  ││  W  ││  E  ││  R  ││  T  ││Vol+ │
╰─────╯╰─────╯╰─────╯╰─────╯╰─────╯╰─────╯╰─────╯
╭─────╮╭─────╮┏•━━━━┓╭─────╮╭─────╮╭─────╮╭─────╮
│Fn1H ││  `  │┃ Esc ┃│  ←  ││  →  ││LCtl ││LAlt │
╰─────╯╰─────╯┗━LCtl┛╰─────╯╰─────╯╰─────╯╰─────╯
┌ Caps Lock [caps] on Base layer ───────────────┐
│Sends    Escape when tapped, Left Ctrl when ...│
```

## Install

```sh
cargo install --path .
```

## Use

1. Hold **SmartSet** (the gear key) and tap **Hotkey 3**. The keyboard's drive
   opens and its lights flash blue.
2. Run `adv360-tui`. It finds the drive, mounting it if needed (with `udisksctl`).
3. Pick a profile with `1`-`9`, move to a key, press `Enter` and search for what
   it should send.
4. Press `s` to save, then `e` to eject.
5. Hold **SmartSet** and tap **Hotkey 3** to close the drive, then
   **SmartSet** + the profile's number to load it.

| Key | |
| --- | --- |
| arrows, `hjkl`, mouse | move between keys |
| `Tab` / `Shift+Tab` | change layer |
| `1`-`9` | change profile |
| `Enter` | choose what the key sends |
| `t` | one action when tapped, another when held |
| `w` | swap two keys |
| `x` | back to default |
| `u` | undo |
| `s` / `e` / `q` | save / eject and quit / quit |

To try it without the keyboard, or to edit a copy, give it a folder:
`adv360-tui ./my-layouts`.

## Good to know

- Before overwriting a layout, the old file is copied to
  `~/.local/share/adv360-tui/backups`.
- Macros are shown (green, marked `M`) but can't be edited yet. They, disabled
  lines and anything unrecognised are kept exactly as they are.
- Profile 0 and the SmartSet key can't be reprogrammed; that's the keyboard.
- Actions are US-layout key positions. Your system's keyboard layout decides which
  character they produce.

Key names and file syntax come from Kinesis' Direct Programming Guide (8-8-25) and
action token list (3-31-23). This project is not affiliated with Kinesis.

## License

[MIT](LICENSE)
