//! The app's error type and its JSON shape across the Tauri boundary (`{ kind, message, field? }`).

use serde::{Deserialize, Serialize, Serializer};
use ts_rs::TS;

use burrow_core::bus::BusError;
use burrow_core::error::ErrorClass;
use burrow_core::keybindings::KeyError;

use crate::secrets::SecretError;
use crate::store::json_file::SaveError;

pub type AppResult<T> = Result<T, AppError>;

/// Every error that crosses the Tauri boundary. Serialized as `{ kind, message, field? }` so the UI can
/// branch on `kind`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AppError {
    #[error("File error: {0}")]
    Io(String),
    #[error("{0}")]
    InvalidInput(String),
    /// Invalid input in one form field; `field` is its path (`connection.site`).
    #[error("`{field}`: {message}")]
    InvalidField { field: String, message: String },
    #[error("{0}")]
    NotFound(String),
    /// Needs a Jira connection that isn't set up yet.
    #[error("{0}")]
    NotConnected(String),
    /// The database failed or is from a newer Taskboard.
    #[error("Database error: {0}")]
    Db(String),
    /// Jira refused the credentials (401 or 403).
    #[error("{0}")]
    Auth(String),
    /// Jira can't be reached.
    #[error("{0}")]
    Offline(String),
    /// Jira rejected a JQL query; one message per problem, as Jira words them.
    #[error("Invalid JQL: {}", .0.join("; "))]
    InvalidJql(Vec<String>),
    /// A bug or a broken invariant; the message is for the log and a bug report.
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            AppError::Io(_) => ErrorKind::Io,
            AppError::InvalidInput(_) | AppError::InvalidField { .. } => ErrorKind::InvalidInput,
            AppError::NotFound(_) => ErrorKind::NotFound,
            AppError::NotConnected(_) => ErrorKind::NotConnected,
            AppError::Db(_) => ErrorKind::Db,
            AppError::Auth(_) => ErrorKind::Auth,
            AppError::Offline(_) => ErrorKind::Offline,
            AppError::InvalidJql(_) => ErrorKind::InvalidJql,
            AppError::Internal(_) => ErrorKind::Internal,
        }
    }

    pub fn field(&self) -> Option<FieldJson<'_>> {
        match self {
            AppError::InvalidField { field, message } => Some(FieldJson {
                path: field,
                message,
            }),
            _ => None,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        ErrorJson {
            kind: self.kind(),
            message: self.to_string(),
            field: self.field(),
        }
        .serialize(serializer)
    }
}

/// The JSON shape of an `AppError`.
#[derive(Serialize, TS)]
#[ts(export, export_to = "src/api/types.gen.ts", rename = "AppError")]
struct ErrorJson<'a> {
    kind: ErrorKind,
    message: String,
    /// The form field the error is about (`InvalidField` only).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    field: Option<FieldJson<'a>>,
}

/// `message` is the error's message without the `` `path`: `` prefix.
#[derive(Serialize, TS, Debug, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts", rename = "AppErrorField")]
pub struct FieldJson<'a> {
    pub path: &'a str,
    pub message: &'a str,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Io,
    InvalidInput,
    NotFound,
    NotConnected,
    Db,
    Auth,
    Offline,
    InvalidJql,
    Internal,
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}

/// Burrow's error classes in Taskboard's kinds; what can't be done now (a disabled command) is invalid input.
fn from_burrow(class: ErrorClass, message: String) -> AppError {
    match class {
        ErrorClass::Io => AppError::Io(message),
        ErrorClass::InvalidInput | ErrorClass::Unavailable => AppError::InvalidInput(message),
        ErrorClass::NotFound => AppError::NotFound(message),
        ErrorClass::Internal => AppError::Internal(message),
    }
}

burrow_core::from_burrow_errors!(AppError, from_burrow; SaveError, BusError, KeyError);

