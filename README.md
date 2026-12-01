# Runecast

A fast, fully offline keyboard launcher for macOS, built on the
[Rune](https://github.com/anomalyco/rune) user interface framework.

[![CI](https://github.com/sehyunc/runecast/actions/workflows/ci.yml/badge.svg)](https://github.com/sehyunc/runecast/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: macOS 13+ on Apple silicon](https://img.shields.io/badge/macOS-13%2B%20arm64-lightgrey.svg)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/root_list_dark.png">
  <img alt="The Runecast panel with application suggestions and commands"
       src="docs/images/root_list_light.png" width="750">
</picture>

## Features

- **Applications and System Settings.** Find apps and System Settings panes by name,
  initials or words, with tolerance for typing errors. Results learn from what you open.
- **Calculator.** Type `12*7+3`, `240 + 15%`, `15% of 240` or `2^10`; Return copies
  the result.
- **Clipboard History.** Browse, filter and paste earlier text, links, images and
  HTML. Runecast skips copies that apps mark as concealed, transient or
  auto-generated (for example, passwords from a password manager).
- **Emoji & Symbols.** Search a grid of emoji and symbols by name and keyword.
- **Actions with Command-K.** Every row has actions such as Show in Finder, Copy
  Path and Add to Favorites, each with its own shortcut.
- **Row shortcuts.** Hold Command to see row numbers; Command-1 to Command-9 run a row.
- **Per-command hotkeys.** Assign a global hotkey to Clipboard History, Emoji &
  Symbols, an app or a System Settings pane.
- **Make it your default.** One step in Set Up Runecast moves Command-Space from
  Raycast or Spotlight to Runecast, and one step restores it.
- **Private by design.** Fully offline, no network requests, no telemetry, no
  account. Your data stays in one folder on your Mac.
- **Native and small.** Apple silicon (arm64), macOS 13 Ventura or later.

<p>
  <img alt="Clipboard History" src="docs/images/clipboard_history_light.png" width="32%">
  <img alt="Emoji and Symbols" src="docs/images/emoji_picker_light.png" width="32%">
  <img alt="The Command-K action panel" src="docs/images/action_panel_light.png" width="32%">
</p>

Dark appearance images are in [docs/images](docs/images).

## Install

1. Download `Runecast-0.1.0-beta.1.dmg` from the
   [latest release](https://github.com/sehyunc/runecast/releases). The disk image is signed with a
   Developer ID and notarized by Apple.
2. Open the disk image and drag **Runecast** onto **Applications**.
3. Open Runecast from the Applications folder. It runs in the background with no
   Dock icon.
4. Press **Option-Space** to show the panel.
5. Type `set up` and press Return to open **Set Up Runecast**.
6. Select **Accessibility** and press Return. Turn on Runecast in System Settings >
   Privacy & Security > Accessibility. Paste from Clipboard History and Emoji needs
   this permission.
7. Optional: select **Make Runecast your default launcher** to use Command-Space.
   When Raycast is installed, Runecast quits it and removes its login item. When
   Spotlight holds Command-Space, Runecast opens Keyboard Shortcuts so that you can
   turn off the Spotlight shortcut. **Restore** reverses the change.

To uninstall, quit Runecast (Command-Q in the panel), delete Runecast.app, and
delete the data folder that is described under [Data and privacy](#data-and-privacy).

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Option-Space | Show or hide the panel (change it in settings.json) |
| Up, Down, Control-K, Control-J | Move the selection |
| Return | Run the primary action |
| Command-Return | Run the second action (Show in Finder for an app) |
| Command-K | Open or close the actions of the selected row |
| Command (hold) | Show the row numbers |
| Command-1 ... Command-9 | Run the row with that number |
| Command-I | Show Info in Finder |
| Option-Command-I | Show Package Contents |
| Shift-Command-C | Copy Path |
| Shift-Command-F | Add to or remove from Favorites |
| Escape | Clear the query, go back, then hide the panel |
| Command-Q | Quit Runecast |

## Settings

Runecast reads `settings.json` in its data folder and applies a change as soon as
you save the file. Set Up Runecast > Hotkey shows the file in Finder. A bad value
writes one error line to the event log and keeps the default.

```json
{
  "hotkey": "cmd+space",
  "appearance": "system",
  "start_at_login": true,
  "favorites": ["Safari", "Mail", "Notes"],
  "command_hotkeys": {
    "command:clipboard_history": "ctrl+shift+v",
    "command:emoji_picker": "ctrl+shift+e",
    "com.apple.Terminal": "ctrl+alt+t"
  }
}
```

| Key | Value | Default |
| --- | --- | --- |
| `hotkey` | Chord that shows the panel, such as `cmd+space` or `f18` | `"alt+space"` |
| `appearance` | `"system"`, `"light"` or `"dark"` | `"system"` |
| `start_at_login` | `true` registers Runecast as a login item; `false` removes it | `false` |
| `favorites` | App titles shown when the query is empty | none |
| `command_hotkeys` | Object of targets and chords; see below | none |

A chord is modifiers (`cmd`, `alt`, `ctrl`, `shift`) and a key joined with `+`, or
a function key alone. A `command_hotkeys` target is `command:clipboard_history`,
`command:emoji_picker`, `command:set_up`, an application bundle identifier, or the
absolute path of an application or a System Settings pane. The chord opens that view
(and hides it on a second press) or opens the application. **Set Hotkey…** in the
Command-K actions records a chord for you.

Run `runecast --help` (the executable is in `Runecast.app/Contents/MacOS`) for the
command line options.

## Data and privacy

Runecast makes no network requests and sends no telemetry. All data stays in
`~/Library/Application Support/dev.runecast.app`:

| File | Content |
| --- | --- |
| `settings.json` | Your settings |
| `favorites.txt` | Favorites added with Shift-Command-F |
| `clipboard_history.tsv`, `clipboard_payloads/` | Clipboard History |
| `launch_usage.tsv` | Launch counts for ranking |
| `events.tsv`, `events.previous.tsv` | Event log (1 MB, one earlier file kept) |

Clipboard History never stores a copy that carries
`org.nspasteboard.ConcealedType`, `org.nspasteboard.TransientType`,
`org.nspasteboard.AutoGeneratedType` or `com.agilebits.onepassword`.
**Copy Diagnostics** (Command-K in Set Up Runecast) copies the version, the macOS
version, the hotkey, the permission status, recent events and the newest crash
report. It never copies clipboard items or search text. Delete the folder to
remove all data.

## Build from source

Requirements: a Mac with Apple silicon, macOS 13 or later, Rust stable with the
`aarch64-apple-darwin` target, Python 3.12 or later, and the Apple command line
developer tools.

```sh
git clone https://github.com/sehyunc/runecast.git
cd runecast
cargo test --workspace
python3 scripts/build_application_bundle.py
open .build/application/Runecast.app
```

The bundle script builds an arm64 release, writes `.build/application/Runecast.app`
and signs it ad hoc unless you configure a signing identity (see
[CONTRIBUTING.md](CONTRIBUTING.md#signing)). An ad hoc build asks for the
Accessibility permission again after each rebuild.

## Contributing

Bug reports and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md)
for the build, test and lint commands and the code standards.

## License

Runecast is released under the [MIT License](LICENSE). Third-party material,
including Rune and the Unicode emoji data, is listed in
[THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).

Runecast is an independent project. It is not affiliated with Raycast or Apple.
