use personafix_core::model::said::Said;
use serde::Serialize;

/// Application error type for IPC command results.
/// Must implement Serialize for Tauri to return it to the frontend.
#[derive(Debug, Serialize)]
pub struct AppError {
    pub kind: String,
    /// In English.
    pub message: String,
    /// With its parts, for the frontend to translate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<Box<Said>>,
}

/// What an error says: a text, or one that can be translated.
pub struct Told(String, Option<Box<Said>>);

impl From<String> for Told {
    fn from(text: String) -> Self {
        Told(text, None)
    }
}

impl From<&str> for Told {
    fn from(text: &str) -> Self {
        Told(text.to_string(), None)
    }
}

impl From<Said> for Told {
    fn from(said: Said) -> Self {
        Told(said.to_string(), Some(Box::new(said)))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        AppError {
            said: None,
            kind: "database".to_string(),
            message: err.to_string(),
        }
    }
}

impl From<sqlx::migrate::MigrateError> for AppError {
    fn from(err: sqlx::migrate::MigrateError) -> Self {
        AppError {
            said: None,
            kind: "migration".to_string(),
            message: err.to_string(),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError {
            said: None,
            kind: "serialization".to_string(),
            message: err.to_string(),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError {
            said: None,
            kind: "io".to_string(),
            message: err.to_string(),
        }
    }
}

impl AppError {
    pub fn not_found(entity: &str, id: &str) -> Self {
        AppError {
            said: None,
            kind: "not_found".to_string(),
            message: format!("{entity} with id '{id}' not found"),
        }
    }

    /// `AppError::validation(say!("…"))` can be translated.
    pub fn validation(message: impl Into<Told>) -> Self {
        let Told(message, said) = message.into();
        AppError {
            kind: "validation".to_string(),
            message,
            said,
        }
    }
}

impl From<personafix_data::DataError> for AppError {
    fn from(e: personafix_data::DataError) -> Self {
        AppError {
            said: None,
            kind: "game_data".to_string(),
            message: e.to_string(),
        }
    }
}
