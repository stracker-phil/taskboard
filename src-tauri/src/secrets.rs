//! Secrets through Burrow's `secrets`: the Jira token in the login Keychain, under the account of the
//! connection's email. Never in files, logs or the webview: no command returns a secret.

pub use burrow_core::secrets::{
    Keychain, MemorySecrets, Remembered, Secret, SecretError, SecretStore,
};

/// Earlier versions saved the token under this service, so it never changes. Release builds only (ADR 0021).
const RELEASE_SERVICE: &str = "Taskboard";

pub fn release_keychain() -> Keychain {
    Keychain::new(RELEASE_SERVICE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_release_keychain_keeps_the_service_earlier_versions_saved_under() {
        assert_eq!(
            format!("{:?}", release_keychain()),
            r#"Keychain { service: "Taskboard" }"#
        );
    }
}
