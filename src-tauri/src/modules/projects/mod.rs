use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, Transaction};

use crate::app::clock::{format_timestamp, Clock, IdSource};
use crate::app::context::WriteEnvelope;
use crate::app::error::{KivoError, KivoResult};
use crate::infrastructure::filesystem as fs;
use crate::modules::workspace::WorkspaceHandle;

pub const PAGE_LIMIT: usize = 100;
const MAX_TAGS: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TopicDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color_token: Option<String>,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub project_count: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub status: String,
    pub topic_id: Option<String>,
    pub topic_name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub folder_key: String,
    pub tags: Vec<String>,
    pub revision: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicSaveInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color_token: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSaveInput {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub topic_id: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectListQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub topic_id: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Clone, Debug, sqlx::FromRow)]
struct ProjectRow {
    id: String,
    revision: i64,
    topic_id: Option<String>,
    name: String,
    normalized_name: String,
    description: String,
    status: String,
    color: Option<String>,
    icon: Option<String>,
    folder_key: String,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
    topic_name: Option<String>,
}

#[derive(Clone, Debug, sqlx::FromRow)]
struct TopicRow {
    id: String,
    revision: i64,
    name: String,
    normalized_name: String,
    description: String,
    color_token: Option<String>,
    created_at: String,
    updated_at: String,
    deleted_at: Option<String>,
}

const PROJECT_SELECT: &str = "SELECT p.id, p.revision, p.topic_id, p.name, p.normalized_name, p.description, p.status, p.color, p.icon, p.folder_key, p.created_at, p.updated_at, p.deleted_at, t.name AS topic_name FROM projects p LEFT JOIN topics t ON t.id = p.topic_id";

const TOPIC_SELECT: &str = "SELECT t.id, t.revision, t.name, t.normalized_name, t.description, t.color_token, t.created_at, t.updated_at, t.deleted_at FROM topics t";

#[derive(Clone)]
pub struct ProjectService {
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
}

impl ProjectService {
    pub fn new(clock: Arc<dyn Clock>, ids: Arc<dyn IdSource>) -> Self {
        Self { clock, ids }
    }

    fn now(&self) -> String {
        format_timestamp(self.clock.now())
    }

    fn expires(&self) -> String {
        format_timestamp(self.clock.now() + chrono::Duration::hours(24))
    }

    // -----------------------------------------------------------------------
    // Topics
    // -----------------------------------------------------------------------

