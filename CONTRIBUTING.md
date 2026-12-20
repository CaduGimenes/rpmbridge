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

On Windows, install [Rust](https://rustup.rs) with the MSVC build tools.

## Layout

| Path                    | What it is                                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------------------- |
| `crates/rpmbridge-core` | GUI-free logic: telemetry parsers, LED mapping, sysfs (`leds/sysfs.rs`) and HID (`leds/hid.rs`) |
| `crates/rpmbridge-scs`  | ETS2/ATS telemetry plugin (a library loaded by the game); the only crate allowed `unsafe`       |
| `src-tauri`             | Tauri app: window, commands and the bridge between core and UI                                  |
| `ui`                    | Plain HTML/CSS/JS, no bundler; translations in `ui/i18n.js`                                     |
| `assets`                | Logo, icon sources (SVG) and the README screenshot                                              |
| `packaging`             | udev rule, the in-game app for Assetto Corsa, and distribution files                            |

## Before opening a PR

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
dprint check   # dprint fmt to fix
```

CI runs the same checks.

## Language

Code, comments, commits and docs are in English. The UI has English and Brazilian Portuguese:
a new UI string needs its key in both dictionaries in `ui/i18n.js`. Rust doesn't send text to
the UI, only error codes (`Problem`), which the UI translates.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/), checked by committed in CI and in
the optional commit hook (rules in `committed.toml`). PRs are squash-merged, so the PR title becomes the commit on `main` and
has to follow the format too.

| Type                                                               | Next version (while 0.x)                         |
| ------------------------------------------------------------------ | ------------------------------------------------ |
| `fix:`                                                             | patch (0.1.**1**)                                |
| `feat:`                                                            | patch (0.1.**1**); minor from 1.0                |
| `feat!:` or a `BREAKING CHANGE:` footer                            | minor (0.**2**.0); major from 1.0                |
| `docs:`, `chore:`, `ci:`, `refactor:`, `test:`, `build:`, `style:` | listed in the changelog, no release on their own |

```
feat(forza): show current gear in the UI
fix(leds): reconnect when the wheel is plugged back in
```

## Adding a game

1. Write the parser in `crates/rpmbridge-core/src/telemetry/<game>.rs`, returning a `Sample`.
2. Add the variant to `Game` and a test with a sample packet.
3. Add its listener (enabled + default port) to `Config`, and its key and label to `CONFIG_KEY`
   and `GAME_LABELS` in `ui/main.js`, with any help text in both languages.
4. Add the setup steps to [GAMES.md](GAMES.md), and the game to the list in the README and to
   the Game dropdown in `.github/ISSUE_TEMPLATE/bug.yml`. If it opens a new port or runs code
   inside the game, update the Scope in SECURITY.md.

A game whose packets stand alone only needs the parser. If the app has to ask the game for data
or keep state between packets (like Assetto Corsa), implement `telemetry::Session` and pick the
game's `Transport`: listen, listen for broadcasts, or connect to the game.

Games without UDP telemetry need something running inside the game to send it, like the ETS2/ATS
plugin in `crates/rpmbridge-scs`.

## Releases (maintainer notes)

Don't change the version or CHANGELOG.md by hand; release-plz does it.

1. On every push to `main`, [release-plz](https://release-plz.dev) opens or updates a
   `chore: release vX.Y.Z` PR that bumps `Cargo.toml` and `CHANGELOG.md`. It runs as the
   repository's release GitHub App (`RELEASE_APP_CLIENT_ID` variable, `RELEASE_APP_PRIVATE_KEY`
   secret), so CI runs on that PR like on any other.
2. Merging it creates the `vX.Y.Z` tag and a draft GitHub release.
3. The `Release assets` workflow builds the AppImage and the tarball on Ubuntu 22.04 and the
   NSIS installer on Windows, signs the AppImage and the installer for the updater (`.sig` files
   and `latest.json`), writes `SHA256SUMS`, attests every file, attaches them to the draft and
   publishes it.

PRs never build release files; their CI only runs clippy and tests on Linux and Windows.
Published releases are immutable and `v*` tags can't be moved or deleted. To rebuild the files
of a release that is still a draft, run `Release assets` by hand with its tag.

### Updater signing key

The updater only installs files signed with the key whose public half is in
`src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). The private key and its password exist
only as the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` secrets. If
they're lost or leaked, generate a new pair with `cargo tauri signer generate` (`cargo install tauri-cli --locked`), replace
the secrets and the public key, and say in the release notes that this version has to be
downloaded by hand: older installs can't verify updates signed with the new key.
