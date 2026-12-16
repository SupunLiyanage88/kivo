use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::sync::Mutex as AsyncMutex;

use crate::app::clock::{format_timestamp, random_id, Clock, IdSource};
use crate::app::error::{KivoError, KivoResult};
use crate::infrastructure::database;
use crate::infrastructure::filesystem as fs;
use crate::infrastructure::registry::{self, PendingCreation, Registry};

pub use crate::infrastructure::filesystem::WORKSPACE_MARKER_FILE;
pub use crate::infrastructure::registry::WorkspaceRecord;

pub const RECOVERY_CHOICES_RELOCATE: [&str; 3] = ["locateFolder", "retry", "chooseWorkspace"];
pub const RECOVERY_CHOICES_CORRUPT: [&str; 2] = ["retry", "chooseWorkspace"];
const WORKSPACE_TOP_FOLDERS: [&str; 5] =
    ["Projects", "Inbox", "General", "Attachments", "Templates"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RecoveryReason {
    MissingRoot,
    MarkerMismatch,
    Corrupt,
}

/// Tells the UI that the recorded workspace needs an explicit recovery action.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryState {
    pub workspace_id: String,
    pub workspace_name: String,
    pub reason: RecoveryReason,
    pub choices: Vec<String>,
}

/// An open workspace. The pool and writer are owned by this handle only.
#[derive(Clone, Debug)]
pub struct WorkspaceHandle {
    pub id: String,
    pub name: String,
    pub root: PathBuf,
    pub marker_id: String,
    pub pool: SqlitePool,
    pub writer: Arc<AsyncMutex<()>>,
    pub db_path: PathBuf,
}

#[derive(Debug)]
pub enum OpenOutcome {
    Ready(WorkspaceHandle),
    MissingRoot(RecoveryState),
}

#[derive(Debug)]
pub struct BootOutcome {
    pub workspaces: Vec<WorkspaceRecord>,
    pub active_id: Option<String>,
    pub schema_version: i64,
    pub active: Option<WorkspaceHandle>,
    pub recovery: Option<RecoveryState>,
    pub build_version: String,
    pub registry_created: bool,
    pub recovered_from_previous: bool,
}

#[derive(Clone)]
pub struct WorkspaceService {
    data_dir: PathBuf,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
}

