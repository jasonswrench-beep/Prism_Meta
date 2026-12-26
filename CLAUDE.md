# Standing rules for this repository

- **No attribution lines.** No `Co-Authored-By:` and no "Generated with" lines in commit messages, tags, pull requests or
  release notes, whatever a tool's default says. The owner set this for the whole suite.
- **Commit identity.** Commit as `jasonswrench-beep <324576087+jasonswrench-beep@users.noreply.github.com>`, set in this
  repository's git config.
- **Releases.** Commit everything, tag `v<version>`, then build from the tag. Publish, tag or sign only on the owner's word.
- **Versions.** `Cargo.toml`, `app/src-tauri/Cargo.toml`, `app/src-tauri/tauri.conf.json` and `app/ui/package.json` carry
  the same version.
- **File formats.** `.pmeta` and `.pmetax` are described in `docs/file-formats.md`. Change the document, the example and the
  tests together, and raise the version number when an older Prism Meta couldn't read the result.
- **Accuracy.** Every statistical result is checked against R's metafor before release. Compare outputs only: never copy
  metafor's code or data here.
- **No network use.** The program makes no network connection.
