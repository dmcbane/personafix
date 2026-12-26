//! Keys and the codes of invitations: a place to find them by, and 256 random bits. The server
//! only keeps a hash of those.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const ID: usize = 8;
const SECRET: usize = 32;

/// Never shown by `{:?}`, so that it can't get into messages.
#[derive(Clone, PartialEq, Eq)]
pub struct Token([u8; ID + SECRET]);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(…)")
    }
}

impl Token {
    pub fn new() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; ID + SECRET];
        getrandom::fill(&mut bytes)?;
        Ok(Token(bytes))
    }

    /// The text that is sent and kept.
    pub fn reveal(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    pub fn read(text: &str) -> Option<Self> {
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        Some(Token(bytes.try_into().ok()?))
    }

    /// Which one it is, which is no secret.
    pub fn id(&self) -> String {
        self.0[..ID].iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0).into()
    }

    /// Takes as long for any wrong one.
    pub fn is(&self, hash: &[u8]) -> bool {
        self.hash().ct_eq(hash).into()
    }
}

/// 256 random bits that are no secret, in hexadecimal.
pub fn random_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_random_and_read_again() {
        let (one, two) = (Token::new().unwrap(), Token::new().unwrap());
        assert_ne!(one, two);
        assert_eq!(Token::read(&one.reveal()), Some(one.clone()));
        assert!(one.is(&one.hash()) && !one.is(&two.hash()) && !one.is(&[]));
        assert_eq!(one.id().len(), 16);
        for bad in [
            "",
            "a",
            "ä",
            &one.reveal()[1..],
            &format!("{}A", one.reveal()),
        ] {
            assert!(Token::read(bad).is_none(), "{bad}");
        }
        assert!(!format!("{one:?}").contains(&one.reveal()));
    }
}
