use serde::Deserialize;
use tauri::State;

use crate::app::error::{KivoError, Problem};
use crate::app::state::{AppState, BootResponse, Grant, SwitchResponse, WorkspaceDto};
use crate::infrastructure::filesystem;

#[tauri::command]
pub async fn boot_offline(state: State<'_, AppState>) -> Result<BootResponse, Problem> {
    state.boot().await.map_err(|e| e.problem())
}

#[tauri::command]
pub async fn workspace_list(state: State<'_, AppState>) -> Result<Vec<WorkspaceDto>, Problem> {
    state.list_workspaces().await.map_err(|e| e.problem())
}

/// Rust-mediated folder picker. The renderer receives an opaque grant, not a filesystem path
/// capability. Cancelling yields CANCELLED and no grant.
#[tauri::command]
pub async fn choose_root(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Grant, Problem> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Choose an empty folder for the workspace")
        .pick_folder(move |folder| {
            let _ = tx.send(folder);
        });
    let picked = rx.await.map_err(|_| KivoError::Cancelled.problem())?;
    let Some(file_path) = picked else {
        return Err(KivoError::Cancelled.problem());
    };
    let path = file_path
        .into_path()
        .map_err(|_| KivoError::Io("The chosen folder is not available.".into()).problem())?;
    let resolved = filesystem::resolve_dir(&path).map_err(|e| e.problem())?;
    if !resolved.is_dir() {
        return Err(KivoError::validation("folder", "Choose a folder.").problem());
    }
    state
        .register_grant(resolved)
        .await
        .map_err(|e| e.problem())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCreateArgs {
    pub grant_id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSwitchArgs {
    pub workspace_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRelinkArgs {
    pub workspace_id: String,
    pub grant_id: String,
}

#[tauri::command]
pub async fn workspace_create(
    state: State<'_, AppState>,
    input: WorkspaceCreateArgs,
) -> Result<SwitchResponse, Problem> {
    state
        .create_workspace(&input.grant_id, &input.name)
        .await
        .map_err(|e| e.problem())
}

#[tauri::command]
pub async fn workspace_switch(
    state: State<'_, AppState>,
    input: WorkspaceSwitchArgs,
) -> Result<SwitchResponse, Problem> {
    state
        .switch_workspace(&input.workspace_id)
        .await
        .map_err(|e| e.problem())
}

#[tauri::command]
pub async fn workspace_relink(
    state: State<'_, AppState>,
    input: WorkspaceRelinkArgs,
) -> Result<SwitchResponse, Problem> {
    state
        .relink_workspace(&input.workspace_id, &input.grant_id)
        .await
        .map_err(|e| e.problem())
}

#[tauri::command]
pub async fn workspace_retry(
    state: State<'_, AppState>,
    input: WorkspaceSwitchArgs,
) -> Result<SwitchResponse, Problem> {
    state
        .switch_workspace(&input.workspace_id)
        .await
        .map_err(|e| e.problem())
}
