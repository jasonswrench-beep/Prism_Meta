# Making a Windows installer

`app/BUILD-INSTALLER.ps1` makes every installer. It writes the setup, its SHA-256 and a note of the source commit in
`app/src-tauri/target/release/bundle/nsis`. It publishes nothing.

| Command | Makes | Needs |
|---|---|---|
| `app\BUILD-INSTALLER.ps1 -Test` | An unsigned installer to try out | A clean checkout of any commit |
| `app\BUILD-INSTALLER.ps1` | An unsigned installer of a release | A clean checkout of the tag `v<version>` |
| `app\BUILD-INSTALLER.ps1 -Sign` | A signed and timestamped installer | The same, and the suite's signing scripts and sign-in |

## A release

1. Run `cargo test`, `npm --prefix app/ui run typecheck`, and the comparison with metafor in [validation](validation.md).
2. Put the version in `Cargo.toml`, `app/src-tauri/Cargo.toml`, `app/src-tauri/tauri.conf.json` and `app/ui/package.json`,
   and in both `Cargo.lock` files and `app/ui/package-lock.json`. Bring `CHANGELOG.md` up to date.
3. Commit everything. With the owner's word, tag that commit: `git tag -a v<version> -m "Prism Meta <version>"`.
4. The owner makes the signed installer from the tag, with the suite's release file for Prism Meta. That file is kept with
   the suite's other release files, outside this repository. It runs `app\BUILD-INSTALLER.ps1 -Sign` in a clean checkout of
   the newest tag.
5. Check the installer's signature and SHA-256, and attach both files to a draft release. The owner publishes it.

If the build has to change after tagging, make a new commit. A tag that was never pushed may move to it. A pushed tag never
moves, so the fix gets a new version.
