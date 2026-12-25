//! Reads SR4 character files (`.chum`): XML, usually UTF-16 with a byte-order mark.

use std::path::Path;

use personafix_data::catalog::xml_to_json;
use serde_json::Value;

use crate::error::{ImportError, ImportResult};

pub fn decode(bytes: &[u8]) -> ImportResult<String> {
    let (encoding, bom_len) =
        encoding_rs::Encoding::for_bom(bytes).unwrap_or((encoding_rs::UTF_8, 0));
    encoding
        .decode_without_bom_handling_and_without_replacement(&bytes[bom_len..])
        .map(|text| text.into_owned())
        .ok_or_else(|| ImportError::Invalid(format!("the file isn't valid {}", encoding.name())))
}

/// The content of the file's root element.
pub fn parse_file(path: &Path) -> ImportResult<Value> {
    Ok(xml_to_json(&decode(&std::fs::read(path)?)?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_utf8_and_utf16() {
        assert_eq!(decode("Zoë".as_bytes()).unwrap(), "Zoë");
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend("Zoë".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&utf16).unwrap(), "Zoë");
    }

    #[test]
    fn broken_text_is_an_error() {
        assert!(decode(&[b'a', 0xFF, b'b']).is_err());
    }
}