    pub async fn topic_save(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        input: TopicSaveInput,
    ) -> KivoResult<TopicDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        let (name, normalized) = fs::normalize_name(&input.name)?;
        let description = fs::normalize_description(input.description.as_deref(), "description")?;
        let color_token = fs::normalize_short_token(input.color_token.as_deref(), "colorToken")?;
        if let Some(id) = &input.id {
            fs::validate_id(id)?;
        }
        let is_create = input.id.is_none();
        if is_create && write.expected_revision != 0 {
            return Err(KivoError::validation(
                "expectedRevision",
                "A new topic must start at revision 0.",
            ));
        }
        if !is_create && write.expected_revision < 1 {
            return Err(KivoError::validation(
                "expectedRevision",
                "An update needs the current revision.",
            ));
        }
        let operation = if is_create {
            "topic_create"
        } else {
            "topic_update"
        };
        let scope = handle.id.as_str();
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &input)?;
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_topic_row(&mut tx, &result_id).await?.ok_or_else(|| {
                KivoError::Corrupt("The recorded change result is missing.".into())
            })?;
            let dto = self.topic_dto(&mut tx, row).await?;
            return Ok(dto);
        }

        let new_id = match &input.id {
            Some(id) => id.clone(),
            None => self.ids.next_id(),
        };

        if let Some(id) = &input.id {
            let existing = fetch_topic_row(&mut tx, id)
                .await?
                .ok_or_else(|| KivoError::Missing("That topic no longer exists.".into()))?;
            if existing.deleted_at.is_some() {
                return Err(KivoError::Missing("That topic is in Trash.".into()));
            }
            if existing.revision != write.expected_revision {
                return Err(KivoError::conflict(
                    Some("revision"),
                    "This topic changed since it was loaded. Reload and try again.",
                ));
            }
            self.ensure_topic_name_free(&mut tx, &normalized, Some(id))
                .await?;
            let new_revision = existing.revision + 1;
            let result = sqlx::query(
                "UPDATE topics SET name = ?, normalized_name = ?, description = ?, color_token = ?, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
            )
            .bind(&name)
            .bind(&normalized)
            .bind(&description)
            .bind(&color_token)
            .bind(&now)
            .bind(new_revision)
            .bind(id)
            .bind(existing.revision)
            .execute(&mut *tx)
            .await
            .map_err(|e| map_unique(e, "name", "A topic with this name already exists."))?;
            if result.rows_affected() != 1 {
                return Err(KivoError::conflict(
                    Some("revision"),
                    "This topic changed since it was loaded. Reload and try again.",
                ));
            }
            record_change(&mut tx, "topic", id, new_revision, "update", &now).await?;
            record_receipt(
                &mut tx,
                &write.request_id,
                operation,
                scope,
                &fingerprint,
                id,
                new_revision,
                &now,
                &self.expires(),
            )
            .await?;
        } else {
            self.ensure_topic_name_free(&mut tx, &normalized, None)
                .await?;
            sqlx::query(
                "INSERT INTO topics (id, revision, name, normalized_name, description, color_token, created_at, updated_at, deleted_at) VALUES (?, 1, ?, ?, ?, ?, ?, ?, NULL)",
            )
            .bind(&new_id)
            .bind(&name)
            .bind(&normalized)
            .bind(&description)
            .bind(&color_token)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| map_unique(e, "name", "A topic with this name already exists."))?;
            record_change(&mut tx, "topic", &new_id, 1, "create", &now).await?;
            record_receipt(
                &mut tx,
                &write.request_id,
                operation,
                scope,
                &fingerprint,
                &new_id,
                1,
                &now,
                &self.expires(),
            )
            .await?;
        }
        let row = fetch_topic_row(&mut tx, &new_id)
            .await?
            .ok_or_else(|| KivoError::Corrupt("The saved topic could not be read back.".into()))?;
        let dto = self.topic_dto(&mut tx, row).await?;
        tx.commit().await?;
        Ok(dto)
    }

    async fn ensure_topic_name_free(
        &self,
        tx: &mut Transaction<'_, sqlx::Sqlite>,
        normalized: &str,
        exclude_id: Option<&str>,
    ) -> KivoResult<()> {
        let conflict: Option<String> = match exclude_id {
            Some(id) => {
                sqlx::query_scalar(
                    "SELECT id FROM topics WHERE normalized_name = ? AND deleted_at IS NULL AND id <> ? LIMIT 1",
                )
                .bind(normalized)
                .bind(id)
                .fetch_optional(&mut **tx)
                .await?
            }
            None => {
                sqlx::query_scalar(
                    "SELECT id FROM topics WHERE normalized_name = ? AND deleted_at IS NULL LIMIT 1",
                )
                .bind(normalized)
                .fetch_optional(&mut **tx)
                .await?
            }
        };
        if conflict.is_some() {
            return Err(KivoError::validation(
                "name",
                "A topic with this name already exists.",
            ));
        }
        Ok(())
    }

    async fn topic_dto(&self, conn: &mut SqliteConnection, row: TopicRow) -> KivoResult<TopicDto> {
        let project_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM projects WHERE topic_id = ? AND deleted_at IS NULL",
        )
        .bind(&row.id)
        .fetch_one(&mut *conn)
        .await?;
        Ok(topic_to_dto(row, project_count))
    }

    pub async fn topic_list(&self, handle: &WorkspaceHandle) -> KivoResult<Vec<TopicDto>> {
        let mut conn = handle.pool.acquire().await?;
        let rows: Vec<TopicRow> = sqlx::query_as(&format!(
            "{TOPIC_SELECT} WHERE t.deleted_at IS NULL ORDER BY t.normalized_name ASC, t.id ASC LIMIT 500"
        ))
        .fetch_all(&mut *conn)
        .await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(self.topic_dto(&mut conn, row).await?);
        }
        Ok(items)
    }

    pub async fn topic_trash(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        id: &str,
    ) -> KivoResult<TopicDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        fs::validate_id(id)?;
        let operation = "topic_trash";
        let scope = handle.id.as_str();
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &id)?;
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_topic_row(&mut tx, &result_id).await?.ok_or_else(|| {
                KivoError::Corrupt("The recorded change result is missing.".into())
            })?;
            return self.topic_dto(&mut tx, row).await;
        }

        let existing = fetch_topic_row(&mut tx, id)
            .await?
            .ok_or_else(|| KivoError::Missing("That topic no longer exists.".into()))?;
        if existing.deleted_at.is_some() {
            return Err(KivoError::Missing("That topic is already in Trash.".into()));
        }
        if existing.revision != write.expected_revision {
            return Err(KivoError::conflict(
                Some("revision"),
                "This topic changed since it was loaded. Reload and try again.",
            ));
        }
        let new_revision = existing.revision + 1;
        let result = sqlx::query(
            "UPDATE topics SET deleted_at = ?, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
        )
        .bind(&now)
        .bind(&now)
        .bind(new_revision)
        .bind(id)
        .bind(existing.revision)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(KivoError::conflict(
                Some("revision"),
                "This topic changed since it was loaded. Reload and try again.",
            ));
        }
        record_change(&mut tx, "topic", id, new_revision, "trash", &now).await?;
        // Centralized detachment: unassign every project that referenced this topic.
        unassign_topic_projects(&mut tx, id, &now).await?;
        record_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            id,
            new_revision,
            &now,
            &self.expires(),
        )
        .await?;
        let row = fetch_topic_row(&mut tx, id).await?.ok_or_else(|| {
            KivoError::Corrupt("The trashed topic could not be read back.".into())
        })?;
        let dto = self.topic_dto(&mut tx, row).await?;
        tx.commit().await?;
        Ok(dto)
    }

    pub async fn topic_restore(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        id: &str,
    ) -> KivoResult<TopicDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        fs::validate_id(id)?;
        let operation = "topic_restore";
        let scope = handle.id.as_str();
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &id)?;
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_topic_row(&mut tx, &result_id).await?.ok_or_else(|| {
                KivoError::Corrupt("The recorded change result is missing.".into())
            })?;
            return self.topic_dto(&mut tx, row).await;
        }

        let existing = fetch_topic_row(&mut tx, id)
            .await?
            .ok_or_else(|| KivoError::Missing("That topic no longer exists.".into()))?;
        if existing.deleted_at.is_none() {
            return Err(KivoError::validation("id", "This topic is not in Trash."));
        }
        if existing.revision != write.expected_revision {
            return Err(KivoError::conflict(
                Some("revision"),
                "This topic changed since it was loaded. Reload and try again.",
            ));
        }
        self.ensure_topic_name_free(&mut tx, &existing.normalized_name, Some(id))
            .await
            .map_err(|_| {
                KivoError::conflict(
                    Some("name"),
                    "An active topic with this name already exists. Rename that topic first.",
                )
            })?;
        let new_revision = existing.revision + 1;
        let result = sqlx::query(
            "UPDATE topics SET deleted_at = NULL, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
        )
        .bind(&now)
        .bind(new_revision)
        .bind(id)
        .bind(existing.revision)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(KivoError::conflict(
                Some("revision"),
                "This topic changed since it was loaded. Reload and try again.",
            ));
        }
        record_change(&mut tx, "topic", id, new_revision, "restore", &now).await?;
        record_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            id,
            new_revision,
            &now,
            &self.expires(),
        )
        .await?;
        let row = fetch_topic_row(&mut tx, id).await?.ok_or_else(|| {
            KivoError::Corrupt("The restored topic could not be read back.".into())
        })?;
        let dto = self.topic_dto(&mut tx, row).await?;
        tx.commit().await?;
        Ok(dto)
    }

    // -----------------------------------------------------------------------
    // Projects
    // -----------------------------------------------------------------------

    pub async fn project_save(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        input: ProjectSaveInput,
    ) -> KivoResult<ProjectDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        let (name, normalized) = fs::normalize_name(&input.name)?;
        let description = fs::normalize_description(input.description.as_deref(), "description")?;
        let color = fs::normalize_short_token(input.color.as_deref(), "color")?;
        let icon = fs::normalize_short_token(input.icon.as_deref(), "icon")?;
        let tags = normalize_tags(input.tags.as_deref())?;
        if let Some(id) = &input.id {
            fs::validate_id(id)?;
        }
        let is_create = input.id.is_none();
        if is_create && write.expected_revision != 0 {
            return Err(KivoError::validation(
                "expectedRevision",
                "A new project must start at revision 0.",
            ));
        }
        if !is_create && write.expected_revision < 1 {
            return Err(KivoError::validation(
                "expectedRevision",
                "An update needs the current revision.",
            ));
        }
        let operation = if is_create {
            "project_create"
        } else {
            "project_update"
        };
        let scope = handle.id.as_str();
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &input)?;
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_project_row(&mut tx, &result_id)
                .await?
                .ok_or_else(|| {
                    KivoError::Corrupt("The recorded change result is missing.".into())
                })?;
            let labels = fetch_project_tags(&mut tx, &row.id).await?;
            return Ok(project_to_dto(row, labels));
        }

        // Validate the topic relation before writing anything.
        if let Some(topic_id) = input.topic_id.as_deref() {
            fs::validate_id(topic_id)?;
            let topic_active: Option<i64> =
                sqlx::query_scalar("SELECT 1 FROM topics WHERE id = ? AND deleted_at IS NULL")
                    .bind(topic_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            if topic_active.is_none() {
                return Err(KivoError::validation(
                    "topicId",
                    "Choose an existing active topic.",
                ));
            }
        }

        let new_id = match &input.id {
            Some(id) => id.clone(),
            None => self.ids.next_id(),
        };

        if let Some(id) = &input.id {
            let existing = fetch_project_row(&mut tx, id)
                .await?
                .ok_or_else(|| KivoError::Missing("That project no longer exists.".into()))?;
            if existing.deleted_at.is_some() {
                return Err(KivoError::Missing(
                    "That project is in Trash. Restore it first.".into(),
                ));
            }
            if existing.revision != write.expected_revision {
                return Err(KivoError::conflict(
                    Some("revision"),
                    "This project changed since it was loaded. Reload and try again.",
                ));
            }
            self.ensure_project_name_free(&mut tx, &normalized, Some(id))
                .await?;
            let new_revision = existing.revision + 1;
            let result = sqlx::query(
                "UPDATE projects SET topic_id = ?, name = ?, normalized_name = ?, description = ?, color = ?, icon = ?, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
            )
            .bind(&input.topic_id)
            .bind(&name)
            .bind(&normalized)
            .bind(&description)
            .bind(&color)
            .bind(&icon)
            .bind(&now)
            .bind(new_revision)
            .bind(id)
            .bind(existing.revision)
            .execute(&mut *tx)
            .await
            .map_err(|e| map_unique(e, "name", "A project with this name already exists."))?;
            if result.rows_affected() != 1 {
                return Err(KivoError::conflict(
                    Some("revision"),
                    "This project changed since it was loaded. Reload and try again.",
                ));
            }
            self.sync_tags(&mut tx, id, &tags, &now).await?;
            record_change(&mut tx, "project", id, new_revision, "update", &now).await?;
            record_receipt(
                &mut tx,
                &write.request_id,
                operation,
                scope,
                &fingerprint,
                id,
                new_revision,
                &now,
                &self.expires(),
            )
            .await?;
        } else {
            self.ensure_project_name_free(&mut tx, &normalized, None)
                .await?;
            let suffix = folder_suffix(&new_id);
            let folder_key = fs::make_folder_key(&name, &suffix);
            // File IO stays outside the database transaction.
            let project_dir = handle.root.join("Projects").join(&folder_key);
            std::fs::create_dir_all(project_dir.join("Notes"))
                .map_err(|_| KivoError::Io("The project folder could not be created.".into()))?;
            sqlx::query(
                "INSERT INTO projects (id, revision, topic_id, name, normalized_name, description, status, color, icon, folder_key, created_at, updated_at, deleted_at) VALUES (?, 1, ?, ?, ?, ?, 'active', ?, ?, ?, ?, ?, NULL)",
            )
            .bind(&new_id)
            .bind(&input.topic_id)
            .bind(&name)
            .bind(&normalized)
            .bind(&description)
            .bind(&color)
            .bind(&icon)
            .bind(&folder_key)
            .bind(&now)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| map_unique(e, "name", "A project with this name already exists."))?;
            self.sync_tags(&mut tx, &new_id, &tags, &now).await?;
            record_change(&mut tx, "project", &new_id, 1, "create", &now).await?;
            record_receipt(
                &mut tx,
                &write.request_id,
                operation,
                scope,
                &fingerprint,
                &new_id,
                1,
                &now,
                &self.expires(),
            )
            .await?;
        }

        let row = fetch_project_row(&mut tx, &new_id).await?.ok_or_else(|| {
            KivoError::Corrupt("The saved project could not be read back.".into())
        })?;
        let labels = fetch_project_tags(&mut tx, &new_id).await?;
        tx.commit().await?;
        Ok(project_to_dto(row, labels))
    }

    async fn ensure_project_name_free(
        &self,
        tx: &mut Transaction<'_, sqlx::Sqlite>,
        normalized: &str,
        exclude_id: Option<&str>,
    ) -> KivoResult<()> {
        let conflict: Option<String> = match exclude_id {
            Some(id) => {
                sqlx::query_scalar(
                    "SELECT id FROM projects WHERE normalized_name = ? AND deleted_at IS NULL AND id <> ? LIMIT 1",
                )
                .bind(normalized)
                .bind(id)
                .fetch_optional(&mut **tx)
                .await?
            }
            None => {
                sqlx::query_scalar(
                    "SELECT id FROM projects WHERE normalized_name = ? AND deleted_at IS NULL LIMIT 1",
                )
                .bind(normalized)
                .fetch_optional(&mut **tx)
                .await?
            }
        };
        if conflict.is_some() {
            return Err(KivoError::validation(
                "name",
                "A project with this name already exists.",
            ));
        }
        Ok(())
    }

    async fn sync_tags(
        &self,
        tx: &mut Transaction<'_, sqlx::Sqlite>,
        project_id: &str,
        tags: &[(String, String)],
        now: &str,
    ) -> KivoResult<()> {
        sqlx::query("DELETE FROM project_tags WHERE project_id = ?")
            .bind(project_id)
            .execute(&mut **tx)
            .await?;
        for (label, normalized) in tags {
            let existing: Option<String> = sqlx::query_scalar(
                "SELECT id FROM tags WHERE normalized_name = ? AND deleted_at IS NULL",
            )
            .bind(normalized)
            .fetch_optional(&mut **tx)
            .await?;
            let tag_id = match existing {
                Some(id) => id,
                None => {
                    let id = self.ids.next_id();
                    sqlx::query(
                        "INSERT INTO tags (id, revision, normalized_name, label, created_at, updated_at, deleted_at) VALUES (?, 1, ?, ?, ?, ?, NULL)",
                    )
                    .bind(&id)
                    .bind(normalized)
                    .bind(label)
                    .bind(now)
                    .bind(now)
                    .execute(&mut **tx)
                    .await?;
                    record_change(tx, "tag", &id, 1, "create", now).await?;
                    id
                }
            };
            sqlx::query(
                "INSERT OR IGNORE INTO project_tags (project_id, tag_id, created_at) VALUES (?, ?, ?)",
            )
            .bind(project_id)
            .bind(&tag_id)
            .bind(now)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    pub async fn project_get(&self, handle: &WorkspaceHandle, id: &str) -> KivoResult<ProjectDto> {
        fs::validate_id(id)?;
        let mut conn = handle.pool.acquire().await?;
        let row = fetch_project_row(&mut conn, id)
            .await?
            .ok_or_else(|| KivoError::Missing("That project no longer exists.".into()))?;
        let labels = fetch_project_tags(&mut conn, id).await?;
        Ok(project_to_dto(row, labels))
    }

    pub async fn project_list(
        &self,
        handle: &WorkspaceHandle,
        query: &ProjectListQuery,
    ) -> KivoResult<Page<ProjectDto>> {
        let status = query.status.as_deref().unwrap_or("active");
        let mut sql = format!("{PROJECT_SELECT} WHERE p.deleted_at IS NULL");
        match status {
            "active" | "archived" => {}
            "all" => {}
            _ => {
                return Err(KivoError::validation(
                    "status",
                    "That project filter is not valid.",
                ))
            }
        }
        let mut binds: Vec<String> = Vec::new();
        if status == "active" || status == "archived" {
            sql.push_str(" AND p.status = ?");
            binds.push(status.to_string());
        }
        let topic_filter = query
            .topic_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(topic_id) = topic_filter {
            if topic_id == "none" {
                sql.push_str(" AND p.topic_id IS NULL");
            } else {
                sql.push_str(" AND p.topic_id = ?");
                binds.push(topic_id.to_string());
            }
        }
        if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if q.chars().count() > 200 {
                return Err(KivoError::validation(
                    "q",
                    "Use 200 characters or fewer to search.",
                ));
            }
            let pattern = format!("%{}%", escape_like(&q.to_lowercase()));
            sql.push_str(" AND (LOWER(p.name) LIKE ? ESCAPE '\\' OR LOWER(p.description) LIKE ? ESCAPE '\\')");
            binds.push(pattern.clone());
            binds.push(pattern);
        }
        if let Some(cursor) = query.cursor.as_deref().filter(|s| !s.is_empty()) {
            let (last_name, last_id) = decode_cursor(cursor)?;
            sql.push_str(" AND (p.normalized_name > ? OR (p.normalized_name = ? AND p.id > ?))");
            binds.push(last_name.clone());
            binds.push(last_name);
            binds.push(last_id);
        }
        sql.push_str(" ORDER BY p.normalized_name ASC, p.id ASC LIMIT ?");
        let mut statement = sqlx::query_as::<_, ProjectRow>(&sql);
        for bind in &binds {
            statement = statement.bind(bind);
        }
        statement = statement.bind((PAGE_LIMIT + 1) as i64);
        let mut conn = handle.pool.acquire().await?;
        let mut rows = statement.fetch_all(&mut *conn).await?;
        let has_more = rows.len() > PAGE_LIMIT;
        if has_more {
            rows.truncate(PAGE_LIMIT);
        }
        let next = if has_more {
            rows.last()
                .map(|row| encode_cursor(&row.normalized_name, &row.id))
        } else {
            None
        };
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let labels = fetch_project_tags(&mut conn, &row.id).await?;
            items.push(project_to_dto(row, labels));
        }
        Ok(Page { items, next })
    }

    pub async fn project_list_trash(
        &self,
        handle: &WorkspaceHandle,
        _query: &ProjectListQuery,
    ) -> KivoResult<Page<ProjectDto>> {
        let sql = format!(
            "{PROJECT_SELECT} WHERE p.deleted_at IS NOT NULL ORDER BY p.deleted_at DESC, p.id ASC LIMIT ?"
        );
        let mut conn = handle.pool.acquire().await?;
        let rows: Vec<ProjectRow> = sqlx::query_as(&sql)
            .bind(PAGE_LIMIT as i64)
            .fetch_all(&mut *conn)
            .await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            let labels = fetch_project_tags(&mut conn, &row.id).await?;
            items.push(project_to_dto(row, labels));
        }
        Ok(Page { items, next: None })
    }

    pub async fn project_archive(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        id: &str,
        archived: bool,
    ) -> KivoResult<ProjectDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        fs::validate_id(id)?;
        let operation = if archived {
            "project_archive"
        } else {
            "project_unarchive"
        };
        let scope = handle.id.as_str();
        let payload = serde_json::json!({ "id": id, "archived": archived });
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &payload)?;
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_project_row(&mut tx, &result_id)
                .await?
                .ok_or_else(|| {
                    KivoError::Corrupt("The recorded change result is missing.".into())
                })?;
            let labels = fetch_project_tags(&mut tx, &result_id).await?;
            return Ok(project_to_dto(row, labels));
        }

        let existing = fetch_project_row(&mut tx, id)
            .await?
            .ok_or_else(|| KivoError::Missing("That project no longer exists.".into()))?;
        if existing.deleted_at.is_some() {
            return Err(KivoError::Missing("That project is in Trash.".into()));
        }
        if existing.revision != write.expected_revision {
            return Err(KivoError::conflict(
                Some("revision"),
                "This project changed since it was loaded. Reload and try again.",
            ));
        }
        let target_status = if archived { "archived" } else { "active" };
        let new_revision = if existing.status == target_status {
            existing.revision
        } else {
            let new_revision = existing.revision + 1;
            let result = sqlx::query(
                "UPDATE projects SET status = ?, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
            )
            .bind(target_status)
            .bind(&now)
            .bind(new_revision)
            .bind(id)
            .bind(existing.revision)
            .execute(&mut *tx)
            .await?;
            if result.rows_affected() != 1 {
                return Err(KivoError::conflict(
                    Some("revision"),
                    "This project changed since it was loaded. Reload and try again.",
                ));
            }
            record_change(
                &mut tx,
                "project",
                id,
                new_revision,
                if archived { "archive" } else { "unarchive" },
                &now,
            )
            .await?;
            new_revision
        };
        record_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            id,
            new_revision,
            &now,
            &self.expires(),
        )
        .await?;
        let row = fetch_project_row(&mut tx, id).await?.ok_or_else(|| {
            KivoError::Corrupt("The archived project could not be read back.".into())
        })?;
        let labels = fetch_project_tags(&mut tx, id).await?;
        tx.commit().await?;
        Ok(project_to_dto(row, labels))
    }

    pub async fn project_trash(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        id: &str,
    ) -> KivoResult<ProjectDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        fs::validate_id(id)?;
        let operation = "project_trash";
        let scope = handle.id.as_str();
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &id)?;
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_project_row(&mut tx, &result_id)
                .await?
                .ok_or_else(|| {
                    KivoError::Corrupt("The recorded change result is missing.".into())
                })?;
            let labels = fetch_project_tags(&mut tx, &result_id).await?;
            return Ok(project_to_dto(row, labels));
        }

        let existing = fetch_project_row(&mut tx, id)
            .await?
            .ok_or_else(|| KivoError::Missing("That project no longer exists.".into()))?;
        if existing.deleted_at.is_some() {
            return Err(KivoError::Missing(
                "That project is already in Trash.".into(),
            ));
        }
        if existing.revision != write.expected_revision {
            return Err(KivoError::conflict(
                Some("revision"),
                "This project changed since it was loaded. Reload and try again.",
            ));
        }
        let new_revision = existing.revision + 1;
        let result = sqlx::query(
            "UPDATE projects SET deleted_at = ?, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
        )
        .bind(&now)
        .bind(&now)
        .bind(new_revision)
        .bind(id)
        .bind(existing.revision)
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(KivoError::conflict(
                Some("revision"),
                "This project changed since it was loaded. Reload and try again.",
            ));
        }
        record_change(&mut tx, "project", id, new_revision, "trash", &now).await?;
        detach_project_owned(&mut tx, id, &now).await?;
        record_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            id,
            new_revision,
            &now,
            &self.expires(),
        )
        .await?;
        let row = fetch_project_row(&mut tx, id).await?.ok_or_else(|| {
            KivoError::Corrupt("The trashed project could not be read back.".into())
        })?;
        let labels = fetch_project_tags(&mut tx, id).await?;
        tx.commit().await?;
        Ok(project_to_dto(row, labels))
    }

    pub async fn project_restore(
        &self,
        handle: &WorkspaceHandle,
        write: &WriteEnvelope,
        id: &str,
        new_name: Option<String>,
    ) -> KivoResult<ProjectDto> {
        ensure_workspace(handle, write)?;
        validate_request_id(&write.request_id)?;
        fs::validate_id(id)?;
        let operation = "project_restore";
        let scope = handle.id.as_str();
        let payload = serde_json::json!({ "id": id, "newName": new_name });
        let fingerprint = fingerprint(operation, scope, write.expected_revision, &payload)?;
        let normalized_new_name = match &new_name {
            Some(raw) => {
                let (display, normalized) = fs::normalize_name(raw).map_err(|_| {
                    KivoError::validation("newName", "Enter a valid name (1 to 100 characters).")
                })?;
                Some((display, normalized))
            }
            None => None,
        };
        let _guard = handle.writer.lock().await;
        let mut tx = handle.pool.begin().await?;
        let now = self.now();

        if let Some((result_id, _)) = check_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            &now,
        )
        .await?
        {
            let row = fetch_project_row(&mut tx, &result_id)
                .await?
                .ok_or_else(|| {
                    KivoError::Corrupt("The recorded change result is missing.".into())
                })?;
            let labels = fetch_project_tags(&mut tx, &result_id).await?;
            return Ok(project_to_dto(row, labels));
        }

        let existing = fetch_project_row(&mut tx, id)
            .await?
            .ok_or_else(|| KivoError::Missing("That project no longer exists.".into()))?;
        if existing.deleted_at.is_none() {
            return Err(KivoError::validation("id", "This project is not in Trash."));
        }
        if existing.revision != write.expected_revision {
            return Err(KivoError::conflict(
                Some("revision"),
                "This project changed since it was loaded. Reload and try again.",
            ));
        }
        let (target_name, target_normalized) = match &normalized_new_name {
            Some((display, normalized)) => (display.clone(), normalized.clone()),
            None => (existing.name.clone(), existing.normalized_name.clone()),
        };
        let collision: Option<String> = sqlx::query_scalar(
            "SELECT id FROM projects WHERE normalized_name = ? AND deleted_at IS NULL AND id <> ? LIMIT 1",
        )
        .bind(&target_normalized)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        if collision.is_some() {
            let field = if normalized_new_name.is_some() {
                "newName"
            } else {
                "name"
            };
            return Err(KivoError::conflict(
                Some(field),
                "An active project with this name already exists. Choose a new name to restore it.",
            ));
        }
        let new_revision = existing.revision + 1;
        let result = sqlx::query(
            "UPDATE projects SET name = ?, normalized_name = ?, deleted_at = NULL, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
        )
        .bind(&target_name)
        .bind(&target_normalized)
        .bind(&now)
        .bind(new_revision)
        .bind(id)
        .bind(existing.revision)
        .execute(&mut *tx)
        .await
        .map_err(|e| map_unique(e, "newName", "A project with this name already exists."))?;
        if result.rows_affected() != 1 {
            return Err(KivoError::conflict(
                Some("revision"),
                "This project changed since it was loaded. Reload and try again.",
            ));
        }
        record_change(&mut tx, "project", id, new_revision, "restore", &now).await?;
        record_receipt(
            &mut tx,
            &write.request_id,
            operation,
            scope,
            &fingerprint,
            id,
            new_revision,
            &now,
            &self.expires(),
        )
        .await?;
        let row = fetch_project_row(&mut tx, id).await?.ok_or_else(|| {
            KivoError::Corrupt("The restored project could not be read back.".into())
        })?;
        let labels = fetch_project_tags(&mut tx, id).await?;
        tx.commit().await?;
        Ok(project_to_dto(row, labels))
    }
}

