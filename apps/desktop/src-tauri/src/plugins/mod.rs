//! Plugins: folders with sheets, custom data and a WebAssembly module, written by others. Nothing
//! in them is trusted. What authors need to know is in `docs/plugins.md`.

pub mod answer;
pub mod changes;
pub mod drafted;
pub mod folder;
pub mod manifest;
pub mod package;
pub mod run;

/// The version of what a module is given and answers with.
pub const INTERFACE: u32 = 1;

/// Whether a text has characters that can't be seen, or that turn others around.
pub fn odd(text: &str) -> bool {
    text.chars().any(|c| {
        (c.is_control() && !matches!(c, '\n' | '\t'))
            || matches!(c,
                '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}' | '\u{200E}' | '\u{200F}'
                | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}' | '\u{E0000}'..='\u{E007F}')
    })
}

/// One line of at most so many letters.
pub fn is_line(text: &str, most: usize) -> bool {
    !odd(text) && !text.contains(['\n', '\t']) && text.chars().count() <= most
}
