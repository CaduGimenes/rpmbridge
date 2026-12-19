# RPM Bridge — notes for Claude

See README.md (usage), GAMES.md (game setup) and CONTRIBUTING.md (layout, language, commits,
releases).

- Everything is written in English first: code, comments, commits, PRs, docs and UI strings.
  UI strings go through `ui/i18n.js` with both `en` and `pt-BR`; Rust sends `Problem` codes,
  never user-facing text.
- PRs: short and plain, like a person wrote them.
- Never decide anything without the maintainer's explicit approval: method, fallback or
  heuristic, UI text, config or extra scope. Approving one thing doesn't approve suggestions made
  with it. When data is missing, ask; don't guess.
- On every change, review all the Markdown docs (README.md, GAMES.md, CONTRIBUTING.md,
  CLAUDE.md, SECURITY.md, THIRD_PARTY_NOTICES.md, templates in `.github/`) and update whatever the change made stale, in the same
  PR.
- **Never** add a Claude `Co-Authored-By` trailer or a "Generated with Claude Code" footer to
  commits or PRs.
- Version and CHANGELOG belong to release-plz: don't edit `version` in Cargo.toml by hand.
- `main` is protected: every change goes through a squash-merged PR with passing checks.
- Release files (AppImage, tarball, Windows installer, ETS2/ATS plugin zip, SHA256SUMS, attestations) are built only by the
  `Release assets` workflow, after a release is cut, and it publishes the draft release.
  Don't build them on PRs or locally.
- The updater (`src-tauri/src/updates.rs`) reads `latest.json` from the latest release; the
  workflow signs the AppImage and the installer with the `TAURI_SIGNING_*` secrets. Never change
  `plugins.updater.pubkey` unless rotating the key (see CONTRIBUTING.md).
- Actions are pinned by commit SHA with the version in a comment; Dependabot keeps them updated.
- New logic goes in `rpmbridge-core` with tests; `src-tauri` only bridges to the UI.
- `crates/rpmbridge-scs` is the only crate with `unsafe` (the game's C API): every unsafe block
  needs a `// SAFETY:` comment, and the struct layouts are checked against the SDK sizes in tests.
- The app runs on the gaming PC (CachyOS). On the dev server, build through Docker (local image
  `rpmbridge-build`: Arch + Rust + WebKitGTK):
  `docker run --rm -u "$(id -u):$(id -g)" -e CARGO_HOME=/cargo -v rpmbridge-cargo:/cargo -v "$PWD":/src -w /src rpmbridge-build cargo test --workspace`
