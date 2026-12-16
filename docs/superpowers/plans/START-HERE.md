# Kivo | Coding agent handbook

Windows-first desktop workspace for developers. Build a reliable offline project notebook, then add capture, floating reminders, a separately protected vault and optional encrypted sync. The first successful user journey is to create a project, write a note, find it and open the same Markdown file in VS Code.

## Paste this into the coding agent

> Build Kivo in this workspace from the enclosed specifications. Read START-HERE.md and the target release plan before coding. Target the complete build through v1.1 unless I specify a smaller milestone. Begin with v0.1. If given a later target, verify earlier gates and implement missing prerequisites in order. For a full build proceed through v1.1 in sequence, keeping each release runnable. Inspect existing work and preserve it. Implement working functionality, tests and documentation. Run the checks, repair failures, and update the progress log after each task. Continue through independent work when blocked. Report genuine external dependencies explicitly. Do not publish, pay for services, use real secrets, sign with production keys or change real user data as part of development. Stop at the requested target with commands, test results and residual risks.

## Release map

| Read in order | Deliverable | Demonstration |
|---|---|---|
| [v0.1](v0.1-foundation.md) | Desktop foundation | Create a workspace and project, restart offline |
| [v0.2](v0.2-knowledge.md) | Knowledge | Edit a real file from two editors and recover both changes |
| [v0.3](v0.3-productivity.md) | Developer tools | Capture a task, find a snippet, open a project resource |
| [v0.4](v0.4-floating-workspace.md) | Windows integration | Hide main, keep stickies live, restore after display change |
| [v0.5](v0.5-vault.md) | Local vault | Import a synthetic .env, lock, recover on a clean profile |
| [v0.6](v0.6-beta.md) | Beta | Install, measure, back up, restore and test upgrades |
| [v1.0](v1.0-stable.md) | Local stable release | Prove safety, compatibility, accessibility and release readiness |
| [v1.1](v1.1-sync.md) | Optional cloud | Two offline devices reconcile through a ciphertext service |

These are cumulative milestones. Each plan includes its own implementation brief and test procedure. Keep the handbook beside the plans for shared contracts. The feature sections in each plan are the product specifications. More specific release rules refine the shared defaults. Record justified deviations in `docs/decisions/NNNN-topic.md` with options, impact, migration and test evidence. Preserve privacy, offline operation and user data through every change.

## Working agreement

1. Work in the actual application root. It may contain only this pack and `K Logo.png`. Avoid overwriting assets or other work with a scaffold. Inspect instructions, installed tools and the working tree. If a Git checkout exists, review changes per task and make local checkpoints when permitted. Do not initialize a remote.
2. Create `docs/progress.md` listing release, task, state, files, exact checks, measured result, environment, remaining issue and next action. States are planned, active, blocked, verified. Resume from the first unverified dependency. Re-run previous gates when changing shared behavior.
3. Use synthetic data and temporary workspaces. Never let automated tests point at the developer's real application data. Inject file root, clock, identifiers, clipboard, OS services, key provider and network. Simulated checks and Windows device checks need separate results.
4. Start each task with its named acceptance test. Follow the red, green, refactor procedure in the plan. Keep changes small. Include loading, cancellation, error and retry behavior. Eliminate placeholders, dead controls and seeded demo data from production.
5. Before advancing, update `CHANGELOG.md`, user help, schema notes and `docs/evidence/<version>.md`. Include commit or source digest, toolchain, commands with exit codes, screenshots of required states with synthetic data, performance samples when applicable, skipped checks and reasons. Never fabricate evidence. A successful build alone cannot verify native behavior.
6. If an external dependency is missing, finish local implementation and tests, leave the affected feature disabled, mark its release gate blocked and continue independent tasks within scope. Publishing, real account setup, signing credentials and independent security review require separate coordination.

## Agent handoff across sessions

Keep implementation progress outside these immutable plans. Use one row per numbered task in `docs/progress.md`. The required task key is the release followed by its two-digit task number. At each pause include a copyable resume instruction such as “Read START-HERE.md, then progress.md. Continue v0.2-03 with external_edit_during_save. Keep the full target v1.1.” Use the real state in place of this example.

