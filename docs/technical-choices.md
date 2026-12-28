# Technical choices

| Choice | Why |
|---|---|
| Rust engine, React and TypeScript interface, Tauri window | The same as PrismStatistics, so its meta-analysis code and interface parts can be reused |
| Three layers: engine, commands, window | The tests and the browser server use the same commands as the installed program, so what is tested is what ships |
| The desktop app is its own Cargo workspace | The engine's tests stay quick and need no window toolkit |
| Cells keep the text exactly as entered | Every value can be traced to its source. A number column flags text it can't read instead of guessing |
| Each effect size says which statistics and formula it came from | Studies report different things, so one table can mix them. The first complete route is used, and an incomplete row says what it still needs |
| F and p need a direction | Neither has a sign, and a guess could reverse a study's effect |
| Correlations are combined as Fisher's z and reported as r | The usual practice, and its variance depends only on N |
| REML is the usual estimator, with the Knapp-Hartung adjustment off | The same as PrismStatistics, so both programs give one answer. Either can be changed for each analysis |
| Projects are one JSON file, `.pmeta` | Readable by other programs, and versioned so later releases can tell what they are opening |
| Unsaved work is copied every 30 seconds | Offered back after a crash. Each open window keeps its own copy |
| An analysis stores its settings, not its results | The results always fit the study table, and the settings are enough to repeat them |
| Plots are drawn once, as SVG, by the engine | The screen, the files and the report show the same picture |
| Tables and the results paragraph also come from the engine | A number can't differ between the screen, a file and the report |
| Studies from Prism Reference Manager stay linked by their name in the table, with the source's id kept beside it | One study can have many rows, and importing again finds it. References are formatted in that program, which owns citation styles |
| Import reads the whole file as text, and the person confirms where each column goes | Nothing is guessed silently. Decimal commas and old text encodings are converted, and the dialog says so |
| `resvg` stays at the version `svg2pdf` uses | One copy of the SVG reader instead of two |
| Subgroups share one τ² unless the person says otherwise | A subgroup of a few studies can't estimate its own well |
| An effect size without a code for a chosen moderator is left out of the whole analysis | Every table and plot of an analysis is about the same studies, and the list of effect sizes says why one is missing |
| Egger's test, PET and PEESE are weighted regressions with a *t* test | The original form of all three, so the slope and the corrected effect come from one model |
| Bias and influence methods are about the overall summary | They are defined for it, and the screen says so when an analysis has moderators |
| No network connection | From the specification. The window's security policy also blocks it |

## Opening Prism Meta from PrismStatistics

Prism Meta stands alone, and another program can start it with data already filled in:

1. The other program writes a hand-off file (`.pmetax`, see [file formats](file-formats.md)).
2. It runs `prism-meta <that file>`.
3. Prism Meta opens it as a new, unsaved project. It never changes the hand-off file.

If Prism Meta is already open, a second window opens and the first is left alone. The installer doesn't register
`.pmetax` with Windows, because people aren't meant to open those files by double-clicking them. **File > Open project**
does list them, for a file that a program saved without starting Prism Meta.

This side is built. PrismStatistics still needs a menu item that finds the installed program, writes the file and starts it.

## Taken from PrismStatistics

From `prism_statistics` 1.1.0, same owner and license: the colors, window frame and shared styles, the icon set, the menu
bar, the dialog keyboard behaviour, the browser test server and the installer's shortcut fix.

The fixed and random-effects models (`crates/meta-engine/src/model.rs`) are its code too. The effect sizes are written
again here, because this program accepts more kinds of report. Two things differ:

- For risk differences, ½ is added to every cell of a study with an empty one, as metafor does. PrismStatistics 1.1.0
  adds nothing there, so its risk differences differ for such studies.
- Cohen's d without the small-sample correction is offered beside Hedges' g.

The Word documents and the look of the plots are its design as well.

The distributions come from the shared `prismqda-stats` crate, at the tag PrismStatistics uses.