impl WorkspaceService {
    pub fn new(data_dir: PathBuf, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Self {
        Self {
            data_dir,
            clock,
            ids,
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn workspace_dir(&self, id: &str) -> PathBuf {
        self.data_dir.join("workspaces").join(id)
    }

    pub fn db_path(&self, id: &str) -> PathBuf {
        self.workspace_dir(id).join("kivo.db")
    }

    fn recovery_choices(reason: &RecoveryReason) -> Vec<String> {
        let list = match reason {
            RecoveryReason::Corrupt => &RECOVERY_CHOICES_CORRUPT[..],
            _ => &RECOVERY_CHOICES_RELOCATE[..],
        };
        list.iter().map(|s| s.to_string()).collect()
    }

    fn recovery_state(record: &WorkspaceRecord, reason: RecoveryReason) -> RecoveryState {
        let choices = Self::recovery_choices(&reason);
        RecoveryState {
            workspace_id: record.id.clone(),
            workspace_name: record.name.clone(),
            reason,
            choices,
        }
    }

    /// Boots the private data folder. A missing or unavailable root enters recovery mode and is
    /// never recreated. The registry entry is always preserved.
    pub async fn boot(&self) -> KivoResult<BootOutcome> {
        let loaded = registry::load_registry(&self.data_dir)?;
        let mut registry = loaded.registry;
        self.resume_pending(&mut registry).await?;
        let workspaces = registry.workspaces.clone();
        let active_id = registry.active_id.clone();
        let mut active = None;
        let mut recovery = None;
        let mut schema_version = 0;

        if let Some(id) = active_id.as_deref() {
            match self.open_record(&workspaces, id).await {
                Ok(OpenOutcome::Ready(handle)) => {
                    schema_version = database::schema_version(&handle.pool).await?;
                    active = Some(handle);
                }
                Ok(OpenOutcome::MissingRoot(state)) => recovery = Some(state),
                Err(_) => {
                    let record = workspaces.iter().find(|w| w.id == id).cloned();
                    match record {
                        Some(record) => {
                            recovery = Some(Self::recovery_state(&record, RecoveryReason::Corrupt))
                        }
                        None => {
                            return Err(KivoError::Corrupt(
                                "The active workspace could not be opened.".into(),
                            ))
                        }
                    }
                }
            }
        }

        Ok(BootOutcome {
            workspaces,
            active_id,
            schema_version,
            active,
            recovery,
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            registry_created: loaded.created,
            recovered_from_previous: loaded.recovered_from_previous,
        })
    }

    /// Resumes an interrupted creation only when the marker identity matches our pending intent.
    async fn resume_pending(&self, registry: &mut Registry) -> KivoResult<bool> {
        let Some(pending) = registry.pending_creation.clone() else {
            return Ok(false);
        };
        let root = PathBuf::from(&pending.root);
        let marker = fs::read_marker(&root).unwrap_or_default();
        let owned = marker
            .as_ref()
            .map(|m| m.marker_id == pending.marker_id)
            .unwrap_or(false);
        if !owned {
            // Never erase foreign files. Drop only our pending intent.
            registry.pending_creation = None;
            registry::save_registry(&self.data_dir, registry)?;
            return Ok(false);
        }

        let ws_dir = self.workspace_dir(&pending.workspace_id);
        std::fs::create_dir_all(ws_dir.join("recovery"))?;
        std::fs::create_dir_all(ws_dir.join("cache"))?;
        std::fs::create_dir_all(ws_dir.join("staging"))?;
        let db_path = self.db_path(&pending.workspace_id);
        let pool = database::open_pool(&db_path).await?;
        let result: KivoResult<()> = async {
            database::migrate_guarded(&pool, &ws_dir.join("recovery"), self.clock.clone()).await?;
            let existing: Option<String> =
                sqlx::query_scalar("SELECT workspace_uuid FROM workspace_info WHERE id = 1")
                    .fetch_optional(&pool)
                    .await?;
            match existing.as_deref() {
                Some(uuid) if uuid == pending.workspace_id => {}
                Some(_) => {
                    return Err(KivoError::Corrupt(
                        "The pending workspace database belongs to another workspace.".into(),
                    ))
                }
                None => {
                    sqlx::query(
                        "INSERT INTO workspace_info (id, workspace_uuid, format_version, display_name, created_at) VALUES (1, ?, ?, ?, ?)",
                    )
                    .bind(&pending.workspace_id)
                    .bind(fs::WORKSPACE_FORMAT_VERSION as i64)
                    .bind(&pending.name)
                    .bind(&pending.created_at)
                    .execute(&pool)
                    .await?;
                }
            }
            Ok(())
        }
        .await;
        pool.close().await;
        result?;
        for folder in WORKSPACE_TOP_FOLDERS {
            std::fs::create_dir_all(root.join(folder))?;
        }
        if !registry
            .workspaces
            .iter()
            .any(|w| w.id == pending.workspace_id)
        {
            registry.workspaces.push(WorkspaceRecord {
                id: pending.workspace_id.clone(),
                name: pending.name,
                root: pending.root,
                marker_id: pending.marker_id,
                created_at: pending.created_at,
            });
        }
        registry.active_id = Some(pending.workspace_id);
        registry.pending_creation = None;
        registry::save_registry(&self.data_dir, registry)?;
        Ok(true)
    }

    /// Creates and activates a workspace in a new or empty folder. The folder must not overlap
    /// Kivo's private data or another workspace root.
    pub async fn create_workspace(&self, root: &Path, name: &str) -> KivoResult<WorkspaceHandle> {
        let (display_name, _) = fs::normalize_name(name)?;
        let loaded = registry::load_registry(&self.data_dir)?;
        let mut registry = loaded.registry;
        let data_dir = fs::resolve_dir(&self.data_dir)?;
        let target = fs::resolve_dir(root)?;

        if fs::paths_overlap(&target, &data_dir) {
            return Err(KivoError::validation(
                "folder",
                "Choose a folder outside Kivo's private data.",
            ));
        }
        if target.parent().is_none() {
            return Err(KivoError::validation(
                "folder",
                "Choose a folder inside a drive.",
            ));
        }
        for record in &registry.workspaces {
            if fs::paths_overlap(&target, Path::new(&record.root)) {
                return Err(KivoError::validation(
                    "folder",
                    "That folder overlaps another Kivo workspace.",
                ));
            }
        }
        if target.exists() {
            if !target.is_dir() {
                return Err(KivoError::validation(
                    "folder",
                    "Choose a folder, not a file.",
                ));
            }
            let mut entries = std::fs::read_dir(&target)?;
            if entries.next().is_some() {
                return Err(KivoError::validation(
                    "folder",
                    "Choose a new or empty folder for this workspace.",
                ));
            }
        } else {
            std::fs::create_dir_all(&target)
                .map_err(|_| KivoError::validation("folder", "The folder could not be created."))?;
        }

        let id = self.ids.next_id();
        let marker_id = random_id();
        let created_at = format_timestamp(self.clock.now());
        let root_string = target.to_string_lossy().to_string();

        // 1. Persist creation intent (resumable receipt).
        registry.pending_creation = Some(PendingCreation {
            workspace_id: id.clone(),
            name: display_name.clone(),
            root: root_string.clone(),
            marker_id: marker_id.clone(),
            created_at: created_at.clone(),
        });
        registry::save_registry(&self.data_dir, &registry)?;

        // 2. Owned marker and user-visible folders in the chosen root.
        fs::write_marker(&target, &marker_id)?;
        for folder in WORKSPACE_TOP_FOLDERS {
            std::fs::create_dir_all(target.join(folder))?;
        }

        // 3. Private workspace storage and database.
        let ws_dir = self.workspace_dir(&id);
        std::fs::create_dir_all(ws_dir.join("recovery"))?;
        std::fs::create_dir_all(ws_dir.join("cache"))?;
        std::fs::create_dir_all(ws_dir.join("staging"))?;
        let db_path = self.db_path(&id);
        let pool = database::open_pool(&db_path).await?;
        let setup: KivoResult<()> = async {
            database::migrate_guarded(&pool, &ws_dir.join("recovery"), self.clock.clone()).await?;
            sqlx::query(
                "INSERT OR IGNORE INTO workspace_info (id, workspace_uuid, format_version, display_name, created_at) VALUES (1, ?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(fs::WORKSPACE_FORMAT_VERSION as i64)
            .bind(&display_name)
            .bind(&created_at)
            .execute(&pool)
            .await?;
            Ok(())
        }
        .await;
        if let Err(error) = setup {
            pool.close().await;
            return Err(error);
        }

        // 4. Registry activation.
        registry.workspaces.push(WorkspaceRecord {
            id: id.clone(),
            name: display_name.clone(),
            root: root_string,
            marker_id: marker_id.clone(),
            created_at,
        });
        registry.active_id = Some(id.clone());
        registry.pending_creation = None;
        if let Err(error) = registry::save_registry(&self.data_dir, &registry) {
            pool.close().await;
            return Err(error);
        }

        Ok(WorkspaceHandle {
            id,
            name: display_name,
            root: target,
            marker_id,
            pool,
            writer: Arc::new(AsyncMutex::new(())),
            db_path,
        })
    }

    /// Opens a registered workspace for switching or retry.
    pub async fn open(&self, id: &str) -> KivoResult<OpenOutcome> {
        let loaded = registry::load_registry(&self.data_dir)?;
        self.open_record(&loaded.registry.workspaces, id).await
    }

    async fn open_record(
        &self,
        workspaces: &[WorkspaceRecord],
        id: &str,
    ) -> KivoResult<OpenOutcome> {
        let record = workspaces
            .iter()
            .find(|w| w.id == id)
            .cloned()
            .ok_or_else(|| KivoError::Missing("That workspace is not registered.".into()))?;
        let root = PathBuf::from(&record.root);
        if !root.is_dir() {
            return Ok(OpenOutcome::MissingRoot(Self::recovery_state(
                &record,
                RecoveryReason::MissingRoot,
            )));
        }
        match fs::read_marker(&root) {
            Ok(Some(marker))
                if marker.marker_id == record.marker_id
                    && marker.format_version == fs::WORKSPACE_FORMAT_VERSION => {}
            Ok(_) => {
                return Ok(OpenOutcome::MissingRoot(Self::recovery_state(
                    &record,
                    RecoveryReason::MarkerMismatch,
                )))
            }
            Err(KivoError::Corrupt(_)) => {
                return Ok(OpenOutcome::MissingRoot(Self::recovery_state(
                    &record,
                    RecoveryReason::MarkerMismatch,
                )))
            }
            Err(error) => return Err(error),
        }

        let db_path = self.db_path(id);
        if !db_path.exists() {
            // Never silently recreate a replacement database.
            return Err(KivoError::Corrupt(
                "The workspace database is missing. Restore a backup or choose another workspace."
                    .into(),
            ));
        }
        let pool = database::open_pool(&db_path).await?;
        let ws_dir = self.workspace_dir(id);
        if let Err(error) =
            database::migrate_guarded(&pool, &ws_dir.join("recovery"), self.clock.clone()).await
        {
            pool.close().await;
            return Err(error);
        }
        let info: Option<String> =
            sqlx::query_scalar("SELECT workspace_uuid FROM workspace_info WHERE id = 1")
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
        if info.as_deref() != Some(id) {
            pool.close().await;
            return Err(KivoError::Corrupt(
                "The workspace database does not match its workspace identity.".into(),
            ));
        }
        let canonical_root = fs::resolve_dir(&root)?;
        Ok(OpenOutcome::Ready(WorkspaceHandle {
            id: record.id,
            name: record.name,
            root: canonical_root,
            marker_id: record.marker_id,
            pool,
            writer: Arc::new(AsyncMutex::new(())),
            db_path,
        }))
    }

    /// Relinks a workspace to a folder only when its marker identity matches the recorded ID.
    pub async fn relink(&self, id: &str, new_root: &Path) -> KivoResult<OpenOutcome> {
        let loaded = registry::load_registry(&self.data_dir)?;
        let mut registry = loaded.registry;
        let Some(index) = registry.workspaces.iter().position(|w| w.id == id) else {
            return Err(KivoError::Missing(
                "That workspace is not registered.".into(),
            ));
        };
        let record = registry.workspaces[index].clone();
        if !new_root.exists() || !new_root.is_dir() {
            return Err(KivoError::validation(
                "folder",
                "Choose an existing folder that contains this workspace.",
            ));
        }
        let candidate = fs::resolve_dir(new_root)?;
        let data_dir = fs::resolve_dir(&self.data_dir)?;
        if fs::paths_overlap(&candidate, &data_dir) {
            return Err(KivoError::validation(
                "folder",
                "Choose a folder outside Kivo's private data.",
            ));
        }
        for other in &registry.workspaces {
            if other.id != id && fs::paths_overlap(&candidate, Path::new(&other.root)) {
                return Err(KivoError::validation(
                    "folder",
                    "That folder overlaps another Kivo workspace.",
                ));
            }
        }
        let marker = match fs::read_marker(&candidate) {
            Ok(Some(marker)) => marker,
            Ok(None) => {
                return Err(KivoError::validation(
                    "folder",
                    "That folder does not contain a Kivo workspace marker.",
                ))
            }
            Err(_) => {
                return Err(KivoError::validation(
                    "folder",
                    "That folder does not contain a valid Kivo workspace marker.",
                ))
            }
        };
        if marker.marker_id != record.marker_id
            || marker.format_version != fs::WORKSPACE_FORMAT_VERSION
        {
            return Err(KivoError::validation(
                "folder",
                "That folder belongs to a different workspace.",
            ));
        }
        registry.workspaces[index].root = candidate.to_string_lossy().to_string();
        registry.active_id = Some(id.to_string());
        registry::save_registry(&self.data_dir, &registry)?;
        self.open_record(&registry.workspaces, id).await
    }

    pub async fn set_active(&self, id: &str) -> KivoResult<()> {
        let loaded = registry::load_registry(&self.data_dir)?;
        let mut registry = loaded.registry;
        if !registry.workspaces.iter().any(|w| w.id == id) {
            return Err(KivoError::Missing(
                "That workspace is not registered.".into(),
            ));
        }
        if registry.active_id.as_deref() != Some(id) {
            registry.active_id = Some(id.to_string());
            registry::save_registry(&self.data_dir, &registry)?;
        }
        Ok(())
    }

    pub async fn workspaces(&self) -> KivoResult<Vec<WorkspaceRecord>> {
        Ok(registry::load_registry(&self.data_dir)?.registry.workspaces)
    }
}