| Task | State | Evidence | Next action |
|---|---|---|---|
| v0.1-01 | planned | No checks yet | Verify build tools and scaffold in an empty folder |

Track two separate outcomes. Engineering completion requires working code and all available checks. Release approval additionally requires real hardware, review and signing evidence wherever specified. Work locally on later features if a previous gate is blocked only by external review or credentials. Never ship around a failed gate. For each numbered task, commit the scoped implementation and tests together when Git is available and commits are authorized. Otherwise keep a file-level change summary.

Start with the first visible path through each release, connect it to real services, then cover failures. Add adjacent types, CSS, tests, module declarations and migration registration as needed. Each task lists primary files and a minimum regression test. Additional tests are required wherever the steps describe independent behaviors. Use the named tests as executable contracts, never as always-passing stubs.

## Architecture contract

```text
React views → typed IPC client → Rust commands (caller + DTO checks)
                                         ↓
                               domain services → repositories
                                  ↓       ↓          ↓
                            OS adapters  files     SQLite
                                  ↑       ↑          ↑
                            bounded jobs / single workspace writer
```

Use Tauri 2, Rust stable, React, strict TypeScript, Vite, pnpm, Tailwind, accessible shadcn/ui primitives and Lucide icons. Use Zustand for transient navigation and view state only. Rust owns durable writes, authorization, local paths, cryptography and job lifecycle. Use SQLx with SQLite, Serde, Tokio, thiserror and redacted tracing. Keep domain code usable from Rust integration tests without a webview. Select compatible maintained versions when scaffolding, test them together, pin toolchains and commit both lockfiles. Vendor runtime UI assets locally. Avoid remote fonts, analytics and plugins loading external code.

```text
src/
  app/             shell, routes, global providers, errors
  components/ui/   accessible primitives and token variants
  features/        workspace, projects, notes, tasks, search, vault, …
  windows/         MainWindow, QuickCaptureWindow, StickyWindow, VaultWindow
  services/        IPC client, DTO schemas and event subscriptions
  styles/          tokens, base, editor, high contrast
src-tauri/
  capabilities/    explicit window grants
  migrations/      ordered SQLx migrations, no edits after distribution
  src/
    app/           bootstrap, workspace registry, shutdown, background jobs
    commands/      validation and calls into services
    modules/       one owner per domain, including search and sync
    infrastructure/ database, filesystem, backup, logging
    security/      key protection, authenticated encryption, policy
    platform/windows/ window, session, shell and notification adapters
  tests/           contract, migrations, recovery, native integration
tests/             UI flows, fixtures and cross-process checks
docs/              decisions, progress, evidence, help, threat model
server/            introduced only for v1.1
```

### Data identity, files and authority

