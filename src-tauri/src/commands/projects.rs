use serde::Deserialize;
use tauri::State;

use crate::app::context::{Context, WriteEnvelope};
use crate::app::error::{KivoError, Problem};
use crate::app::state::{check_context, AppState};
use crate::modules::projects::{
    Page, ProjectDto, ProjectListQuery, ProjectSaveInput, TopicDto, TopicSaveInput,
};

fn problem(error: KivoError) -> Problem {
    error.problem()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextArgs {
    pub context: Context,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdArgs {
    pub context: Context,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicSaveArgs {
    #[serde(flatten)]
    pub write: WriteEnvelope,
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color_token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicTrashArgs {
    #[serde(flatten)]
    pub write: WriteEnvelope,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSaveArgs {
    #[serde(flatten)]
    pub write: WriteEnvelope,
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectListArgs {
    pub context: Context,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub topic_id: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectArchiveArgs {
    #[serde(flatten)]
    pub write: WriteEnvelope,
    pub id: String,
    pub archived: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTrashArgs {
    #[serde(flatten)]
    pub write: WriteEnvelope,
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRestoreArgs {
    #[serde(flatten)]
    pub write: WriteEnvelope,
    pub id: String,
    #[serde(default)]
    pub new_name: Option<String>,
}

// ---------------------------------------------------------------------------
// Topics
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn topic_list(
    state: State<'_, AppState>,
    input: ContextArgs,
) -> Result<Vec<TopicDto>, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(problem)?;
    state.projects().topic_list(handle).await.map_err(problem)
}

#[tauri::command]
pub async fn topic_save(
    state: State<'_, AppState>,
    input: TopicSaveArgs,
) -> Result<TopicDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .topic_save(
            handle,
            &input.write,
            TopicSaveInput {
                id: input.id,
                name: input.name,
                description: input.description,
                color_token: input.color_token,
            },
        )
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn topic_trash(
    state: State<'_, AppState>,
    input: TopicTrashArgs,
) -> Result<TopicDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .topic_trash(handle, &input.write, &input.id)
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn topic_restore(
    state: State<'_, AppState>,
    input: TopicTrashArgs,
) -> Result<TopicDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .topic_restore(handle, &input.write, &input.id)
        .await
        .map_err(problem)
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn project_list(
    state: State<'_, AppState>,
    input: ProjectListArgs,
) -> Result<Page<ProjectDto>, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(problem)?;
    state
        .projects()
        .project_list(
            handle,
            &ProjectListQuery {
                status: input.status,
                topic_id: input.topic_id,
                q: input.q,
                cursor: input.cursor,
            },
        )
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_get(state: State<'_, AppState>, input: IdArgs) -> Result<ProjectDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(problem)?;
    state
        .projects()
        .project_get(handle, &input.id)
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_save(
    state: State<'_, AppState>,
    input: ProjectSaveArgs,
) -> Result<ProjectDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .project_save(
            handle,
            &input.write,
            ProjectSaveInput {
                id: input.id,
                name: input.name,
                description: input.description,
                topic_id: input.topic_id,
                color: input.color,
                icon: input.icon,
                tags: input.tags,
            },
        )
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_archive(
    state: State<'_, AppState>,
    input: ProjectArchiveArgs,
) -> Result<ProjectDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .project_archive(handle, &input.write, &input.id, input.archived)
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_trash(
    state: State<'_, AppState>,
    input: ProjectTrashArgs,
) -> Result<ProjectDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .project_trash(handle, &input.write, &input.id)
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_restore(
    state: State<'_, AppState>,
    input: ProjectRestoreArgs,
) -> Result<ProjectDto, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.write.context).map_err(problem)?;
    state
        .projects()
        .project_restore(handle, &input.write, &input.id, input.new_name)
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_list_trash(
    state: State<'_, AppState>,
    input: ContextArgs,
) -> Result<Page<ProjectDto>, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(problem)?;
    state
        .projects()
        .project_list_trash(handle, &ProjectListQuery::default())
        .await
        .map_err(problem)
}

#[tauri::command]
pub async fn project_touch(
    state: State<'_, AppState>,
    input: IdArgs,
) -> Result<Vec<String>, Problem> {
    let inner = state.lock_inner().await;
    let handle = check_context(&inner, &input.context).map_err(problem)?;
    crate::modules::settings::touch_recent(handle, state.clock(), &input.id)
        .await
        .map_err(problem)
}
