use serde::{Deserialize, Serialize};

/// Identifies the open workspace and its in-process session generation.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    pub workspace_id: String,
    pub generation: u64,
}

/// Common envelope for every mutation. `expected_revision` is 0 for creates.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteEnvelope {
    pub context: Context,
    pub request_id: String,
    pub expected_revision: i64,
}
