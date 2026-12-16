use serde::Deserialize;
use tauri::State;

use crate::app::context::Context;
use crate::app::error::Problem;
use crate::app::state::{check_context, AppState};
use crate::infrastructure::database::{self, Diagnostics};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsGetArgs {
    pub context: Context,
    pub key: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSetArgs {
    pub context: Context,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsArgs {
    pub context: Context,
}

#[tauri::command]
pub async fn settings_get(
    state: State<'_, AppState>,
    input: SettingsGetArgs,
) -> Result<Option<String>, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(|e| e.problem())?;
    crate::modules::settings::get(handle, &input.key)
        .await
        .map_err(|e| e.problem())
}

#[tauri::command]
pub async fn settings_set(
    state: State<'_, AppState>,
    input: SettingsSetArgs,
) -> Result<(), Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(|e| e.problem())?;
    crate::modules::settings::set(handle, &input.key, &input.value, state.clock())
        .await
        .map_err(|e| e.problem())
}

#[tauri::command]
pub async fn diagnostics(
    state: State<'_, AppState>,
    input: DiagnosticsArgs,
) -> Result<Diagnostics, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(|e| e.problem())?;
    database::diagnostics(&handle.pool)
        .await
        .map_err(|e| e.problem())
}
