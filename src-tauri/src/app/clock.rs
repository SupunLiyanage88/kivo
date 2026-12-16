use chrono::{DateTime, SecondsFormat, Utc};
use uuid::Uuid;

/// Injectable clock. Tests and services never call `Utc::now` directly.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// UTC RFC 3339 timestamp with milliseconds, for example `2026-12-16T10:00:00.000Z`.
pub fn format_timestamp(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// Injectable identifier source. Durable entity IDs are UUIDv7 strings.
pub trait IdSource: Send + Sync {
    fn next_id(&self) -> String;
}

pub struct UuidV7Source;

impl IdSource for UuidV7Source {
    fn next_id(&self) -> String {
        Uuid::now_v7().to_string()
    }
}

/// Unpredictable random identifier for markers, grants and correlation tokens.
pub fn random_id() -> String {
    Uuid::new_v4().simple().to_string()
}
