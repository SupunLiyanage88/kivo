//! Key protection boundary for the vault (v0.5). v0.1 ships only the trait, the manager and a
//! test-only fake. No vault UI or production key provider is enabled here.
//!
//! Security requirement: user verification must be enforced on the protected key operation
//! itself. A plain consent prompt plus ordinary DPAPI does not meet this requirement. When no
//! verified provider is available, the provider returns `UnverifiedProvider` and releases no key.

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyPurpose {
    VaultDevice,
    VaultRecovery,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KeyError {
    #[error("User verification was denied.")]
    Denied,
    #[error("User verification was cancelled.")]
    Cancelled,
    #[error("This key provider does not enforce verified authorization and is disabled.")]
    UnverifiedProvider,
    #[error("The key is not available on this device.")]
    Unavailable,
    #[error("The key was not found.")]
    NotFound,
    #[error("The key provider failed.")]
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnrolledKey {
    pub key_id: String,
    pub provider: String,
    pub purpose: KeyPurpose,
}

/// Secret key bytes. Never printable, zeroed on drop.
pub struct KeyMaterial {
    bytes: Vec<u8>,
}

impl KeyMaterial {
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    pub fn expose(&self) -> &[u8] {
        &self.bytes
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

impl Drop for KeyMaterial {
    fn drop(&mut self) {
        self.bytes.fill(0);
    }
}

impl fmt::Debug for KeyMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyMaterial(<redacted>)")
    }
}

/// Provider contract. `unwrap` must require verification when the provider claims that guarantee;
/// `enroll` requires explicit user consent.
pub trait KeyProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn enroll(&self, purpose: KeyPurpose) -> Result<EnrolledKey, KeyError>;
    fn unwrap(&self, key_id: &str) -> Result<KeyMaterial, KeyError>;
    fn revoke(&self, key_id: &str) -> Result<(), KeyError>;
}

/// Uses one provider for a primary unlock. A failed, denied or cancelled verification yields no
/// key and never falls back automatically. The fallback is only used after a separate explicit
/// user action chooses another method.
pub struct KeyManager {
    primary: Arc<dyn KeyProvider>,
    fallback: Arc<dyn KeyProvider>,
}

impl KeyManager {
    pub fn new(primary: Arc<dyn KeyProvider>, fallback: Arc<dyn KeyProvider>) -> Self {
        Self { primary, fallback }
    }

    pub fn primary_name(&self) -> &'static str {
        self.primary.name()
    }

    pub fn unlock_primary(&self, key_id: &str) -> Result<KeyMaterial, KeyError> {
        match self.primary.unwrap(key_id) {
            Ok(material) => Ok(material),
            Err(error) => Err(error),
        }
    }

    /// Must only be called from a separate, explicit user action (for example "Use passphrase").
    pub fn unlock_with_fallback_explicit(&self, key_id: &str) -> Result<KeyMaterial, KeyError> {
        self.fallback.unwrap(key_id)
    }
}

/// Test-only fake provider. Never compiled into any production path that releases real keys.
pub struct TestKeyProvider {
    name: &'static str,
    outcome: Mutex<Option<KeyError>>,
    unwrap_calls: AtomicU32,
    released: AtomicU32,
    known_keys: Mutex<Vec<String>>,
}

impl TestKeyProvider {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            outcome: Mutex::new(None),
            unwrap_calls: AtomicU32::new(0),
            released: AtomicU32::new(0),
            known_keys: Mutex::new(Vec::new()),
        }
    }

    pub fn with_unwrap_outcome(self, outcome: KeyError) -> Self {
        if let Ok(mut guard) = self.outcome.lock() {
            *guard = Some(outcome);
        }
        self
    }

    pub fn set_unwrap_outcome(&self, outcome: KeyError) {
        if let Ok(mut guard) = self.outcome.lock() {
            *guard = Some(outcome);
        }
    }

    pub fn clear_unwrap_outcome(&self) {
        if let Ok(mut guard) = self.outcome.lock() {
            *guard = None;
        }
    }

    /// Enrolls a fake key and returns its id.
    pub fn enroll_for_test(&self, purpose: KeyPurpose) -> String {
        self.enroll(purpose)
            .map(|enrolled| enrolled.key_id)
            .unwrap_or_default()
    }

    pub fn register_for_test(&self, key_id: &str) {
        if let Ok(mut keys) = self.known_keys.lock() {
            if !keys.iter().any(|existing| existing == key_id) {
                keys.push(key_id.to_string());
            }
        }
    }

    pub fn unwrap_calls(&self) -> u32 {
        self.unwrap_calls.load(Ordering::SeqCst)
    }

    pub fn released_keys(&self) -> u32 {
        self.released.load(Ordering::SeqCst)
    }
}

impl KeyProvider for TestKeyProvider {
    fn name(&self) -> &'static str {
        self.name
    }

    fn enroll(&self, purpose: KeyPurpose) -> Result<EnrolledKey, KeyError> {
        let key_id = format!("{}-{}", self.name, uuid::Uuid::new_v4().simple());
        self.register_for_test(&key_id);
        Ok(EnrolledKey {
            key_id,
            provider: self.name.to_string(),
            purpose,
        })
    }

    fn unwrap(&self, key_id: &str) -> Result<KeyMaterial, KeyError> {
        self.unwrap_calls.fetch_add(1, Ordering::SeqCst);
        if let Ok(guard) = self.outcome.lock() {
            if let Some(outcome) = guard.as_ref() {
                return Err(outcome.clone());
            }
        }
        let known = self
            .known_keys
            .lock()
            .map(|keys| keys.iter().any(|existing| existing == key_id))
            .unwrap_or(false);
        if !known {
            return Err(KeyError::NotFound);
        }
        self.released.fetch_add(1, Ordering::SeqCst);
        Ok(KeyMaterial::from_bytes(vec![0x2a; 32]))
    }

    fn revoke(&self, key_id: &str) -> Result<(), KeyError> {
        if let Ok(mut keys) = self.known_keys.lock() {
            keys.retain(|existing| existing != key_id);
        }
        Ok(())
    }
}