/// Unassigns every project that referenced a topic. Runs inside the caller's transaction and
/// records a change row for each modified project. Later migrations extend this detachment helper.
pub(crate) async fn unassign_topic_projects(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    topic_id: &str,
    now: &str,
) -> KivoResult<()> {
    let ids: Vec<(String, i64)> =
        sqlx::query_as("SELECT id, revision FROM projects WHERE topic_id = ? ORDER BY id ASC")
            .bind(topic_id)
            .fetch_all(&mut **tx)
            .await?;
    for (id, revision) in ids {
        let new_revision = revision + 1;
        sqlx::query(
            "UPDATE projects SET topic_id = NULL, updated_at = ?, revision = ? WHERE id = ? AND revision = ?",
        )
        .bind(now)
        .bind(new_revision)
        .bind(&id)
        .bind(revision)
        .execute(&mut **tx)
        .await?;
        record_change(tx, "project", &id, new_revision, "unassign", now).await?;
    }
    Ok(())
}

/// Central place for detaching feature records owned by a project when it is trashed.
/// v0.1 has no project-owned feature tables yet; later migrations extend this helper.
pub(crate) async fn detach_project_owned(
    _tx: &mut Transaction<'_, sqlx::Sqlite>,
    _project_id: &str,
    _now: &str,
) -> KivoResult<()> {
    Ok(())
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

fn ensure_workspace(handle: &WorkspaceHandle, write: &WriteEnvelope) -> KivoResult<()> {
    if write.context.workspace_id != handle.id {
        return Err(KivoError::Denied(
            "This request belongs to another workspace.".into(),
        ));
    }
    Ok(())
}

fn validate_request_id(request_id: &str) -> KivoResult<()> {
    if request_id.trim().is_empty() || request_id.len() > 128 {
        return Err(KivoError::validation(
            "requestId",
            "The request identifier is not valid.",
        ));
    }
    Ok(())
}

fn fingerprint<T: Serialize>(
    operation: &str,
    scope: &str,
    expected_revision: i64,
    input: &T,
) -> KivoResult<String> {
    let json = serde_json::to_string(input)
        .map_err(|_| KivoError::validation("input", "The request could not be encoded."))?;
    Ok(fs::sha256_hex(
        format!("{operation}\n{scope}\n{expected_revision}\n{json}").as_bytes(),
    ))
}

async fn check_receipt(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    request_id: &str,
    operation: &str,
    scope: &str,
    fingerprint: &str,
    now: &str,
) -> KivoResult<Option<(String, i64)>> {
    // Lazy cleanup of expired receipts keeps the table bounded.
    sqlx::query("DELETE FROM receipts WHERE expires_at < ?")
        .bind(now)
        .execute(&mut **tx)
        .await?;
    let row: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT fingerprint, result_id, revision FROM receipts WHERE request_id = ? AND operation = ? AND scope = ?",
    )
    .bind(request_id)
    .bind(operation)
    .bind(scope)
    .fetch_optional(&mut **tx)
    .await?;
    match row {
        Some((stored, result_id, revision)) => {
            if stored == fingerprint {
                Ok(Some((result_id, revision)))
            } else {
                Err(KivoError::validation(
                    "requestId",
                    "This request ID was already used for a different change.",
                ))
            }
        }
        None => Ok(None),
    }
}