- Registry under Windows LocalAppData/Kivo stores display names, opaque workspace IDs, approved roots and last active ID. Use the OS directory API. Each workspace has a private `workspaces/<id>/` with `kivo.db`, `recovery/`, `cache/` and `staging/`. One active workspace per process. Vault ciphertext lives in this workspace DB, independent of project lifecycle. A separate OS-backed key provider owns local wrapping material.
- User selects a portable folder, default a new Kivo folder under Documents. Generate `Projects/<stable-safe-slug>-<short-id>/Notes/`, `Inbox/`, `General/`, `Attachments/<id>/` and `Templates/` as needed. Avoid placing internal state in this tree. Warn about redirection into third-party sync folders. An unavailable root enters recovery mode, never auto-create a replacement DB or infer bulk deletions.
- File bytes own note body, immutable note ID, title, tags and creation/edit frontmatter. SQLite mirrors these and owns assignments, ordering, favorites, pins, project records, managed tasks, snippet and command bodies, resources and sticky content. Folder location is a hint at import only. Changing assignment or deleting a project does not move its existing files. An explicit move is journaled. SQLite-only data requires a workspace backup. The full-text index can always be rebuilt.
- Use UUIDv7 strings for stable local entities, UTC RFC 3339 timestamps with milliseconds, local display, day-only dates as YYYY-MM-DD. Use `id TEXT PRIMARY KEY NOT NULL`, `revision INTEGER NOT NULL DEFAULT 1 CHECK(revision>0)`, `created_at`, `updated_at`, nullable `deleted_at` on every mutable domain record unless explicitly scoped differently. Constrain booleans to 0/1, enums via CHECK, FKs on every connection. Require unique IDs even in Trash. Use partial active indexes and Windows-aware path comparisons. Never use a mutable title as identity.
- Every successful mutation checks expected revision, increments it, records a minimal change row and commits together. A writer serializes writes per workspace. Keep file IO and interactive prompts outside long DB transactions. Use a durable operation journal for file + database changes. Recheck external changes before replacement and preserve both sides if unsure. Deliver targeted invalidations after commit. Clients reload canonical data on missed events.
- Soft delete is an update. Explicitly null project references for every owned feature in the same transaction, including vault rows while locked. Restore a project empty, preserve current assignments. No recursive folder deletion. Archive hides from default lists while preserving links. Trash retention default 30 days with clear explanation, **manual purge by default**. Retention marks eligibility for cleanup. Vault purges require separate authorization. From v1.1 keep sync tombstones independent of UI Trash.
- Treat note history, FTS, regular exports, logs of user-entered data and ordinary backups as potential disclosure paths. Ordinary files and SQLite data are readable locally. Never route vault content into these features. No passwords, token values, note bodies, query strings, paths or raw IPC payloads in diagnostics. Retain bounded error codes, durations and random correlation IDs.

### Cross-release schema rules

| Version | Database change | Immutable migration once distributed |
|---|---|---|
| 0.1 | Registry, projects, topics, core writer | `0001_foundation.sql` |
| 0.2 | Notes, history, assets, FTS and local conflicts | `0002_knowledge.sql` |
| 0.3 | Tasks, libraries and resource bindings | `0003_productivity.sql` |
| 0.4 | Sticky content and native window state | `0004_floating.sql` |
| 0.5 | Vault and wrapper metadata | `0005_vault.sql` |
| 0.6 and 1.0 | No planned schema change | Reserve new sequential IDs only for necessary fixes |
| 1.1 | Replication metadata | `0006_sync.sql` or the next available number |

Use SQLx migration tracking. Run fresh, sequential upgrade and already-current cases. Domain timestamps are non-null except deleted_at and explicitly optional events. Distinguish device preferences from portable user records. A change receipt must reference an existing committed revision or a tombstone. Do not prune change history required by any active consumer. Derive search state from committed owners.

### IPC conventions

```ts
type Id = string
type Context = { workspaceId: Id; generation: number }
type Write = Context & { requestId: Id; expectedRevision: number }
type Change = Context & { kind: string; id: Id; revision: number; seq: number }
type Problem = {
  code: "VALIDATION" | "DENIED" | "MISSING" | "CONFLICT" | "BUSY" |
        "IO" | "LOCKED" | "CORRUPT" | "CANCELLED" | "UNAVAILABLE"
  retryable: boolean
  correlationId: string
  field?: string
}
type Page<T> = { items: T[]; next: string | null }
```

Command names use snake_case, DTO fields camelCase. Names in release plans omit the common context. Use Write for changes, expectedRevision 0 for creates. Bootstrap and unlock have dedicated inputs. Return typed success or sanitized Problem. Validate request size, enums, IDs, ownership, current generation and actual calling webview in Rust. Bind auxiliary windows to IDs in a Rust registry. Never trust caller-supplied window labels. Restrict registered application commands explicitly through Tauri's app manifest and capabilities. Disable remote IPC, arbitrary filesystem, arbitrary process launch and broad event broadcasts. Use Rust-mediated folder pickers returning scoped opaque grants. Revalidate final handles against approved roots including reparse points.

Keep per-workspace deduplication receipts for retried mutations, scoped to operation and caller, with a request fingerprint and resulting entity ID/revision. Omit sensitive inputs and never cache reveal or unlock results. Refuse reused IDs with different requests. Cap list pages at 100 with stable ordering and tie-breaking by ID. Invalidate stale in-flight UI results after route or workspace changes.

## Interaction and visual system

