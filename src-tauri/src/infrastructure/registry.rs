use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app::error::{KivoError, KivoResult};

pub const REGISTRY_VERSION: u32 = 1;

/// One registered workspace. `root` is the canonical portable folder chosen by the user.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceRecord {
    pub id: String,
    pub name: String,
    pub root: String,
    pub marker_id: String,
    pub created_at: String,
}

/// Creation intent kept until activation is complete, so a crash can resume only owned artifacts.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PendingCreation {
    pub workspace_id: String,
    pub name: String,
    pub root: String,
    pub marker_id: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registry {
    pub version: u32,
    #[serde(default)]
    pub workspaces: Vec<WorkspaceRecord>,
    #[serde(default)]
    pub active_id: Option<String>,
    #[serde(default)]
    pub pending_creation: Option<PendingCreation>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            version: REGISTRY_VERSION,
            workspaces: Vec::new(),
            active_id: None,
            pending_creation: None,
        }
    }
}

#[derive(Debug)]
pub struct LoadedRegistry {
    pub registry: Registry,
    /// True only when no registry existed at all (first launch).
    pub created: bool,
    /// True when the primary file was unreadable and the previous generation was restored.
    pub recovered_from_previous: bool,
}

pub fn registry_path(data_dir: &Path) -> PathBuf {
    data_dir.join("registry.json")
}

fn previous_path(data_dir: &Path) -> PathBuf {
    data_dir.join("registry.prev.json")
}

fn parse_registry(bytes: &[u8]) -> Option<Registry> {
    let registry: Registry = serde_json::from_slice(bytes).ok()?;
    if registry.version == 0 || registry.version > REGISTRY_VERSION {
        return None;
    }
    Some(registry)
}

/// Loads the registry. First launch (no files) is distinct from parse failure.
/// A corrupt primary file falls back to the previous generation once; if that fails too,
/// the caller gets a CORRUPT problem and nothing is reset.
pub fn load_registry(data_dir: &Path) -> KivoResult<LoadedRegistry> {
    std::fs::create_dir_all(data_dir)?;
    let primary = registry_path(data_dir);
    let previous = previous_path(data_dir);

    if !primary.exists() {
        if let Ok(bytes) = std::fs::read(&previous) {
            if let Some(registry) = parse_registry(&bytes) {
                write_primary(data_dir, &registry)?;
                return Ok(LoadedRegistry {
                    registry,
                    created: false,
                    recovered_from_previous: true,
                });
            }
        }
        let registry = Registry::default();
        write_primary(data_dir, &registry)?;
        return Ok(LoadedRegistry {
            registry,
            created: true,
            recovered_from_previous: false,
        });
    }

    let bytes = std::fs::read(&primary)?;
    if let Some(registry) = parse_registry(&bytes) {
        return Ok(LoadedRegistry {
            registry,
            created: false,
            recovered_from_previous: false,
        });
    }

    // Parse failure of the primary: try the previous generation, never silently reset.
    if let Ok(prev_bytes) = std::fs::read(&previous) {
        if let Some(registry) = parse_registry(&prev_bytes) {
            write_primary(data_dir, &registry)?;
            return Ok(LoadedRegistry {
                registry,
                created: false,
                recovered_from_previous: true,
            });
        }
    }
    Err(KivoError::Corrupt(
        "The workspace registry could not be read. No workspaces were changed.".into(),
    ))
}

/// Versioned, atomic registry write. Keeps the previous generation recoverable.
pub fn save_registry(data_dir: &Path, registry: &Registry) -> KivoResult<()> {
    std::fs::create_dir_all(data_dir)?;
    let primary = registry_path(data_dir);
    if primary.exists() {
        let previous = previous_path(data_dir);
        let _ = std::fs::copy(&primary, &previous);
    }
    write_primary(data_dir, registry)
}

fn write_primary(data_dir: &Path, registry: &Registry) -> KivoResult<()> {
    use std::io::Write;
    let primary = registry_path(data_dir);
    let tmp = data_dir.join(format!(
        "registry.json.tmp-{}",
        uuid::Uuid::new_v4().simple()
    ));
    let bytes = serde_json::to_vec_pretty(registry)
        .map_err(|_| KivoError::Io("The workspace registry could not be written.".into()))?;
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, &primary).map_err(|_| {
        let _ = std::fs::remove_file(&tmp);
        KivoError::Io("The workspace registry could not be written.".into())
    })?;
    Ok(())
}
