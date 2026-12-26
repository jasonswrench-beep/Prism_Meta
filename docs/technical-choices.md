# Technical choices

| Choice | Why |
|---|---|
| Rust engine, React and TypeScript interface, Tauri window | The same as PrismStatistics, so its meta-analysis code and interface parts can be reused |
| Three layers: engine, commands, window | The tests and the browser server use the same commands as the installed program, so what is tested is what ships |
| The desktop app is its own Cargo workspace | The engine's tests stay quick and need no window toolkit |
| Cells keep the text exactly as entered | Every value can be traced to its source. A number column flags text it can't read instead of guessing |
| Projects are one JSON file, `.pmeta` | Readable by other programs, and versioned so later releases can tell what they are opening |
| Unsaved work is copied every 30 seconds | Offered back after a crash. Each open window keeps its own copy |
| No network connection | From the specification. The window's security policy also blocks it |

## Opening Prism Meta from PrismStatistics

Prism Meta stands alone, and another program can start it with data already filled in:

1. The other program writes a hand-off file (`.pmetax`, see [file formats](file-formats.md)).
2. It runs `prism-meta <that file>`.
3. Prism Meta opens it as a new, unsaved project. It never changes the hand-off file.

If Prism Meta is already open, a second window opens and the first is left alone. The installer doesn't register
`.pmetax` with Windows, because people aren't meant to open those files by hand.

This side is built. PrismStatistics still needs a menu item that finds the installed program, writes the file and starts it.

## Taken from PrismStatistics

From `prism_statistics` 1.1.0, same owner and license: the colors, window frame and shared styles, the icon set, the menu
bar, the dialog keyboard behaviour, the browser test server and the installer's shortcut fix. The calculations follow in
the next step.
