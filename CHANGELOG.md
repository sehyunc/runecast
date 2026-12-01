# Changelog

All notable changes to Runecast are listed in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [0.1.0-beta.1] - 2026-12-01

The first public beta.

### Added

- Search for applications and System Settings panes, ranked by match quality and
  by how often and how recently you open each item. Typing errors are tolerated.
- Calculator: type an expression such as `12*7+3`, `240 + 15%` or `2^10` and
  press Return to copy the result.
- Clipboard History with a detail pane, type filter and day sections. Items that
  apps mark as concealed, transient or auto-generated are never stored.
- Search Emoji & Symbols: a grid of emoji and symbols, searchable by name and
  keyword, from Unicode and CLDR data.
- Command-K action panel with a filter field and shortcuts for each action.
- Hold Command to show row numbers; Command-1 to Command-9 run that row.
- Per-command hotkeys for commands, applications and System Settings panes.
- Set Up Runecast checklist: Accessibility permission, hotkey conflicts, start
  at login, and Make Runecast your default launcher (moves Command-Space from
  Raycast or Spotlight, and can restore it).
- Light and dark appearance, settings.json that reloads on save, and Copy
  Diagnostics for problem reports.
- Fully offline: no network requests and no telemetry.

[0.1.0-beta.1]: https://github.com/sehyunc/runecast/releases/tag/v0.1.0-beta.1
