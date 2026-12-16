use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

use crate::app::error::{KivoError, KivoResult};

pub const WORKSPACE_MARKER_FILE: &str = ".kivo-workspace";
pub const WORKSPACE_FORMAT_VERSION: u32 = 1;

const RESERVED_DEVICE_NAMES: [&str; 9] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "LPT1", "COM2", "LPT2", "COM3",
];
const MAX_FOLDER_KEY: usize = 64;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceMarker {
    pub marker_id: String,
    pub format_version: u32,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Removes the Windows verbatim prefix so stored and displayed paths stay readable.
pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path
    }
}

/// Windows-aware comparison key for a path.
pub fn path_key(path: &Path) -> String {
    let text = strip_verbatim(path.to_path_buf())
        .to_string_lossy()
        .replace('/', "\\");
    let trimmed = text.trim_end_matches('\\');
    if trimmed.is_empty() {
        text.to_ascii_lowercase()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

/// True when two folders are equal or one contains the other.
pub fn paths_overlap(a: &Path, b: &Path) -> bool {
    let ka = path_key(a);
    let kb = path_key(b);
    if ka == kb {
        return true;
    }
    let prefix_a = format!("{ka}\\");
    let prefix_b = format!("{kb}\\");
    ka.starts_with(&prefix_b) || kb.starts_with(&prefix_a)
}

/// Resolves a folder to an absolute canonical path. The folder may not exist yet: the nearest
/// existing ancestor is canonicalized and the missing tail is appended.
pub fn resolve_dir(path: &Path) -> KivoResult<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    if absolute.exists() {
        return Ok(strip_verbatim(std::fs::canonicalize(&absolute)?));
    }
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = absolute.as_path();
    loop {
        match cursor.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                if let Some(name) = cursor.file_name() {
                    missing.push(name.to_os_string());
                }
                cursor = parent;
                if cursor.exists() {
                    break;
                }
            }
            _ => break,
        }
    }
    let mut base = if cursor.exists() {
        strip_verbatim(std::fs::canonicalize(cursor)?)
    } else {
        return Err(KivoError::validation(
            "folder",
            "That folder path is not valid.",
        ));
    };
    for part in missing.into_iter().rev() {
        base.push(part);
    }
    Ok(base)
}

/// Accepts only relative, root-bound paths: no drive letters, no parent segments, no NUL.
pub fn is_safe_relative(relative: &str) -> bool {
    if relative.is_empty() || relative.contains('\0') || relative.contains(':') {
        return false;
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return false;
    }
    let mut has_component = false;
    for component in path.components() {
        match component {
            Component::Normal(_) => has_component = true,
            Component::CurDir => {}
            _ => return false,
        }
    }
    has_component
}

/// Trim outer whitespace, normalize to NFC and keep display casing.
/// Comparison key is case-folded. Names are 1 to 100 Unicode characters.
pub fn normalize_name(raw: &str) -> KivoResult<(String, String)> {
    let display: String = raw.trim().nfc().collect();
    let count = display.chars().count();
    if count == 0 {
        return Err(KivoError::validation("name", "Enter a name."));
    }
    if count > 100 {
        return Err(KivoError::validation(
            "name",
            "Use 100 characters or fewer.",
        ));
    }
    if display.chars().any(|c| c.is_control()) {
        return Err(KivoError::validation(
            "name",
            "Remove control characters from the name.",
        ));
    }
    let normalized: String = display
        .nfc()
        .collect::<String>()
        .to_lowercase()
        .nfc()
        .collect();
    Ok((display, normalized))
}

/// Tags are 1 to 40 characters, trimmed and NFC normalized.
pub fn normalize_tag(raw: &str) -> KivoResult<(String, String)> {
    let display: String = raw.trim().nfc().collect();
    let count = display.chars().count();
    if count == 0 {
        return Err(KivoError::validation("tags", "Tags must not be empty."));
    }
    if count > 40 {
        return Err(KivoError::validation(
            "tags",
            "Use 40 characters or fewer for each tag.",
        ));
    }
    if display.chars().any(|c| c.is_control() || c == ',') {
        return Err(KivoError::validation(
            "tags",
            "Remove commas and control characters from tags.",
        ));
    }
    let normalized: String = display
        .nfc()
        .collect::<String>()
        .to_lowercase()
        .nfc()
        .collect();
    Ok((display, normalized))
}

pub fn normalize_description(raw: Option<&str>, field: &str) -> KivoResult<String> {
    let text = raw.unwrap_or("").trim().to_string();
    if text.chars().count() > 4000 {
        return Err(KivoError::validation(
            field,
            "Use 4000 characters or fewer.",
        ));
    }
    Ok(text)
}

/// Small lowercase tokens such as color or icon keys.
pub fn normalize_short_token(raw: Option<&str>, field: &str) -> KivoResult<Option<String>> {
    let Some(value) = raw else { return Ok(None) };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let valid = trimmed.len() <= 20
        && trimmed
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(KivoError::validation(field, "That value is not allowed."));
    }
    Ok(Some(trimmed.to_string()))
}

pub fn validate_id(id: &str) -> KivoResult<()> {
    if id.is_empty() || id.len() > 64 || id.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(KivoError::validation("id", "That identifier is not valid."));
    }
    Ok(())
}

/// Generates a stable folder key independent of the display name.
/// Reserved device names (CON, NUL, ...) and trailing dots are avoided.
pub fn make_folder_key(name: &str, suffix: &str) -> String {
    let mut slug = String::new();
    let mut pending_dash = false;
    for ch in name.nfkd().flat_map(|c| c.to_lowercase()) {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            if pending_dash && !slug.is_empty() {
                slug.push('-');
            }
            pending_dash = false;
            slug.push(ch);
            if slug.len() >= 40 {
                break;
            }
        } else {
            pending_dash = true;
        }
    }
    let slug = slug.trim_matches('-').to_string();
    let mut slug = if slug.is_empty() {
        "project".to_string()
    } else {
        slug
    };
    let upper = slug.to_ascii_uppercase();
    if RESERVED_DEVICE_NAMES.contains(&upper.as_str()) {
        slug = format!("p-{slug}");
    }
    let clean_suffix: String = suffix
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .take(8)
        .collect();
    let key = if clean_suffix.is_empty() {
        slug
    } else {
        format!("{slug}-{clean_suffix}")
    };
    key.trim_end_matches('.')
        .chars()
        .take(MAX_FOLDER_KEY)
        .collect()
}

pub fn write_marker(root: &Path, marker_id: &str) -> KivoResult<()> {
    use std::io::Write;
    std::fs::create_dir_all(root)?;
    let marker = WorkspaceMarker {
        marker_id: marker_id.to_string(),
        format_version: WORKSPACE_FORMAT_VERSION,
    };
    let bytes = serde_json::to_vec_pretty(&marker)
        .map_err(|_| KivoError::Io("The workspace marker could not be written.".into()))?;
    let path = root.join(WORKSPACE_MARKER_FILE);
    let mut file = std::fs::File::create(&path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

/// Returns `None` when no marker file exists. An unreadable or invalid marker is CORRUPT.
pub fn read_marker(root: &Path) -> KivoResult<Option<WorkspaceMarker>> {
    let path = root.join(WORKSPACE_MARKER_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path)?;
    let marker: WorkspaceMarker = serde_json::from_slice(&bytes).map_err(|_| {
        KivoError::Corrupt("The Kivo workspace marker in that folder is not valid.".into())
    })?;
    Ok(Some(marker))
}
