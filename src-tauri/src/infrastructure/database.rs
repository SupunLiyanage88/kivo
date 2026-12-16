use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;

use crate::app::clock::{format_timestamp, Clock};
use crate::app::error::{KivoError, KivoResult};

/// Immutable SQLx migrations embedded at compile time.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

pub const POOL_MAX_CONNECTIONS: u32 = 4;
pub const BUSY_TIMEOUT_SECONDS: u64 = 5;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PragmaReport {
    pub foreign_keys: bool,
    pub wal: bool,
    pub synchronous_full: bool,
    pub busy_timeout_ok: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub schema_version: i64,
    pub integrity: String,
    pub foreign_key_violations: usize,
}

#[derive(Debug, Clone)]
pub struct MigrationReport {
    pub from_version: i64,
    pub to_version: i64,
    pub backup_created: Option<String>,
}

/// Opens a fixed-size SQLite pool with WAL, synchronous FULL, a 5s busy timeout and foreign keys
/// enabled on every connection.
pub async fn open_pool(db_path: &Path) -> KivoResult<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Full)
        .busy_timeout(Duration::from_secs(BUSY_TIMEOUT_SECONDS))
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(POOL_MAX_CONNECTIONS)
        .min_connections(1)
        .acquire_timeout(Duration::from_secs(10))
        .connect_with(options)
        .await?;
    verify_pragmas(&pool).await?;
    Ok(pool)
}

/// Checks that the connection contract really holds. Fails closed if it does not.
pub async fn verify_pragmas(pool: &SqlitePool) -> KivoResult<PragmaReport> {
    let foreign_keys: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(pool)
        .await?;
    let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(pool)
        .await?;
    let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
        .fetch_one(pool)
        .await?;
    let busy_timeout: i64 = sqlx::query_scalar("PRAGMA busy_timeout")
        .fetch_one(pool)
        .await?;
    let report = PragmaReport {
        foreign_keys: foreign_keys == 1,
        wal: journal.eq_ignore_ascii_case("wal"),
        synchronous_full: synchronous == 2,
        busy_timeout_ok: busy_timeout == (BUSY_TIMEOUT_SECONDS as i64) * 1000,
    };
    if !(report.foreign_keys && report.wal && report.synchronous_full && report.busy_timeout_ok) {
        return Err(KivoError::Corrupt(
            "The workspace database settings could not be verified.".into(),
        ));
    }
    Ok(report)
}

pub fn latest_schema_version() -> i64 {
    MIGRATOR.iter().map(|m| m.version).max().unwrap_or(0)
}

/// Returns the highest applied migration version, or 0 if migrations have never run.
pub async fn schema_version(pool: &SqlitePool) -> KivoResult<i64> {
    let exists: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(pool)
    .await?;
    if exists == 0 {
        return Ok(0);
    }
    let version: Option<i64> =
        sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations WHERE success = 1")
            .fetch_one(pool)
            .await?;
    Ok(version.unwrap_or(0))
}

/// Runs migrations under startup control. Backs up an existing database before an upgrade and
/// refuses to open a workspace created by a newer schema. Never resets data.
pub async fn migrate_guarded(
    pool: &SqlitePool,
    recovery_dir: &Path,
    clock: Arc<dyn Clock>,
) -> KivoResult<MigrationReport> {
    let latest = latest_schema_version();
    let current = schema_version(pool).await?;
    if current > latest {
        return Err(KivoError::Unavailable(
            "This workspace was created by a newer version of Kivo. Update Kivo to open it.".into(),
        ));
    }
    let mut backup_created = None;
    if current > 0 && current < latest {
        let name = backup_before_upgrade(pool, recovery_dir, clock, current).await?;
        backup_created = Some(name);
    }
    if current < latest {
        MIGRATOR.run(pool).await.map_err(|_| {
            KivoError::Corrupt("The workspace database could not be upgraded safely.".into())
        })?;
    }
    let after = schema_version(pool).await?;
    if after != latest {
        return Err(KivoError::Corrupt(
            "The workspace database upgrade did not complete.".into(),
        ));
    }
    Ok(MigrationReport {
        from_version: current,
        to_version: after,
        backup_created,
    })
}

async fn backup_before_upgrade(
    pool: &SqlitePool,
    recovery_dir: &Path,
    clock: Arc<dyn Clock>,
    from_version: i64,
) -> KivoResult<String> {
    std::fs::create_dir_all(recovery_dir)?;
    let stamp = clock.now().format("%Y%m%dT%H%M%S%3fZ");
    let mut name = format!("kivo-pre-upgrade-v{from_version}-{stamp}.db");
    let mut target = recovery_dir.join(&name);
    if target.exists() {
        name = format!(
            "kivo-pre-upgrade-v{from_version}-{stamp}-{}.db",
            uuid::Uuid::new_v4().simple()
        );
        target = recovery_dir.join(&name);
    }
    let target_string = target.to_string_lossy().to_string();
    sqlx::query("VACUUM INTO ?")
        .bind(target_string)
        .execute(pool)
        .await
        .map_err(|_| KivoError::Io("The pre-upgrade backup could not be written.".into()))?;
    Ok(name)
}

/// Read-only diagnostics for Settings and corruption screens.
pub async fn diagnostics(pool: &SqlitePool) -> KivoResult<Diagnostics> {
    let schema = schema_version(pool).await?;
    let checks: Vec<String> = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_all(pool)
        .await?;
    let integrity = if checks.len() == 1 && checks[0].eq_ignore_ascii_case("ok") {
        "ok".to_string()
    } else {
        "failed".to_string()
    };
    let violations: Vec<String> = sqlx::query_scalar("PRAGMA foreign_key_check")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    Ok(Diagnostics {
        schema_version: schema,
        integrity,
        foreign_key_violations: violations.len(),
    })
}

#[allow(dead_code)]
pub fn now_string(clock: &Arc<dyn Clock>) -> String {
    format_timestamp(clock.now())
}
