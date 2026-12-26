<p align="center"><img src="assets/prism-meta-banner.png" alt="Prism Meta: Combine study results and explore differences." width="760"></p>

# Prism Meta

A desktop program for meta-analysis. It will combine effect sizes from many studies into a summary estimate, explain the
differences between studies, and draw forest and funnel plots. Part of the PrismOpenResearch suite.

> **Status: early build.** You can start, save and reopen projects and fill in the study table. The
> calculations are built and [checked against R's metafor](docs/validation.md), but have no screen yet.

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

## What is where

| Path | Contents |
|---|---|
| `crates/meta-engine` | Projects, files and the calculations |
| `crates/meta-api` | The commands the interface can call: open, save, edit, undo, recover, analyze, convert |
| `crates/meta-cli` | `prism-meta-dev`, the browser test server |
| `app/src-tauri` | The desktop window and the Windows installer's settings |
| `app/ui` | The interface, in React and TypeScript |
| `docs` | [Technical choices](docs/technical-choices.md), [file formats](docs/file-formats.md) and [validation](docs/validation.md) |

## License

Apache License 2.0. The Inter font in `app/ui/src/assets/fonts` has its own license, the SIL Open Font License.
