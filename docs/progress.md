# Kivo implementation progress

Target: complete build through v1.1. Resume from the first unverified dependency.
Environment: Windows 11 Home 10.0.26300, Git Bash, Node v22.18.0, pnpm 11.22.0,
rustc 1.100.1 / cargo 1.100.1 (`stable-x86_64-pc-windows-msvc`), Visual Studio 2022 with C++
build tools, Windows SDK 10.0.26100.0, WebView2 runtime 158.0.4370.61, Tauri CLI 2.13.1.
No Git checkout existed at start; no remote was initialized. Local file-level change summary is
kept in this file and `docs/evidence/v0.1.md`.

States: planned, active, blocked, verified.

| Task | State | Evidence | Next action |
|---|---|---|---|
| v0.1-01 | verified | `cargo test --test v0_1 boot_offline` pass; registry recovery, PRAGMA and receipt tests pass; `cargo test --locked` 12/12; clippy/fmt pass; `docs/evidence/v0.1.md` | Done |
| v0.1-02 | verified | `missing_root`, `workspace_create_rejects_internal_and_overlapping_roots` pass; WorkspacePicker, RecoveryScreen; UI recovery test passes | Done |
| v0.1-03 | verified | `project_restore_collision`, `topic_trash_detaches_projects_and_writes_changes`, `project_validation_and_pagination`, `folder_keys_...` pass | Done |
| v0.1-04 | verified | `keyboard_project` + 6 UI tests pass; `pnpm lint`, `typecheck`, `build` exit 0; topic form/menu tested | Done |
| v0.1-05 | verified (engineering) | `denied_never_unwraps`, `production_grants_are_narrow` pass; `UnverifiedHelloProvider` releases no key; `docs/decisions/0001-windows-auth.md` written | Windows Hello hardware spike before v0.5 |
| v0.1-gate | active | Debug binary builds (`pnpm tauri build --debug --no-bundle` exit 0); isolated-profile boot smoke created registry via real IPC. Interactive walkthrough, screenshots, read-only root, duplicate-instance UI focus, narrow/high-contrast visual review and Hello hardware spike not executed in this session | Run the native walkthrough under a disposable profile, capture screenshots, then close the gate |
| v0.2-01 | planned | Not started | Write red `round_trip_unknown` test, then notes codec and `0002_knowledge.sql` |
| v0.2-02..06 | planned | Not started | After v0.2-01 |
| v0.3-01..06 | planned | Not started | After v0.2 gate |
| v0.4-01..06 | planned | Not started | After v0.3 gate |
| v0.5-01..06 | planned | Not started | After v0.4 gate and Windows Hello spike |
| v0.6-01..06 | planned | Not started | After v0.5 gate |
| v1.0-01..06 | planned | Not started | After v0.6 gate |
| v1.1-01..06 | planned | Not started | After v1.0 gate |

## Resume instruction

Read `docs/superpowers/plans/START-HERE.md`, then this file. Continue **v0.2-01** with
`round_trip_unknown` (or close the open v0.1 native walkthrough items first). Keep the full
target v1.1. Do not mark v0.1-gate verified until the interactive walkthrough evidence exists.

## v0.1 change summary (no Git)

- Project scaffold: `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `vite.config.ts`,
  `tsconfig*.json`, `eslint.config.js`, `index.html`, `.gitignore`, `public/k-logo.png`,
  `src-tauri/icons/*` (derived from `K Logo.png`).
- Rust: `src-tauri/Cargo.toml`, `Cargo.lock`, `build.rs`, `tauri.conf.json`,
  `capabilities/main.json`, `migrations/0001_foundation.sql`; `src/app/{bootstrap,clock,context,error,state}.rs`;
  `src/infrastructure/{database,filesystem,registry}.rs`;
  `src/modules/{workspace,projects,settings}`; `src/security/key_provider.rs`;
  `src/platform/windows/mod.rs`; `src/commands/{workspace,projects,settings}.rs`;
  `tests/v0_1.rs`.
- Frontend: `src/main.tsx`; `src/styles/{tokens,base}.css`; `src/app/{App,Shell,store,uiStore,format}.ts(x)`;
  `src/services/{ipc,types}.ts`; `src/components/ProblemAlert.tsx`;
  `src/components/ui/{Dialog,Menu}.tsx`;
  `src/features/workspace/{WorkspacePicker,RecoveryScreen}.tsx`;
  `src/features/home/Home.tsx`;
  `src/features/projects/{ProjectsList,ProjectForm,TopicForm,ProjectOverview}.tsx`;
  `src/features/trash/TrashView.tsx`; `src/features/settings/SettingsView.tsx`;
  `src/features/search/CommandPalette.tsx`; `tests/{setup.ts,mockIpc.ts,v0_1.test.tsx}`.
- Docs: `README.md`, `CHANGELOG.md`, `docs/progress.md`, `docs/evidence/v0.1.md`,
  `docs/decisions/0001-windows-auth.md`, `docs/help/{index,shortcuts}.md`.

## Environment notes

- Automated checks use temporary roots (`%TEMP%\kivo-v01-*`) and a fake key provider or mocked
  IPC. They never point at the developer's real application data.
- Free disk after the debug desktop build: ~1.8 GiB. Clean `src-tauri/target` artifacts or free
  space before release packaging and further heavy native builds.

## External / environment blockers

1. **Interactive native walkthrough not executed.** This session has no interactive desktop
   evidence capture (no screenshots, read-only root test, duplicate-instance focus test, or
   visual narrow/high-contrast review). Engineering checks pass; the v0.1 exit gate stays open
   for these items.
2. **Windows Hello hardware spike not executed** (needed before v0.5; see
   `docs/decisions/0001-windows-auth.md`). Vault Hello remains disabled until verified.
3. **Disk space (~1.8 GiB free).** Further builds and v0.6 packaging need space freed.
4. Milestones v0.2 through v1.1 are not started. They require substantial new implementation
   (Markdown files, editor, watcher, conflicts, FTS5, tasks, library, resources, capture, native
   sticky windows, tray, shortcuts, notifications, vault cryptography, backup/restore, installer,
   updater, benchmarks, accessibility audit, sync relay/client). None is claimed complete.