Design for a developer working for hours with a keyboard. Use the supplied folded silver K on black for the app icon and About view. Preserve its aspect ratio and source. Inspect a derived icon at 16, 24, 32, 48 and 256 px. Allow an optically cropped derivative with safe margins. When the asset is absent, use the text Kivo until supplied. Use restrained flat surfaces, thin separators, selected rows and one primary action per pane. Avoid decorative gradients, oversized hero cards and dense grids of dashboard tiles.

| Token | Dark default | Light |
|---|---|---|
| Canvas | #111214 | #FFFFFF |
| Sidebar | #16171A | #F5F6F8 |
| Raised surface | #202226 | #FFFFFF |
| Selected row | #26334A | #E4EDFF |
| Separator | #34363C | #D8DCE3 |
| Main text | #F2F3F5 | #191B20 |
| Secondary text | #AFB4BF | #505967 |
| Link / focus | #96BCFF | #1D4ED8 |
| Primary button / white text | #2456C5 | #2456C5 |
| Danger text | #FF9999 | #B42318 |
| Success text | #82D8AE | #176A42 |

- Define CSS variables with system, dark and light settings, initially dark. Offer tested blue, teal and violet accents. Semantics need icons and text. Use Windows forced colors and visible 2px focus with 2px offset. Check every combination against [WCAG 2.2 AA](https://www.w3.org/TR/WCAG22/) including 4.5 to 1 normal text and 3 to 1 meaningful control boundaries. Make controls distinguishable beyond decorative separators.
- Segoe UI Variable, Segoe UI, system sans. Cascadia Mono, Consolas, monospace for code. Base 14/21px, secondary 13/18, headings 20/28 semibold, editor 16/26, code 14/22. Spacing 4, 8, 12, 16, 24, 32. Radius 6px controls, 10px dialogs. Icons 16px. Rows 34px, compact minimum hit area 28px, primary buttons 34px. Motion 120ms hover, 160ms pane, reduce to instant when requested.
- Native title controls. Main starts 1280×820 logical px clamped to work area. Target 900×600 minimum where available. Top toolbar 44, left navigation 220 (180–320), contextual list 280 (220–420), flexible editor, bottom status 24. At <1100 collapse navigation into a drawer, at <850 show list or content with Back. At <700 editor width use one editor mode at a time. Splitters keyboard adjustable in 8px steps, double-click resets. Persist per device. At high scaling allow smaller windows and scrolling without inaccessible actions.
- Shell order is workspace switcher, Home, Inbox, Favorites, expandable Projects with topic grouping, All Notes, Tasks, Snippets, Commands, Sticky Notes, Vault, then Trash and Settings in footer. Add entries only as implemented. Show project-specific tabs on selection. Home uses recent items, pins and a short task list, never decrypted values. Status bar shows local save and workspace status. Sync appears only after opt-in.
- Keyboard defaults are Ctrl+K search/actions, Ctrl+N new note, Ctrl+S save, Ctrl+P open file by title, Ctrl+W close tab, Ctrl+Shift+T reopen, Ctrl+, Settings, F6 cycle panes, F2 rename current item outside editors, Esc dismiss topmost layer. Preserve platform text editing and IME composition. Keep global shortcuts separate. Include shortcut hints and menu equivalents.
- Use semantic landmarks, named controls and logical tab order. Dialogs focus a meaningful field, contain focus, return it to invoker and prefer Cancel on destructive prompts. Never steal focus for background updates. Use polite live regions for saves and assertive alerts for failures. Inline validation preserves input. Confirm permanent actions with target name and consequences. Offer Undo for reversible moves. No transient-only errors. Empty lists show an action, searches show a clear-filters option, stale data stays visible while refreshing.

## Shared exclusions and decisions

No running saved commands, embedded terminal, database client, AI, public sharing, plugin marketplace, team editing or mobile client in these releases. No login for local features. Environment names and secret keys can be sensitive. Keep the entire vault excluded from universal search. All network features require visible consent. Product name is Kivo throughout. Internal identifier default `app.kivo.desktop` is a development choice, verify publisher control and freeze before distributing any build. Preserve the original logo and proposal. Local defaults and budgets are design choices to validate with users and real hardware.
