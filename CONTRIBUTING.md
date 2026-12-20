# Contributing

## Setup

```sh
# Arch / CachyOS
sudo pacman -S --needed base-devel rustup webkit2gtk-4.1 xdotool librsvg
rustup default stable
cargo install dprint --locked      # formats Markdown, YAML, JSON, HTML, CSS and JS
# Optional: check commit messages when committing
cargo install committed --locked
git config core.hooksPath .githooks
```

On Windows, install [Rust](https://rustup.rs) with the MSVC build tools; WebView2
is already part of Windows 10 and 11. The LED code for each system lives in
`crates/rpmbridge-core/src/leds/` (`sysfs.rs` for Linux, `hid.rs` for Windows).

## Layout

| Path                    | What it is                                                                                |
| ----------------------- | ----------------------------------------------------------------------------------------- |
| `crates/rpmbridge-core` | GUI-free logic: telemetry parsers, LED mapping, sysfs and HID access                      |
| `crates/rpmbridge-scs`  | ETS2/ATS telemetry plugin (a library loaded by the game); the only crate allowed `unsafe` |
| `src-tauri`             | Tauri app: window, commands and the bridge between core and UI                            |
| `ui`                    | Plain HTML/CSS/JS UI, no bundler; translations live in `ui/i18n.js`                       |
| `assets`                | Logo and icon sources (SVG)                                                               |
| `packaging`             | udev rule, the in-game app for Assetto Corsa, and distribution files                      |

## Before opening a PR

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
dprint check
```

Every PR needs the checks to pass and an approval from the maintainer (see
`.github/CODEOWNERS`) before it can be merged. Pushing new commits after an approval asks for
a new review.

## Language

Everything is written in English first: code, comments, commits, docs and UI strings. The UI
ships with English and Brazilian Portuguese; when adding a UI string, add the key to both
dictionaries in `ui/i18n.js`. Errors coming from Rust are sent as codes (`Problem`) and
translated in the UI.

## Commits and versions

Commits follow [Conventional Commits](https://www.conventionalcommits.org/) and are checked by
committed (CI and the optional hook, rules in `committed.toml`). PRs are squash-merged, so the PR title becomes the commit on
`main` and must follow the same format.

| Type                                                               | Next version (while 0.x)                         |
| ------------------------------------------------------------------ | ------------------------------------------------ |
| `fix:`                                                             | patch (0.1.**1**)                                |
| `feat:`                                                            | patch (0.1.**1**); minor from 1.0                |
| `feat!:` or a `BREAKING CHANGE:` footer                            | minor (0.**2**.0); major from 1.0                |
| `docs:`, `chore:`, `ci:`, `refactor:`, `test:`, `build:`, `style:` | listed in the changelog, no release on their own |

Examples:

```
feat(forza): show current gear in the UI
fix(leds): reconnect when the wheel is plugged back in
```

### How a release happens

1. On every push to `main`, [release-plz](https://release-plz.dev) opens or updates a
   `chore: release vX.Y.Z` PR with the new version in `Cargo.toml` and `CHANGELOG.md`.
   It runs as the repository's release GitHub App (`RELEASE_APP_CLIENT_ID` variable and
   `RELEASE_APP_PRIVATE_KEY` secret), so the release PR gets CI checks like any other PR.
2. Merging that PR creates the `vX.Y.Z` tag and a **draft** GitHub release.
3. The `Release assets` workflow builds the AppImage and a tarball with the binary on
   Ubuntu 22.04 and the NSIS installer on Windows, signs the AppImage and the installer for the
   in-app updater (`.sig` files and `latest.json`), writes `SHA256SUMS`, attests the build
   provenance of every file, attaches them to the draft and publishes it. PRs don't build
   release files; CI only runs clippy and tests on Linux and Windows.

Releases are immutable once published, and `v*` tags can't be moved or deleted. Don't change
the version by hand. To rebuild the files of a release that is still a draft, run the
`Release assets` workflow by hand with its tag.

### Updater signing key

The in-app updater only installs AppImages and installers signed with the key whose public half is in
`src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). The private key and its password live
only in the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets. If
they're lost or leaked, generate a new pair with `cargo tauri signer generate` (`cargo install tauri-cli --locked`), replace
the secrets and the public key, and note in the release that users must download that version
by hand once: older installs can't verify updates signed with the new key.

## Adding a game

1. Write the parser in `crates/rpmbridge-core/src/telemetry/<game>.rs`, returning a `Sample`.
2. Add the variant to `Game` and a test with a sample packet.
3. Document in the README how to turn on telemetry in the game.
4. Add its listener (enabled + default port) to `Config`, and its key and label to `CONFIG_KEY`
   and `GAME_LABELS` in `ui/main.js`, with any help text in both languages.

Packets that stand alone only need the parser. If the game must be asked for data or the app
has to remember something between packets (Assetto Corsa), implement `telemetry::Session` and
pick the game's `Transport` (listen, listen for broadcasts, or connect to the game).

Games without UDP telemetry need something that runs inside the game and sends it, like the
ETS2/ATS plugin in `crates/rpmbridge-scs`.
