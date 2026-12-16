use std::sync::Arc;

use serde::Serialize;

use crate::app::clock::{format_timestamp, Clock};
use crate::app::error::{KivoError, KivoResult};
use crate::modules::workspace::WorkspaceHandle;

/// Device-scoped preference keys. Portable user records never live in this table.
pub const ALLOWED_SETTING_KEYS: [&str; 8] = [
    "pins",
    "recentProjects",
    "ui.activeRoute",
    "ui.sidebarWidth",
    "ui.theme",
    "ui.accent",
    "ui.reducedMotion",
    "ui.archiveFilter",
];

const MAX_SETTING_BYTES: usize = 16 * 1024;
const MAX_RECENT: usize = 8;

fn validate_key(key: &str) -> KivoResult<()> {
    if ALLOWED_SETTING_KEYS.contains(&key) {
        Ok(())
    } else {
        Err(KivoError::validation(
            "key",
            "That setting is not supported.",
        ))
    }
}

fn validate_value(value: &str) -> KivoResult<()> {
    if value.len() > MAX_SETTING_BYTES {
        return Err(KivoError::validation(
            "value",
            "That setting value is too large.",
        ));
    }
    serde_json::from_str::<serde_json::Value>(value)
        .map_err(|_| KivoError::validation("value", "That setting value is not valid JSON."))?;
    Ok(())
}

pub async fn get(handle: &WorkspaceHandle, key: &str) -> KivoResult<Option<String>> {
    validate_key(key)?;
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM settings WHERE key = ?")
        .bind(key)
        .fetch_optional(&handle.pool)
        .await?;
    Ok(value)
}

pub async fn set(
    handle: &WorkspaceHandle,
    key: &str,
    value: &str,
    clock: &Arc<dyn Clock>,
) -> KivoResult<()> {
    validate_key(key)?;
    validate_value(value)?;
    let _guard = handle.writer.lock().await;
    let now = format_timestamp(clock.now());
    upsert(&handle.pool, key, value, &now).await
}

async fn upsert(pool: &sqlx::SqlitePool, key: &str, value: &str, now: &str) -> KivoResult<()> {
    sqlx::query(
        "INSERT INTO settings (key, value, schema_version, updated_at, device_scope) VALUES (?, ?, 1, ?, 'device') ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at, schema_version = excluded.schema_version",
    )
    .bind(key)
    .bind(value)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

/// Records a project as most recently opened (device setting, capped at 8, newest first).
pub async fn touch_recent(
    handle: &WorkspaceHandle,
    clock: &Arc<dyn Clock>,
    project_id: &str,
) -> KivoResult<Vec<String>> {
    let exists: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM projects WHERE id = ? AND deleted_at IS NULL")
            .bind(project_id)
            .fetch_optional(&handle.pool)
            .await?;
    if exists.is_none() {
        return Err(KivoError::Missing("That project no longer exists.".into()));
    }
    let _guard = handle.writer.lock().await;
    let current: Option<String> =
        sqlx::query_scalar("SELECT value FROM settings WHERE key = 'recentProjects'")
            .fetch_optional(&handle.pool)
            .await?;
    let mut ids: Vec<String> = current
        .and_then(|value| serde_json::from_str::<Vec<String>>(&value).ok())
        .unwrap_or_default();
    ids.retain(|existing| existing != project_id);
    ids.insert(0, project_id.to_string());
    ids.truncate(MAX_RECENT);
    let encoded = serde_json::to_string(&ids)
        .map_err(|_| KivoError::Io("The recent list could not be saved.".into()))?;
    let now = format_timestamp(clock.now());
    upsert(&handle.pool, "recentProjects", &encoded, &now).await?;
    Ok(ids)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentSummary {
    pub ids: Vec<String>,
}
