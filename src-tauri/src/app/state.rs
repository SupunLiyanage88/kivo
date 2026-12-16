use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex as AsyncMutex, MutexGuard};

use crate::app::clock::{random_id, Clock, IdSource};
use crate::app::context::Context;
use crate::app::error::{KivoError, KivoResult};
use crate::modules::projects::ProjectService;
use crate::modules::workspace::{
    OpenOutcome, RecoveryState, WorkspaceHandle, WorkspaceRecord, WorkspaceService,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceDto {
    pub id: String,
    pub name: String,
    pub root: String,
    pub created_at: String,
}

impl From<WorkspaceRecord> for WorkspaceDto {
    fn from(record: WorkspaceRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            root: record.root,
            created_at: record.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootResponse {
    pub workspaces: Vec<WorkspaceDto>,
    pub active_id: Option<String>,
    pub generation: u64,
    pub build_version: String,
    pub context: Option<Context>,
    pub recovery: Option<RecoveryState>,
    pub schema_version: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwitchResponse {
    pub workspaces: Vec<WorkspaceDto>,
    pub active_id: Option<String>,
    pub generation: u64,
    pub context: Option<Context>,
    pub recovery: Option<RecoveryState>,
}

/// Opaque, session-scoped grant for a user-chosen folder. The renderer never gets a raw
/// filesystem capability; every path is revalidated in Rust.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grant {
    pub grant_id: String,
    pub display_path: String,
}

pub struct AppInner {
    pub generation: u64,
    pub active: Option<WorkspaceHandle>,
    pub recovery: Option<RecoveryState>,
    pub grants: HashMap<String, PathBuf>,
}

pub struct AppState {
    inner: AsyncMutex<AppInner>,
    service: WorkspaceService,
    projects: ProjectService,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
    build_version: String,
}

impl AppState {
    pub fn new(data_dir: PathBuf, clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Self {
        Self {
            inner: AsyncMutex::new(AppInner {
                generation: 0,
                active: None,
                recovery: None,
                grants: HashMap::new(),
            }),
            service: WorkspaceService::new(data_dir, clock.clone(), ids.clone()),
            projects: ProjectService::new(clock.clone(), ids.clone()),
            clock,
            ids,
            build_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    pub fn service(&self) -> &WorkspaceService {
        &self.service
    }

    pub fn projects(&self) -> &ProjectService {
        &self.projects
    }

    pub fn clock(&self) -> &Arc<dyn Clock> {
        &self.clock
    }

    pub fn ids(&self) -> &Arc<dyn IdSource> {
        &self.ids
    }

    pub fn build_version(&self) -> &str {
        &self.build_version
    }

    pub async fn lock_inner(&self) -> MutexGuard<'_, AppInner> {
        self.inner.lock().await
    }

    pub async fn boot(&self) -> KivoResult<BootResponse> {
        let mut inner = self.inner.lock().await;
        let outcome = self.service.boot().await?;
        self.close_active(&mut inner).await;
        inner.generation = inner.generation.saturating_add(1);
        let generation = inner.generation;
        let context = outcome.active.as_ref().map(|handle| Context {
            workspace_id: handle.id.clone(),
            generation,
        });
        inner.recovery = outcome.recovery.clone();
        inner.active = outcome.active;
        Ok(BootResponse {
            workspaces: outcome
                .workspaces
                .into_iter()
                .map(WorkspaceDto::from)
                .collect(),
            active_id: outcome.active_id,
            generation,
            build_version: outcome.build_version,
            context,
            recovery: outcome.recovery,
            schema_version: outcome.schema_version,
        })
    }

    /// Lifecycle hook: flush outgoing editors before a switch. v0.1 has no editors yet.
    /// v0.2 extends this hook to flush dirty editors and refuse switching on failed writes.
    async fn flush_outgoing(&self) -> KivoResult<()> {
        Ok(())
    }

    async fn close_active(&self, inner: &mut AppInner) {
        if let Some(handle) = inner.active.take() {
            // v0.1 has no background jobs or auxiliary windows. Later releases cancel jobs and
            // close auxiliary windows here before the pool is released.
            handle.pool.close().await;
        }
    }

    async fn finish_switch(
        &self,
        inner: &mut AppInner,
        id: &str,
        opened: OpenOutcome,
        generation: u64,
    ) -> KivoResult<SwitchResponse> {
        match opened {
            OpenOutcome::Ready(handle) => {
                inner.recovery = None;
                inner.active = Some(handle);
            }
            OpenOutcome::MissingRoot(state) => {
                inner.active = None;
                inner.recovery = Some(state);
            }
        }
        let workspaces = self.service.workspaces().await?;
        let context = inner.active.as_ref().map(|handle| Context {
            workspace_id: handle.id.clone(),
            generation,
        });
        Ok(SwitchResponse {
            workspaces: workspaces.into_iter().map(WorkspaceDto::from).collect(),
            active_id: Some(id.to_string()),
            generation,
            context,
            recovery: inner.recovery.clone(),
        })
    }

    pub async fn switch_workspace(&self, id: &str) -> KivoResult<SwitchResponse> {
        let mut inner = self.inner.lock().await;
        let opened = self.service.open(id).await?;
        self.flush_outgoing().await?;
        self.close_active(&mut inner).await;
        inner.generation = inner.generation.saturating_add(1);
        let generation = inner.generation;
        self.service.set_active(id).await?;
        self.finish_switch(&mut inner, id, opened, generation).await
    }

    pub async fn create_workspace(&self, grant_id: &str, name: &str) -> KivoResult<SwitchResponse> {
        let mut inner = self.inner.lock().await;
        let path =
            inner.grants.get(grant_id).cloned().ok_or_else(|| {
                KivoError::validation("folder", "Choose a folder for the workspace.")
            })?;
        let handle = self.service.create_workspace(&path, name).await?;
        self.flush_outgoing().await?;
        self.close_active(&mut inner).await;
        inner.generation = inner.generation.saturating_add(1);
        let generation = inner.generation;
        let id = handle.id.clone();
        inner.active = Some(handle);
        inner.recovery = None;
        inner.grants.remove(grant_id);
        let workspaces = self.service.workspaces().await?;
        Ok(SwitchResponse {
            workspaces: workspaces.into_iter().map(WorkspaceDto::from).collect(),
            active_id: Some(id.clone()),
            generation,
            context: Some(Context {
                workspace_id: id,
                generation,
            }),
            recovery: None,
        })
    }

    pub async fn relink_workspace(&self, id: &str, grant_id: &str) -> KivoResult<SwitchResponse> {
        let mut inner = self.inner.lock().await;
        let path =
            inner.grants.get(grant_id).cloned().ok_or_else(|| {
                KivoError::validation("folder", "Choose the workspace folder again.")
            })?;
        let opened = self.service.relink(id, &path).await?;
        self.flush_outgoing().await?;
        self.close_active(&mut inner).await;
        inner.generation = inner.generation.saturating_add(1);
        let generation = inner.generation;
        inner.grants.remove(grant_id);
        self.finish_switch(&mut inner, id, opened, generation).await
    }

    pub async fn register_grant(&self, path: PathBuf) -> KivoResult<Grant> {
        if !path.is_dir() {
            return Err(KivoError::validation("folder", "Choose a folder."));
        }
        let resolved = crate::infrastructure::filesystem::resolve_dir(&path)?;
        let grant_id = format!("grant-{}", random_id());
        let mut inner = self.inner.lock().await;
        inner.grants.insert(grant_id.clone(), resolved.clone());
        Ok(Grant {
            grant_id,
            display_path: resolved.to_string_lossy().to_string(),
        })
    }

    pub async fn list_workspaces(&self) -> KivoResult<Vec<WorkspaceDto>> {
        Ok(self
            .service
            .workspaces()
            .await?
            .into_iter()
            .map(WorkspaceDto::from)
            .collect())
    }
}

/// Validates the caller context: current generation, an open workspace and matching workspace ID.
pub fn check_context<'a>(
    inner: &'a AppInner,
    context: &Context,
) -> KivoResult<&'a WorkspaceHandle> {
    if inner.generation != context.generation {
        return Err(KivoError::Unavailable(
            "The workspace session changed. Reload and try again.".into(),
        ));
    }
    let Some(handle) = inner.active.as_ref() else {
        return Err(KivoError::Unavailable("No workspace is open.".into()));
    };
    if handle.id != context.workspace_id {
        return Err(KivoError::Denied(
            "This request belongs to another workspace.".into(),
        ));
    }
    Ok(handle)
}
