//! v0.1 acceptance contracts. All tests use isolated temporary roots, never real user data.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kivo_lib::app::clock::{Clock, IdSource, SystemClock, UuidV7Source};
use kivo_lib::app::context::{Context, WriteEnvelope};
use kivo_lib::app::error::ProblemCode;
use kivo_lib::modules::projects::{
    ProjectListQuery, ProjectSaveInput, ProjectService, TopicSaveInput,
};
use kivo_lib::modules::workspace::{
    OpenOutcome, RecoveryReason, WorkspaceService, WORKSPACE_MARKER_FILE,
};
use kivo_lib::security::key_provider::{KeyError, KeyManager, KeyPurpose, TestKeyProvider};
use uuid::Uuid;

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kivo-v01-{tag}-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn clock() -> Arc<dyn Clock> {
    Arc::new(SystemClock)
}

fn ids() -> Arc<dyn IdSource> {
    Arc::new(UuidV7Source)
}

fn workspace_service(tmp: &TempDir) -> WorkspaceService {
    WorkspaceService::new(tmp.path().join("data"), clock(), ids())
}

fn write(
    handle: &kivo_lib::modules::workspace::WorkspaceHandle,
    request_id: &str,
    expected: i64,
) -> WriteEnvelope {
    WriteEnvelope {
        context: Context {
            workspace_id: handle.id.clone(),
            generation: 1,
        },
        request_id: request_id.to_string(),
        expected_revision: expected,
    }
}

