# Making the installers

## Windows

`app/BUILD-INSTALLER.ps1` makes every Windows installer. It writes the setup, its SHA-256 and a note of the source commit in
`app/src-tauri/target/release/bundle/nsis`. It publishes nothing.

| Command | Makes | Needs |
|---|---|---|
| `app\BUILD-INSTALLER.ps1 -Test` | An unsigned installer to try out | A clean checkout of any commit |
| `app\BUILD-INSTALLER.ps1` | An unsigned installer of a release | A clean checkout of the tag `v<version>` |
| `app\BUILD-INSTALLER.ps1 -Sign` | A signed and timestamped installer | The same, and the suite's signing scripts and sign-in |

## Mac

GitHub builds the Mac app, for Apple silicon and macOS 13 or later, with `.github/workflows/mac.yml`. It never publishes.

| How it starts | Makes |
|---|---|
| A pull request or a push to `main` that changes the program | An unsigned check: the tests, the build, and a picture of the window |
| Actions > Mac app > Run workflow, tag box empty | A signed and notarized test `.dmg`, on the run's page |
| Pushing a tag `v<version>`, or Run workflow with the tag typed in | The same from that tag, attached to its draft release |

The signed builds need four repository secrets, under Settings > Secrets and variables > Actions. They are the same as in the
suite's other apps: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID` and `APPLE_PASSWORD`.

## A release

1. Run `cargo test`, `npm --prefix app/ui run typecheck`, and the comparison with metafor in [validation](validation.md).
2. Put the version in `Cargo.toml`, `app/src-tauri/Cargo.toml`, `app/src-tauri/tauri.conf.json` and `app/ui/package.json`,
   and in both `Cargo.lock` files and `app/ui/package-lock.json`. Bring `CHANGELOG.md` up to date.
   Run `python tools/third_party.py` when a component changed: it lists what ships with its license, and both builds check it.
3. Commit everything. With the owner's word, tag that commit: `git tag -a v<version> -m "Prism Meta <version>"`.
4. The owner makes the signed installer from the tag, with the suite's release file for Prism Meta. That file is kept with
   the suite's other release files, outside this repository. It runs `app\BUILD-INSTALLER.ps1 -Sign` in a clean checkout of
   the newest tag.
5. With the owner's word, push the tag. GitHub makes the Mac `.dmg` and puts it on a draft release.
6. Check the Windows installer's signature and SHA-256, and attach both files to the same draft. The owner publishes it once
   it has the Windows and the Mac files.

If the build has to change after tagging, make a new commit. A tag that was never pushed may move to it. A pushed tag never
moves, so the fix gets a new version.
