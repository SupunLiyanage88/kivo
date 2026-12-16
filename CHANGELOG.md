# Changelog

All notable changes to Kivo are recorded here. Versions follow the milestone plans.

## 0.1.0 — Desktop foundation

### Added
- Offline private boot path: versioned atomic workspace registry with previous-generation recovery,
  per-workspace SQLite database, immutable `0001_foundation.sql` migration and pre-upgrade backup.
- Workspace lifecycle: create from an empty folder with marker + resumable creation intent,
  switch, retry, marker-checked relink and explicit recovery screen. Missing roots are never
  recreated.
- Topics and projects: transactional save, list/filter/pagination, archive/unarchive, trash,
  restore with rename-or-cancel collision handling, topic trash with project detachment, tags,
  change records, idempotency receipts and validation.
- Desktop shell: toolbar, resizable sidebar (keyboard + double-click reset), project list pane,
  project overview, Home (recent + pinned), Trash, Settings, command palette, undo toast, status
  bar, dark/light/system themes, blue/teal/violet accents, reduced motion, forced-colors rules.
- Accessible dialogs (initial focus, focus trap, Escape, focus return), inline validation,
  keyboard-only project creation and edit-cancel flows.
- Rust key-provider contract (`KeyProvider`, `KeyManager`) that never falls back automatically on
  denied, cancelled or unverified verification; unverified Windows Hello provider placeholder.
- Tauri 2 configuration with narrow capabilities (main window, `core:default` only), strict CSP,
  single-instance focus, Rust-mediated folder picker grants.

### Verified
- `pnpm lint`, `pnpm typecheck`, `pnpm test` (7 tests), `pnpm build`, `cargo fmt --check`,
  `cargo clippy -D warnings`, `cargo test --locked` (12 tests), debug desktop binary build and
  isolated-profile boot smoke run. Details in `docs/evidence/v0.1.md`.

### Not included
- Native interactive walkthrough evidence (screenshots, read-only root, duplicate instance UI
  check, high contrast / narrow visual review) remains open.
- Features from v0.2 through v1.1.