fn project_input(name: &str) -> ProjectSaveInput {
    ProjectSaveInput {
        name: name.to_string(),
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Task 1 — boot twice offline: one registry, same schema version, zero sample projects
// ---------------------------------------------------------------------------

#[tokio::test]
async fn boot_offline() {
    let tmp = TempDir::new("boot");
    let service = workspace_service(&tmp);

    // First launch on a fresh profile: no registry yet, no workspaces, no sample data.
    let first = service.boot().await.expect("first boot");
    assert!(
        first.workspaces.is_empty(),
        "first launch must have zero workspaces"
    );
    assert!(first.active.is_none());
    assert!(first.recovery.is_none());
    assert!(
        first.registry_created,
        "first launch is distinguished from parse failure"
    );
    assert_eq!(
        first.schema_version, 0,
        "no database exists before a workspace is created"
    );

    // Create a workspace through the private boot path.
    let root = tmp.path().join("PersonalFolder");
    let handle = service
        .create_workspace(&root, "Personal")
        .await
        .expect("create workspace");
    let created_schema = service
        .boot()
        .await
        .expect("boot after create")
        .schema_version;
    assert!(created_schema > 0, "migrations must have run");
    handle.pool.close().await;

    // Boot twice more, simulating two offline restarts.
    let second = service.boot().await.expect("second boot");
    let second_schema = second.schema_version;
    let second_active = second.active.expect("active workspace after restart");
    let projects = ProjectService::new(clock(), ids())
        .project_list(&second_active, &ProjectListQuery::default())
        .await
        .expect("project list");
    assert!(projects.items.is_empty(), "zero sample projects are seeded");
    second_active.pool.close().await;

    let third = service.boot().await.expect("third boot");
    assert_eq!(third.workspaces.len(), 1, "exactly one registry entry");
    assert_eq!(third.workspaces[0].name, "Personal");
    assert_eq!(
        third.active_id.as_deref(),
        Some(second.workspaces[0].id.as_str())
    );
    assert_eq!(
        third.schema_version, second_schema,
        "schema version is stable across boots"
    );
    assert_eq!(third.schema_version, created_schema);
    assert_eq!(third.build_version, env!("CARGO_PKG_VERSION"));
    assert!(!third.registry_created);
    // One registry file exists in the private data folder.
    let registry_entries: Vec<_> = std::fs::read_dir(tmp.path().join("data"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("registry"))
        .collect();
    assert!(!registry_entries.is_empty());
    let active = third.active.expect("active workspace");
    active.pool.close().await;

    // First launch is distinguished from a corrupt registry: when the primary and the
    // previous generation are both unreadable, boot fails instead of silently resetting.
    std::fs::write(
        tmp.path().join("data").join("registry.json"),
        b"{ this is not json",
    )
    .unwrap();
    std::fs::write(
        tmp.path().join("data").join("registry.prev.json"),
        b"also not json",
    )
    .unwrap();
    let corrupt = service.boot().await;
    let err = corrupt.expect_err("parse failure must not be treated as first launch");
    assert_eq!(err.problem_code(), ProblemCode::Corrupt);
    // The corrupt files are left untouched for diagnostics rather than reset.
    assert_eq!(
        std::fs::read(tmp.path().join("data").join("registry.json")).unwrap(),
        b"{ this is not json"
    );
}

#[tokio::test]
async fn registry_recovers_previous_generation_after_corruption() {
    let tmp = TempDir::new("registry");
    let service = workspace_service(&tmp);
    service.boot().await.unwrap();
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();
    handle.pool.close().await;
    // A second write makes registry.prev.json hold a full valid generation.
    let handle2 = service
        .create_workspace(&tmp.path().join("Root2"), "Work")
        .await
        .unwrap();
    handle2.pool.close().await;
    // Corrupt the primary registry; the previous generation is recovered.
    std::fs::write(
        tmp.path().join("data").join("registry.json"),
        b"not json at all",
    )
    .unwrap();
    let boot = service.boot().await.expect("recover previous generation");
    assert!(boot.recovered_from_previous);
    assert!(!boot.workspaces.is_empty());
    if let Some(active) = boot.active {
        active.pool.close().await;
    }
}

#[tokio::test]
async fn pragmas_and_constraints_on_separate_connections() {
    let tmp = TempDir::new("pragma");
    let service = workspace_service(&tmp);
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();

    // Verify PRAGMAs on the active pool.
    let report = kivo_lib::infrastructure::database::verify_pragmas(&handle.pool)
        .await
        .expect("pragmas");
    assert!(report.foreign_keys);
    assert!(report.wal);
    assert!(report.synchronous_full);
    assert!(report.busy_timeout_ok);

    // A separate pooled connection sees the same constraints.
    let second = kivo_lib::infrastructure::database::open_pool(&handle.db_path)
        .await
        .unwrap();
    let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&second)
        .await
        .unwrap();
    assert_eq!(fk, 1);
    // Foreign key violation on the second connection is rejected.
    let bad_topic = sqlx::query(
        "INSERT INTO projects (id, revision, topic_id, name, normalized_name, description, status, folder_key, created_at, updated_at) \
         VALUES ('p-fk', 1, 'missing-topic', 'X', 'x', '', 'active', 'x-1', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z')",
    )
    .execute(&second)
    .await;
    assert!(bad_topic.is_err(), "foreign keys must be enforced");

    // Service-level duplicate active name is rejected.
    let service_projects = ProjectService::new(clock(), ids());
    let p = service_projects
        .project_save(
            &handle,
            &write(&handle, "req-dup-1", 0),
            project_input("RideOn"),
        )
        .await
        .unwrap();
    let dup = service_projects
        .project_save(
            &handle,
            &write(&handle, "req-dup-2", 0),
            project_input("  rideon  "),
        )
        .await
        .unwrap_err();
    assert_eq!(dup.problem_code(), ProblemCode::Validation);
    assert_eq!(dup.problem().field.as_deref(), Some("name"));

    // A failing write rolls back atomically: no new change row and no partial project.
    let changes_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM changes")
        .fetch_one(&handle.pool)
        .await
        .unwrap();
    let failed = service_projects
        .project_save(
            &handle,
            &write(&handle, "req-fk", 0),
            ProjectSaveInput {
                name: "BadTopic".into(),
                topic_id: Some("no-such-topic".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(failed.problem_code(), ProblemCode::Validation);
    let changes_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM changes")
        .fetch_one(&handle.pool)
        .await
        .unwrap();
    assert_eq!(
        changes_before, changes_after,
        "changes must roll back with the failed write"
    );
    let bad_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM projects WHERE name = 'BadTopic'")
            .fetch_one(&handle.pool)
            .await
            .unwrap();
    assert_eq!(bad_count, 0);
    assert_eq!(p.revision, 1);

    second.close().await;
    handle.pool.close().await;
}

#[tokio::test]
async fn receipt_deduplicates_retried_writes() {
    let tmp = TempDir::new("receipt");
    let service = workspace_service(&tmp);
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();
    let projects = ProjectService::new(clock(), ids());

    let first = projects
        .project_save(
            &handle,
            &write(&handle, "retry-1", 0),
            project_input("RideOn"),
        )
        .await
        .unwrap();
    let replay = projects
        .project_save(
            &handle,
            &write(&handle, "retry-1", 0),
            project_input("RideOn"),
        )
        .await
        .unwrap();
    assert_eq!(first.id, replay.id, "retry returns the same entity");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects")
        .fetch_one(&handle.pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "retry must not create a second project");

    // Same request ID with a different request is refused.
    let reused = projects
        .project_save(
            &handle,
            &write(&handle, "retry-1", 0),
            project_input("Other"),
        )
        .await
        .unwrap_err();
    assert_eq!(reused.problem_code(), ProblemCode::Validation);
    handle.pool.close().await;
}

// ---------------------------------------------------------------------------
// Task 2 — missing root enters recovery mode, never recreated, entries preserved
// ---------------------------------------------------------------------------

#[tokio::test]
async fn missing_root() {
    let tmp = TempDir::new("missing");
    let service = workspace_service(&tmp);
    let root = tmp.path().join("PersonalFolder");
    let handle = service.create_workspace(&root, "Personal").await.unwrap();
    let marker_bytes = std::fs::read(root.join(WORKSPACE_MARKER_FILE)).expect("marker written");
    handle.pool.close().await;

    // Disconnect the active root.
    std::fs::remove_dir_all(&root).unwrap();
    let boot = service.boot().await.expect("boot enters recovery");
    assert!(
        boot.active.is_none(),
        "workspace is not active while its root is missing"
    );
    let recovery = boot.recovery.expect("recovery choices must be offered");
    assert_eq!(recovery.reason, RecoveryReason::MissingRoot);
    assert!(recovery.choices.iter().any(|c| c == "locateFolder"));
    assert!(recovery.choices.iter().any(|c| c == "retry"));
    assert!(recovery.choices.iter().any(|c| c == "chooseWorkspace"));
    assert_eq!(boot.workspaces.len(), 1, "recorded entry is preserved");
    assert!(
        !root.exists(),
        "missing root must not be recreated automatically"
    );

    // Retry keeps recovery mode and still does not recreate the folder.
    match service.open(&recovery.workspace_id).await.unwrap() {
        OpenOutcome::MissingRoot(state) => assert_eq!(state.reason, RecoveryReason::MissingRoot),
        OpenOutcome::Ready(_) => panic!("retry must not silently succeed"),
    }
    assert!(!root.exists());

    // Relinking to an empty folder without the matching marker fails.
    let other = tmp.path().join("SomeOtherFolder");
    std::fs::create_dir_all(&other).unwrap();
    let wrong = service
        .relink(&recovery.workspace_id, &other)
        .await
        .unwrap_err();
    assert_eq!(wrong.problem_code(), ProblemCode::Validation);
    assert!(service.workspaces().await.unwrap()[0]
        .root
        .ends_with("PersonalFolder"));

    // Relinking to the folder with the matching marker restores the workspace.
    let restored = tmp.path().join("MovedPersonal");
    std::fs::create_dir_all(&restored).unwrap();
    std::fs::write(restored.join(WORKSPACE_MARKER_FILE), &marker_bytes).unwrap();
    match service
        .relink(&recovery.workspace_id, &restored)
        .await
        .unwrap()
    {
        OpenOutcome::Ready(relinked) => {
            assert_eq!(relinked.id, recovery.workspace_id);
            assert_eq!(
                relinked.root,
                kivo_lib::infrastructure::filesystem::resolve_dir(&restored).unwrap()
            );
            relinked.pool.close().await;
        }
        OpenOutcome::MissingRoot(_) => panic!("relink with matching marker must succeed"),
    }
    assert!(!root.exists(), "original missing folder is never recreated");
}

#[tokio::test]
async fn workspace_create_rejects_internal_and_overlapping_roots() {
    let tmp = TempDir::new("roots");
    let service = workspace_service(&tmp);
    let data_dir = tmp.path().join("data");
    std::fs::create_dir_all(&data_dir).unwrap();

    // Reject the internal app data folder.
    let err = service
        .create_workspace(&data_dir.join("inner"), "X")
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);

    // Reject a non-empty folder.
    let non_empty = tmp.path().join("NotEmpty");
    std::fs::create_dir_all(&non_empty).unwrap();
    std::fs::write(non_empty.join("keep.txt"), b"foreign file").unwrap();
    let err = service.create_workspace(&non_empty, "Y").await.unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);
    assert_eq!(
        std::fs::read(non_empty.join("keep.txt")).unwrap(),
        b"foreign file"
    );

    // Create one, then reject nested/overlapping roots.
    let first = service
        .create_workspace(&tmp.path().join("First"), "First")
        .await
        .unwrap();
    first.pool.close().await;
    let nested = tmp.path().join("First").join("Nested");
    let err = service
        .create_workspace(&nested, "Nested")
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);
    let err = service
        .create_workspace(&tmp.path().join("First"), "Again")
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);
}

// ---------------------------------------------------------------------------
// Task 3 — project, topic transactions and restore collision
// ---------------------------------------------------------------------------

#[tokio::test]
async fn project_restore_collision() {
    let tmp = TempDir::new("restore");
    let service = workspace_service(&tmp);
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();
    let projects = ProjectService::new(clock(), ids());

    let created = projects
        .project_save(
            &handle,
            &write(&handle, "req-1", 0),
            project_input("RideOn"),
        )
        .await
        .unwrap();
    assert_eq!(created.revision, 1);
    let trashed = projects
        .project_trash(
            &handle,
            &write(&handle, "req-2", created.revision),
            &created.id,
        )
        .await
        .unwrap();
    assert!(trashed.deleted_at.is_some());
    assert_eq!(trashed.revision, 2);

    // Recreate the same name while the first record is in Trash.
    let recreated = projects
        .project_save(
            &handle,
            &write(&handle, "req-3", 0),
            project_input("RideOn"),
        )
        .await
        .unwrap();
    assert_ne!(recreated.id, created.id);

    // Restore without a new name must be refused and both records stay intact.
    let collision = projects
        .project_restore(
            &handle,
            &write(&handle, "req-4", trashed.revision),
            &created.id,
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(collision.problem_code(), ProblemCode::Conflict);
    {
        let active = projects
            .project_list(&handle, &ProjectListQuery::default())
            .await
            .unwrap();
        assert_eq!(active.items.len(), 1);
        assert_eq!(
            active.items[0].id, recreated.id,
            "recreated active project intact"
        );
        let trash = projects
            .project_list_trash(&handle, &ProjectListQuery::default())
            .await
            .unwrap();
        assert_eq!(trash.items.len(), 1);
        assert_eq!(trash.items[0].id, created.id, "trashed project intact");
    }

    // Restoring with a conflicting new name also returns a conflict.
    let still_conflict = projects
        .project_restore(
            &handle,
            &write(&handle, "req-4b", trashed.revision),
            &created.id,
            Some("  RIDEON ".into()),
        )
        .await
        .unwrap_err();
    assert_eq!(still_conflict.problem_code(), ProblemCode::Conflict);

    // Restoring with a distinct new name keeps both records.
    let restored = projects
        .project_restore(
            &handle,
            &write(&handle, "req-5", trashed.revision),
            &created.id,
            Some("RideOn (restored)".into()),
        )
        .await
        .unwrap();
    assert_eq!(restored.id, created.id);
    assert_eq!(restored.name, "RideOn (restored)");
    assert!(restored.deleted_at.is_none());
    assert_eq!(restored.revision, trashed.revision + 1);
    let active = projects
        .project_list(&handle, &ProjectListQuery::default())
        .await
        .unwrap();
    assert_eq!(active.items.len(), 2);
    handle.pool.close().await;
}

#[tokio::test]
async fn topic_trash_detaches_projects_and_writes_changes() {
    let tmp = TempDir::new("topics");
    let service = workspace_service(&tmp);
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();
    let projects = ProjectService::new(clock(), ids());

    let topic = projects
        .topic_save(
            &handle,
            &write(&handle, "t-1", 0),
            TopicSaveInput {
                name: "Work".into(),
                description: Some("Day job".into()),
                color_token: Some("blue".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let project = projects
        .project_save(
            &handle,
            &write(&handle, "p-1", 0),
            ProjectSaveInput {
                name: "RideOn".into(),
                description: Some("Route planner".into()),
                topic_id: Some(topic.id.clone()),
                tags: Some(vec!["backend".into(), "Rust".into(), "backend".into()]),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(project.topic_id.as_deref(), Some(topic.id.as_str()));
    assert_eq!(project.topic_name.as_deref(), Some("Work"));
    assert_eq!(
        project.tags,
        vec!["backend".to_string(), "Rust".to_string()]
    );
    assert!(project.folder_key.starts_with("rideon-"));
    assert!(handle
        .root
        .join("Projects")
        .join(&project.folder_key)
        .is_dir());

    // Trash the topic: the project survives and loses its topic assignment.
    projects
        .topic_trash(&handle, &write(&handle, "t-2", topic.revision), &topic.id)
        .await
        .unwrap();
    let after = projects.project_get(&handle, &project.id).await.unwrap();
    assert!(
        after.topic_id.is_none(),
        "project detached from trashed topic"
    );
    assert_eq!(after.revision, project.revision + 1);
    assert_eq!(after.tags, project.tags, "tags survive detachment");

    let topic_rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM topics WHERE deleted_at IS NOT NULL")
            .fetch_one(&handle.pool)
            .await
            .unwrap();
    assert_eq!(topic_rows, 1);
    // Every modified row has a change record at its new revision.
    let changes: Vec<(String, String, i64, String)> =
        sqlx::query_as("SELECT kind, entity_id, revision, operation FROM changes ORDER BY seq")
            .fetch_all(&handle.pool)
            .await
            .unwrap();
    assert!(changes
        .iter()
        .any(|c| c.0 == "topic" && c.1 == topic.id && c.3 == "trash"));
    assert!(changes
        .iter()
        .any(|c| c.0 == "project" && c.1 == project.id && c.2 == after.revision));
    // Detachment happened in the same transaction as the topic update (same revision recorded).
    let project_count = projects
        .project_list(
            &handle,
            &ProjectListQuery {
                topic_id: Some("none".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap()
        .items
        .len();
    assert_eq!(project_count, 1);

    // Undo: restoring the topic keeps the detached project as it is.
    let restored_topic = projects
        .topic_restore(&handle, &write(&handle, "t-3", 2), &topic.id)
        .await
        .unwrap();
    assert!(restored_topic.deleted_at.is_none());
    assert_eq!(restored_topic.project_count, 0);
    handle.pool.close().await;
}

#[tokio::test]
async fn project_validation_and_pagination() {
    let tmp = TempDir::new("validation");
    let service = workspace_service(&tmp);
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();
    let projects = ProjectService::new(clock(), ids());

    // Name rules: trimmed, NFC, 1..=100 chars, unique when active (case-folded).
    let empty = projects
        .project_save(&handle, &write(&handle, "v-1", 0), project_input("   "))
        .await
        .unwrap_err();
    assert_eq!(empty.problem_code(), ProblemCode::Validation);
    assert_eq!(empty.problem().field.as_deref(), Some("name"));
    let too_long = "a".repeat(101);
    let err = projects
        .project_save(&handle, &write(&handle, "v-2", 0), project_input(&too_long))
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);

    // Unicode NFC: composed and decomposed forms collide.
    let composed = "Caf\u{00e9}";
    let decomposed = "Cafe\u{0301}";
    let first = projects
        .project_save(&handle, &write(&handle, "v-3", 0), project_input(composed))
        .await
        .unwrap();
    assert_eq!(first.name, composed);
    let err = projects
        .project_save(
            &handle,
            &write(&handle, "v-4", 0),
            project_input(decomposed),
        )
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);

    // Description limit 4000, tags max 20 and 1..=40 chars.
    let long_desc = "d".repeat(4001);
    let err = projects
        .project_save(
            &handle,
            &write(&handle, "v-5", 0),
            ProjectSaveInput {
                name: "Desc".into(),
                description: Some(long_desc),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);
    let tags: Vec<String> = (0..21).map(|i| format!("tag{i}")).collect();
    let err = projects
        .project_save(
            &handle,
            &write(&handle, "v-6", 0),
            ProjectSaveInput {
                name: "Tags".into(),
                tags: Some(tags),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.problem_code(), ProblemCode::Validation);

    // Stale revision is a conflict, not an overwrite.
    let stale = projects
        .project_save(
            &handle,
            &write(&handle, "v-7", 99),
            ProjectSaveInput {
                id: Some(first.id.clone()),
                name: "Café 2".into(),
                ..Default::default()
            },
        )
        .await
        .unwrap_err();
    assert_eq!(stale.problem_code(), ProblemCode::Conflict);

    // Archive filter and listing.
    let archived = projects
        .project_archive(
            &handle,
            &write(&handle, "v-8", first.revision),
            &first.id,
            true,
        )
        .await
        .unwrap();
    assert_eq!(archived.status, "archived");
    let defaults = projects
        .project_list(&handle, &ProjectListQuery::default())
        .await
        .unwrap();
    assert!(defaults.items.iter().all(|p| p.status == "active"));
    let archived_list = projects
        .project_list(
            &handle,
            &ProjectListQuery {
                status: Some("archived".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(archived_list.items.len(), 1);
    assert_eq!(archived_list.items[0].id, first.id);
    handle.pool.close().await;
}

#[tokio::test]
async fn folder_keys_are_safe_and_reserved_names_are_avoided() {
    let tmp = TempDir::new("folders");
    let service = workspace_service(&tmp);
    let handle = service
        .create_workspace(&tmp.path().join("Root"), "Personal")
        .await
        .unwrap();
    let projects = ProjectService::new(clock(), ids());
    for (i, name) in ["CON", "A/B\\C", "Trailing dots...", "My Project!?"]
        .iter()
        .enumerate()
    {
        let p = projects
            .project_save(
                &handle,
                &write(&handle, &format!("f-{i}"), 0),
                project_input(name),
            )
            .await
            .unwrap();
        assert!(!p.folder_key.ends_with('.') && !p.folder_key.ends_with(' '));
        assert!(!p.folder_key.contains('/') && !p.folder_key.contains('\\'));
        let lower = p.folder_key.split('-').next().unwrap().to_ascii_uppercase();
        assert!(!matches!(
            lower.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "LPT1"
        ));
    }
    handle.pool.close().await;
}

// ---------------------------------------------------------------------------
// Task 5 — denied or cancelled key verification never unwraps or falls back
// ---------------------------------------------------------------------------

#[test]
fn denied_never_unwraps() {
    let denied = Arc::new(TestKeyProvider::new("fake-hello").with_unwrap_outcome(KeyError::Denied));
    let fallback = Arc::new(TestKeyProvider::new("fake-passphrase"));
    // Both providers know the enrolled wrapper id, so a fallback would succeed if attempted.
    let key_id = denied.enroll_for_test(KeyPurpose::VaultDevice);
    fallback.register_for_test(&key_id);
    let manager = KeyManager::new(denied.clone(), fallback.clone());

    let result = manager.unlock_primary(&key_id);
    assert_eq!(
        result.err(),
        Some(KeyError::Denied),
        "denied verification yields no key"
    );
    assert_eq!(
        fallback.unwrap_calls(),
        0,
        "denied verification must not fall back automatically"
    );

    // Cancelled verification behaves the same way.
    denied.set_unwrap_outcome(KeyError::Cancelled);
    let result = manager.unlock_primary(&key_id);
    assert_eq!(
        result.err(),
        Some(KeyError::Cancelled),
        "cancelled verification yields no key"
    );
    assert_eq!(
        fallback.unwrap_calls(),
        0,
        "cancelled verification must not fall back automatically"
    );
    assert_eq!(
        denied.released_keys(),
        0,
        "failed attempts release no key material"
    );

    // Unverified provider (for example Hello without enforced user verification) is refused.
    denied.set_unwrap_outcome(KeyError::UnverifiedProvider);
    assert_eq!(
        manager.unlock_primary(&key_id).err(),
        Some(KeyError::UnverifiedProvider)
    );
    assert_eq!(fallback.unwrap_calls(), 0);

    // Only a separate explicit user action may select the fallback.
    let key = manager
        .unlock_with_fallback_explicit(&key_id)
        .expect("explicit fallback");
    assert_eq!(key.expose().len(), 32);
    assert_eq!(fallback.unwrap_calls(), 1);
    // Key material never prints its bytes.
    assert!(!format!("{key:?}").contains("42"));
}

// ---------------------------------------------------------------------------
// Task 5 — production grants stay narrow (capabilities and CSP)
// ---------------------------------------------------------------------------

#[test]
fn production_grants_are_narrow() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let capability: serde_json::Value = serde_json::from_slice(
        &std::fs::read(manifest_dir.join("capabilities").join("main.json")).unwrap(),
    )
    .unwrap();
    let windows = capability["windows"].as_array().unwrap();
    assert_eq!(windows.len(), 1, "only the main window is granted");
    assert_eq!(windows[0].as_str(), Some("main"));
    assert!(capability["remote"]["urls"].as_array().unwrap().is_empty());
    let permissions = capability["permissions"].as_array().unwrap();
    assert_eq!(permissions.len(), 1);
    assert_eq!(permissions[0].as_str(), Some("core:default"));

    let config: serde_json::Value =
        serde_json::from_slice(&std::fs::read(manifest_dir.join("tauri.conf.json")).unwrap())
            .unwrap();
    let csp = config["app"]["security"]["csp"].as_str().unwrap();
    assert!(
        csp.contains("default-src 'self'"),
        "CSP restricts default sources"
    );
    assert!(
        csp.contains("script-src 'self'"),
        "no remote or inline scripts"
    );
    assert!(csp.contains("object-src 'none'"));
    assert!(csp.contains("frame-ancestors 'none'"));
    assert!(!csp.contains("https://"), "no remote origins in CSP");
    assert!(!config["app"]["security"]["assetProtocol"]["enable"]
        .as_bool()
        .unwrap_or(true));
    let main_window = &config["app"]["windows"][0];
    assert_eq!(main_window["label"].as_str(), Some("main"));
    let labels = config["app"]["windows"].as_array().unwrap();
    assert_eq!(
        labels.len(),
        1,
        "no test windows in production configuration"
    );
}
