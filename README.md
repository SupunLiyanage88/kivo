# Kivo

Kivo is a Windows-first, offline workspace for developers. v0.1 delivers the local foundation:
multiple local workspaces, topics, projects, a consistent navigation shell and a private boot path.
Later milestones (notes, capture, floating sticky windows, vault, backup, installer, sync) are
described in `docs/superpowers/plans/` and tracked in `docs/progress.md`.

## Requirements

- Windows 11 x64 with WebView2 runtime
- Node.js LTS (tested with v22.18.0) and pnpm (tested with 11.22.0)
- Rust stable MSVC toolchain (tested with 1.100.1) with `rustfmt` and `clippy`
- Visual Studio C++ build tools and Windows SDK

## Develop and run

```powershell
pnpm install
pnpm tauri dev
```

`pnpm tauri dev` starts Vite on `http://127.0.0.1:1420` and the desktop window.

## Checks

```powershell
pnpm lint
pnpm typecheck
pnpm test
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

Debug desktop binary: `pnpm tauri build --debug --no-bundle`
(`src-tauri\target\debug\kivo.exe`). A debug build loads the Vite dev URL, so run `pnpm dev`
beside it, or use `pnpm tauri dev`.

## Local data

- Workspace registry: `%LOCALAPPDATA%\Kivo\registry.json` (previous generation kept as
  `registry.prev.json`).
- Private workspace data: `%LOCALAPPDATA%\Kivo\workspaces\<workspace-id>\` containing `kivo.db`,
  `recovery\`, `cache\` and `staging\`.
- Workspace folder (the folder you choose): `.kivo-workspace` marker plus `Projects\`, `Inbox\`,
  `General\`, `Attachments\`, `Templates\`. Markdown files will be written here from v0.2.
  Kivo never puts its private database in this folder.
- Each new project gets `Projects\<slug>-<short-id>\Notes\`.

The workspace root must be a new or empty folder. It cannot overlap Kivo's private data or
another workspace root.

## Setup and recovery steps

1. **First run:** choose a workspace name (default `Personal`), click **Browse…**, pick a new or
   empty folder, then **Create workspace**.
2. **Second workspace:** open the workspace menu in the top bar → **Create workspace…** or use
   Settings → Workspace. Each workspace has its own database and folder.
3. **Folder missing:** if the chosen folder is disconnected, Kivo opens a recovery screen. It does
   not recreate the folder and does not delete records. Use **Locate folder** to point at the moved
   folder (its `.kivo-workspace` marker must match), **Retry** after restoring the folder, or
   **Choose another workspace**. **Cancel** returns to the workspace list.
4. **Corrupt registry:** Kivo recovers the previous registry generation once. If both files are
   unreadable it shows an error with Retry and a copyable diagnostic ID and leaves files intact.
5. **Restore a trashed project with a name collision:** open **Trash**, click **Restore**, and
   enter a different name in the dialog. Both projects are kept.
6. **Duplicate instance:** launching Kivo again focuses the existing main window.
7. **Reset a disposable development profile:** remove `%LOCALAPPDATA%\Kivo` only after closing
   Kivo. Never do this on a workspace you want to keep.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+K` | Search actions (command palette) |
| `Ctrl+,` | Settings |
| `F2` | Rename the current project outside editors |
| `F6` | Move focus between navigation and content |
| `Esc` | Dismiss the topmost dialog or menu |
| `Enter` | Submit in name fields; add a tag in the tag field |
| `Tab` / `Shift+Tab` | Move focus; dialogs trap focus |
| Arrow keys on the sidebar splitter | Resize navigation in 8px steps |
| Double-click the splitter | Reset navigation width |

## Architecture

React views → typed IPC client (`src/services/ipc.ts`) → Rust Tauri commands → domain services →
SQLite (SQLx) and OS adapters. Rust owns durable writes, validation, workspace registry and
SQLite. Zustand holds transient navigation state only. UI tokens are in `src/styles/tokens.css`.
The application icon and About view use the supplied `K Logo.png` (copied to
`public/k-logo.png` and derived icon sizes in `src-tauri/icons/`).

## Limits in v0.1

- No notes, tasks, snippets, commands, sticky windows, vault or sync yet. Only implemented
  navigation entries appear.
- No network features, no telemetry, no remote fonts or scripts.
- Windows Hello enforcement is not enabled; see `docs/decisions/0001-windows-auth.md`.
