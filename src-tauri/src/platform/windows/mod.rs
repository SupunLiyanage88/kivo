//! Windows platform adapters. Window, session, shell and notification adapters are added in
//! later releases; v0.1 needs single-instance focus and an honest key-provider stub.

use tauri::Manager;

use crate::security::key_provider::{EnrolledKey, KeyError, KeyMaterial, KeyProvider, KeyPurpose};

/// Focuses the existing main window when a second instance launches.
pub fn focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Placeholder Windows Hello provider. Windows Hello verification of the protected key operation
/// itself has not been reviewed yet, so this provider refuses to enroll or release any key.
/// It must be replaced by a verified provider before any vault feature ships (v0.5).
pub struct UnverifiedHelloProvider;

impl KeyProvider for UnverifiedHelloProvider {
    fn name(&self) -> &'static str {
        "windows-hello-unverified"
    }

    fn enroll(&self, _purpose: KeyPurpose) -> Result<EnrolledKey, KeyError> {
        Err(KeyError::UnverifiedProvider)
    }

    fn unwrap(&self, _key_id: &str) -> Result<KeyMaterial, KeyError> {
        Err(KeyError::UnverifiedProvider)
    }

    fn revoke(&self, _key_id: &str) -> Result<(), KeyError> {
        Ok(())
    }
}
