<p align="center"><img src="assets/prism-meta-banner.png" alt="Prism Meta: Combine study results and explore differences." width="760"></p>

# Prism Meta

A desktop program for meta-analysis. It combines effect sizes from many studies into a summary estimate and draws
forest and funnel plots. Part of the PrismOpenResearch suite.

> **Status: early build, not yet released.** The results are [checked against R's metafor](docs/validation.md).

What it does now:

- A study table with a row for each effect size. Studies can report different statistics, and each row shows its effect
  size or what it still needs
- Import from CSV and Excel, and studies with their citations from Prism Reference Manager
- Fixed and random-effects models, with heterogeneity and prediction intervals. Each analysis keeps its settings
- Subgroups with a test of their differences, and meta-regression
- Publication bias: Egger's test, rank correlation, trim and fill, PET and PEESE
- Leave-one-out, outliers and influential studies
- Forest, funnel and bubble plots, saved as PNG, PDF or SVG
- Tables in APA style, a results paragraph, and a report saved as a Word document
- A calculator that converts among effect sizes

## Build and run

You need Rust 1.92 or later and Node 22 or later.

```bash
npm --prefix app/ui ci
cd app && ui/node_modules/.bin/tauri dev      # the desktop window
```

To run the interface in a browser instead:

```bash
npm --prefix app/ui run build
cargo run -p meta-cli                         # then open http://127.0.0.1:4327
```

Test with `cargo test` and `npm --prefix app/ui run typecheck`.

On Windows, `app\BUILD-INSTALLER.ps1 -Test` makes an installer to try out. GitHub builds the
Mac app. [Making the installers](docs/releasing.md) covers both, and releases.

## What is where

| Path | Contents |
|---|---|
| `crates/meta-engine` | Projects, files, calculations, plots and reports |
| `crates/meta-api` | The commands the interface can call: open, save, edit, import, analyze, export |
| `crates/meta-cli` | `prism-meta-dev`, the browser test server |
| `app/src-tauri` | The desktop window and the installers' settings |
| `app/ui` | The interface, in React and TypeScript |
| `docs` | [Technical choices](docs/technical-choices.md), [file formats](docs/file-formats.md), [validation](docs/validation.md) and [releasing](docs/releasing.md) |

## License

Apache License 2.0. The Inter font in `app/ui/src/assets/fonts` has its own license, the SIL Open Font License.
[THIRD-PARTY.md](THIRD-PARTY.md) lists the components others wrote and their licenses.