#[allow(clippy::too_many_arguments)]
async fn record_receipt(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    request_id: &str,
    operation: &str,
    scope: &str,
    fingerprint: &str,
    result_id: &str,
    revision: i64,
    now: &str,
    expires_at: &str,
) -> KivoResult<()> {
    sqlx::query(
        "INSERT INTO receipts (request_id, operation, scope, fingerprint, result_id, revision, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(request_id)
    .bind(operation)
    .bind(scope)
    .bind(fingerprint)
    .bind(result_id)
    .bind(revision)
    .bind(now)
    .bind(expires_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn record_change(
    tx: &mut Transaction<'_, sqlx::Sqlite>,
    kind: &str,
    entity_id: &str,
    revision: i64,
    operation: &str,
    now: &str,
) -> KivoResult<()> {
    sqlx::query(
        "INSERT INTO changes (kind, entity_id, revision, operation, committed_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(kind)
    .bind(entity_id)
    .bind(revision)
    .bind(operation)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn map_unique(error: sqlx::Error, field: &str, message: &str) -> KivoError {
    if let sqlx::Error::Database(db) = &error {
        let message_lower = db.message().to_ascii_lowercase();
        let code = db.code().map(|c| c.to_string()).unwrap_or_default();
        if message_lower.contains("unique") || code == "2067" || code == "1555" {
            return KivoError::validation(field, message);
        }
        if message_lower.contains("foreign key") {
            return KivoError::validation("topicId", "Choose an existing active topic.");
        }
    }
    KivoError::from(error)
}

fn normalize_tags(raw: Option<&[String]>) -> KivoResult<Vec<(String, String)>> {
    let list = raw.unwrap_or(&[]);
    if list.len() > MAX_TAGS {
        return Err(KivoError::validation("tags", "Use at most 20 tags."));
    }
    let mut out: Vec<(String, String)> = Vec::new();
    for item in list {
        let (label, normalized) = fs::normalize_tag(item)?;
        if !out.iter().any(|(_, existing)| existing == &normalized) {
            out.push((label, normalized));
        }
    }
    Ok(out)
}

fn folder_suffix(id: &str) -> String {
    let compact: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    if compact.len() >= 8 {
        compact[compact.len() - 8..].to_string()
    } else if compact.is_empty() {
        uuid::Uuid::new_v4().simple().to_string()[..8].to_string()
    } else {
        compact
    }
}

async fn fetch_project_row(
    conn: &mut SqliteConnection,
    id: &str,
) -> KivoResult<Option<ProjectRow>> {
    let sql = format!("{PROJECT_SELECT} WHERE p.id = ?");
    Ok(sqlx::query_as::<_, ProjectRow>(&sql)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?)
}

async fn fetch_project_tags(
    conn: &mut SqliteConnection,
    project_id: &str,
) -> KivoResult<Vec<String>> {
    let labels: Vec<String> = sqlx::query_scalar(
        "SELECT t.label FROM tags t JOIN project_tags pt ON pt.tag_id = t.id WHERE pt.project_id = ? ORDER BY t.normalized_name ASC, t.id ASC",
    )
    .bind(project_id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(labels)
}

async fn fetch_topic_row(conn: &mut SqliteConnection, id: &str) -> KivoResult<Option<TopicRow>> {
    let sql = format!("{TOPIC_SELECT} WHERE t.id = ?");
    Ok(sqlx::query_as::<_, TopicRow>(&sql)
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?)
}

fn project_to_dto(row: ProjectRow, tags: Vec<String>) -> ProjectDto {
    ProjectDto {
        id: row.id,
        name: row.name,
        description: row.description,
        status: row.status,
        topic_id: row.topic_id,
        topic_name: row.topic_name,
        color: row.color,
        icon: row.icon,
        folder_key: row.folder_key,
        tags,
        revision: row.revision,
        created_at: row.created_at,
        updated_at: row.updated_at,
        deleted_at: row.deleted_at,
    }
}

fn topic_to_dto(row: TopicRow, project_count: i64) -> TopicDto {
    TopicDto {
        id: row.id,
        name: row.name,
        description: row.description,
        color_token: row.color_token,
        revision: row.revision,
        created_at: row.created_at,
        updated_at: row.updated_at,
        deleted_at: row.deleted_at,
        project_count,
    }
}

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn encode_cursor(normalized_name: &str, id: &str) -> String {
    let raw = format!("{normalized_name}\u{1f}{id}");
    hex::encode(raw.as_bytes())
}

fn decode_cursor(cursor: &str) -> KivoResult<(String, String)> {
    let bytes = hex::decode(cursor)
        .map_err(|_| KivoError::validation("cursor", "That page cursor is not valid."))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| KivoError::validation("cursor", "That page cursor is not valid."))?;
    let mut parts = text.splitn(2, '\u{1f}');
    let name = parts.next().unwrap_or_default().to_string();
    let id = parts.next().unwrap_or_default().to_string();
    if name.is_empty() || id.is_empty() {
        return Err(KivoError::validation(
            "cursor",
            "That page cursor is not valid.",
        ));
    }
    Ok((name, id))
}
