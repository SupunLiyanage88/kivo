# 0001 — Windows key release and vault authorization (v0.1 feasibility record)

Status: open / provider not yet verified. Vault UI is not shipped in v0.1.

## Context

Kivo's vault (v0.5) needs a key release operation that enforces user verification on the
protected operation itself. A consent dialog followed by ordinary DPAPI encryption does not
meet that requirement, because any code running as the signed-in user can later call
`CryptUnprotectData` without another verification step.

## Options considered

1. **Windows Hello via `KeyCredentialManager` / `UserConsentVerifier` + DPAPI-wrapped key.**
   The signature/request API (`KeyCredential.RequestSignAsync`) can bind key use to a Hello
   gesture. This must be verified on target hardware and OS builds before it is trusted.
2. **Windows Hello via Win32 `Windows.Security.Credentials.UI` consent + DPAPI.** Rejected as a
   primary vault mechanism: consent is not enforced on key use.
3. **Passphrase mode (Argon2id-wrapped data key) with an independent recovery secret.**
   Available without hardware; proposed as the reviewed fallback and for clean-profile recovery.

## Current implementation (v0.1)

- `security/key_provider.rs` defines `KeyProvider` (`enroll`, `unwrap`, `revoke`) and
  `KeyManager`. `KeyManager::unlock_primary` never falls back automatically on denied,
  cancelled, unverified or failed attempts. A fallback provider is only used through
  `unlock_with_fallback_explicit`, which is reserved for a separate user action.
- `platform/windows/mod.rs` ships `UnverifiedHelloProvider`, which returns
  `UnverifiedProvider` for every enroll/unwrap request and releases no key material.
- `TestKeyProvider` is a fake for tests only and is never wired to a production command.
- Contract test: `src-tauri/tests/v0_1.rs::denied_never_unwraps` (passes).

## Environment observed

- Windows build: see `docs/evidence/v0.1.md` (OS build and WebView2 recorded there).
- No Windows Hello hardware prompt was executed during development. No disposable Windows
  profile Hello/PIN/credential-reset spike was run in this environment; this is an open
  external gate for v0.5.

## Required evidence before v0.5 ships

- Packaged-build spike documenting the actual API, OS build, user-verification enforcement,
  PIN, hardware, cancellation and credential reset behavior.
- Decision recorded here with measured results. Until then Hello stays disabled in the vault
  UI with an explanation, and only a reviewed passphrase mode may be offered for testing.
