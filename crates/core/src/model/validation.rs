use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

use crate::model::said::Said;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ValidationSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, TS)]
#[ts(as = "Sent")]
pub struct ValidationError {
    pub severity: ValidationSeverity,
    pub field: String,
    pub message: Said,
}

/// How it leaves Rust: `message` is the English text, as it always was.
#[derive(Serialize, Deserialize, TS)]
#[ts(export, rename = "ValidationError")]
struct Sent {
    severity: ValidationSeverity,
    field: String,
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    said: Option<Said>,
}

impl Serialize for ValidationError {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        Sent::from(self.clone()).serialize(to)
    }
}

impl<'de> Deserialize<'de> for ValidationError {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Sent::deserialize(from).map(Self::from)
    }
}

impl From<ValidationError> for Sent {
    fn from(e: ValidationError) -> Self {
        Sent {
            severity: e.severity,
            field: e.field,
            message: e.message.to_string(),
            said: Some(e.message).filter(|m| !m.template().is_empty()),
        }
    }
}

impl From<Sent> for ValidationError {
    fn from(e: Sent) -> Self {
        ValidationError {
            severity: e.severity,
            field: e.field,
            message: e.said.unwrap_or_else(|| Said::untranslated(e.message)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::say;
    use serde_json::json;

    #[test]
    fn the_english_text_stays_where_it_was() {
        let error = |message| ValidationError {
            severity: ValidationSeverity::Error,
            field: "gear".to_string(),
            message,
        };
        let sent = serde_json::to_value(error(say!("{n} things", n = 2))).unwrap();
        assert_eq!(sent["message"], "2 things");
        assert_eq!(sent["said"]["args"], json!({"n": 2}));
        let old = json!({"severity": "Error", "field": "gear", "message": "As it was"});
        let read: ValidationError = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(read.message, "As it was");
        assert_eq!(serde_json::to_value(read).unwrap(), old);
    }
}