/// Internal, not Burrow's `Unavailable`: the delta sync retries without the changelog on an internal error,
/// and an inline image answers 500.
impl From<SecretError> for AppError {
    fn from(e: SecretError) -> Self {
        let reason = match &e {
            SecretError::Keychain(message) => message.clone(),
            SecretError::NotText => e.to_string(),
        };
        AppError::Internal(format!("The Keychain failed: {reason}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::InvalidInput(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_kind_and_message() {
        assert_eq!(
            serde_json::to_value(AppError::NotFound("Issue NW-3".into())).unwrap(),
            json!({ "kind": "not_found", "message": "Issue NW-3" })
        );
    }

    #[test]
    fn invalid_field_serializes_its_path_and_message_without_prefix() {
        let err = AppError::InvalidField {
            field: "connection.site".into(),
            message: "must be a host name".into(),
        };
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({
                "kind": "invalid_input",
                "message": "`connection.site`: must be a host name",
                "field": { "path": "connection.site", "message": "must be a host name" }
            })
        );
    }

    #[test]
    fn field_is_absent_for_other_errors() {
        assert_eq!(
            serde_json::to_value(AppError::Internal("broken".into())).unwrap(),
            json!({ "kind": "internal", "message": "broken" })
        );
    }

    #[test]
    fn every_variant_has_its_kind() {
        let cases = [
            (AppError::Io(String::new()), ErrorKind::Io),
            (
                AppError::InvalidInput(String::new()),
                ErrorKind::InvalidInput,
            ),
            (
                AppError::InvalidField {
                    field: "a".into(),
                    message: "b".into(),
                },
                ErrorKind::InvalidInput,
            ),
            (AppError::NotFound(String::new()), ErrorKind::NotFound),
            (
                AppError::NotConnected(String::new()),
                ErrorKind::NotConnected,
            ),
            (AppError::Db(String::new()), ErrorKind::Db),
            (AppError::Auth(String::new()), ErrorKind::Auth),
            (AppError::Offline(String::new()), ErrorKind::Offline),
            (AppError::InvalidJql(Vec::new()), ErrorKind::InvalidJql),
            (AppError::Internal(String::new()), ErrorKind::Internal),
        ];
        for (err, kind) in cases {
            assert_eq!(err.kind(), kind, "{err:?}");
        }
    }

    #[test]
    fn not_connected_errors_serialize_with_the_snake_case_kind() {
        assert_eq!(
            serde_json::to_value(AppError::NotConnected("Connect to Jira first".into())).unwrap(),
            json!({ "kind": "not_connected", "message": "Connect to Jira first" })
        );
    }

    #[test]
    fn db_errors_serialize_with_the_db_kind() {
        assert_eq!(
            serde_json::to_value(AppError::Db("disk full".into())).unwrap(),
            json!({ "kind": "db", "message": "Database error: disk full" })
        );
    }

    #[test]
    fn auth_and_offline_errors_serialize_with_their_kinds() {
        assert_eq!(
            serde_json::to_value(AppError::Auth("Jira refused the token".into())).unwrap(),
            json!({ "kind": "auth", "message": "Jira refused the token" })
        );
        assert_eq!(
            serde_json::to_value(AppError::Offline("Jira can't be reached".into())).unwrap(),
            json!({ "kind": "offline", "message": "Jira can't be reached" })
        );
    }

    #[test]
    fn invalid_jql_joins_jiras_messages_after_a_prefix() {
        assert_eq!(
            serde_json::to_value(AppError::InvalidJql(vec![
                "Field 'foo' does not exist".into(),
                "Unexpected end of query".into(),
            ]))
            .unwrap(),
            json!({
                "kind": "invalid_jql",
                "message": "Invalid JQL: Field 'foo' does not exist; Unexpected end of query"
            })
        );
    }

    #[test]
    fn io_errors_convert_to_io_with_a_file_error_message() {
        let err = AppError::from(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        ));
        assert_eq!(err, AppError::Io("denied".into()));
        assert_eq!(err.to_string(), "File error: denied");
    }

    #[test]
    fn an_unreadable_save_target_converts_to_an_io_error_naming_the_path() {
        let err = AppError::from(SaveError::Unreadable("/tmp/demo/settings.json".into()));
        assert_eq!(err.kind(), ErrorKind::Io);
        assert_eq!(
            err.to_string(),
            "File error: /tmp/demo/settings.json could not be read or moved aside, so it is not overwritten"
        );
    }

    #[test]
    fn a_save_io_error_converts_like_a_plain_io_error() {
        let err = AppError::from(SaveError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        )));
        assert_eq!(err, AppError::Io("denied".into()));
        assert_eq!(err.to_string(), "File error: denied");
    }

    #[test]
    fn bus_refusals_convert_to_their_kinds_with_the_bus_message() {
        for (refusal, kind, message) in [
            (
                BusError::Unknown("demo:x".into()),
                ErrorKind::NotFound,
                "Unknown command “demo:x”.",
            ),
            (
                BusError::Disabled("demo:x".into()),
                ErrorKind::InvalidInput,
                "“demo:x” isn't available right now.",
            ),
        ] {
            let err = AppError::from(refusal.clone());
            assert_eq!(err.kind(), kind, "{refusal:?}");
            assert_eq!(err.to_string(), message, "{refusal:?}");
        }
    }

    #[test]
    fn unusable_key_bindings_convert_to_invalid_input() {
        for error in [KeyError::InvalidBinding("x".into()), KeyError::NoCommand] {
            let err = AppError::from(error);
            assert_eq!(err.kind(), ErrorKind::InvalidInput);
        }
    }

    #[test]
    fn a_key_binding_save_failure_converts_like_a_plain_save_error() {
        let err = AppError::from(KeyError::Save(SaveError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "denied",
        ))));
        assert_eq!(err.kind(), ErrorKind::Io);
        assert_eq!(err.to_string(), "File error: denied");
    }

    #[test]
    fn the_question_mark_converts_a_bus_refusal_into_an_app_error() {
        fn run() -> AppResult<()> {
            Err(BusError::Unknown("demo:x".into()))?;
            Ok(())
        }
        assert_eq!(run().unwrap_err().kind(), ErrorKind::NotFound);
    }

    #[test]
    fn secret_errors_are_internal_keychain_failures() {
        for (error, message) in [
            (
                SecretError::Keychain("The Keychain is locked".into()),
                "The Keychain failed: The Keychain is locked",
            ),
            (
                SecretError::NotText,
                "The Keychain failed: The stored secret is not text",
            ),
        ] {
            let err = AppError::from(error);
            assert_eq!(err, AppError::Internal(message.into()), "{message}");
            assert_eq!(err.kind(), ErrorKind::Internal, "{message}");
        }
    }

    #[test]
    fn json_errors_convert_to_invalid_input() {
        let parse_error = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        let message = parse_error.to_string();
        let err = AppError::from(parse_error);
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(err.to_string(), message);
    }
}
