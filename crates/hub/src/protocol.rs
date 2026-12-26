//! What the app and the server say to each other: JSON over HTTPS, below `/v1`. Unknown fields are
//! refused, and none is flattened, as serde would keep all of what it doesn't know in memory.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};

use crate::token::Token;

/// The most that a character may be, as it is sent.
pub const MOST_BYTES: usize = 12 << 20;
/// The same with what is around it, where quotes take two letters.
pub const MOST_BODY: usize = 2 * MOST_BYTES + (64 << 10);
/// Of a name, in letters.
pub const MOST_NAME: usize = 100;

const START: &str = "personafix-hub:";
const VERSION: u32 = 1;

/// Why the app believes that it speaks with the right server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// It has the certificate with this SHA-256, in hexadecimal.
    Certificate(String),
    /// Its certificate is from somebody this computer trusts, as for any website.
    Roots,
}

/// What the game master gives to a player, as one line of text.
#[derive(Debug, Clone, PartialEq)]
pub struct Invitation {
    /// "example.org:8645"
    pub address: String,
    pub trust: Trust,
    pub code: Token,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    v: u32,
    address: String,
    trust: Trust,
    code: String,
}

/// Why a text is no invitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotInvited {
    Unreadable,
    /// It is for a newer app.
    Newer,
}

/// Host and port, always spelled in the same way. The host is without the brackets of IPv6.
pub fn split_address(address: &str) -> Option<(String, u16)> {
    let (host, port) = address.rsplit_once(':')?;
    let port = Some(port).filter(|p| p.bytes().all(|b| b.is_ascii_digit()))?;
    let port = port.parse().ok().filter(|p| *p > 0)?;
    if let Some(rest) = host.strip_prefix('[') {
        let ip: std::net::Ipv6Addr = rest.strip_suffix(']')?.parse().ok()?;
        return Some((ip.to_string(), port));
    }
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    let part = |part: &str| {
        let fine = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
        !part.is_empty() && part.bytes().all(fine)
    };
    (host.len() <= 253 && host.split('.').all(part)).then_some((host, port))
}

/// The same address in the one spelling that is kept and compared.
pub fn canonical(address: &str) -> Option<String> {
    let (host, port) = split_address(address)?;
    Some(match host.contains(':') {
        true => format!("[{host}]:{port}"),
        false => format!("{host}:{port}"),
    })
}

impl Invitation {
    /// The line. It is a secret until it is used.
    pub fn reveal(&self) -> String {
        let written = serde_json::json!(Written {
            v: VERSION,
            address: self.address.clone(),
            trust: self.trust.clone(),
            code: self.code.reveal(),
        });
        format!("{START}{}", URL_SAFE_NO_PAD.encode(written.to_string()))
    }

    pub fn read(text: &str) -> Result<Self, NotInvited> {
        use NotInvited::*;
        // Mail programs break long lines.
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let inside = text.strip_prefix(START).ok_or(Unreadable)?;
        if inside.len() > 2000 {
            return Err(Unreadable);
        }
        let inside = URL_SAFE_NO_PAD.decode(inside).map_err(|_| Unreadable)?;
        #[derive(Deserialize)]
        struct Version {
            v: u32,
        }
        let version: Version = serde_json::from_slice(&inside).map_err(|_| Unreadable)?;
        if version.v > VERSION {
            return Err(Newer);
        }
        let written: Written = serde_json::from_slice(&inside).map_err(|_| Unreadable)?;
        let trust = match written.trust {
            Trust::Certificate(print) => {
                let fine = print.len() == 64 && print.chars().all(|c| c.is_ascii_hexdigit());
                Trust::Certificate(fine.then(|| print.to_lowercase()).ok_or(Unreadable)?)
            }
            Trust::Roots => Trust::Roots,
        };
        Ok(Invitation {
            address: canonical(&written.address).ok_or(Unreadable)?,
            trust,
            code: Token::read(&written.code).ok_or(Unreadable)?,
        })
    }
}

/// Whether it can be the name of a person or character: one line, with nothing that hides or
/// turns around what is beside it.
pub fn is_name(text: &str) -> bool {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}')
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
            || matches!(c, '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
            || matches!(c, '\u{e000}'..='\u{f8ff}')
    };
    !text.trim().is_empty() && text.chars().count() <= MOST_NAME && !text.contains(odd)
}

/// Whether it can be the id of a character: 256 random bits that its owner's app has chosen, in
/// hexadecimal.
pub fn is_character_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// -- What is asked --

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub code: String,
    /// How the others know the player. An invitation for a member keeps the name there is.
    pub name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invite {
    /// A member who lost the key or has another computer. None: somebody new.
    pub member: Option<String>,
}

/// A character for the hub. Nothing else about it is told to the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upload {
    pub name: String,
    pub edition: String,
    /// Of the content.
    pub format: u32,
    /// The server doesn't look into it.
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Put {
    /// Higher than those of all uploads and sharing of this character before.
    pub revision: i64,
    /// Whether the group can see it, as the player was told before sending. False for a new one.
    pub shared: bool,
    pub upload: Upload,
}

/// Whether the group can see a character.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sharing {
    pub shared: bool,
    /// As in `Put`.
    pub revision: i64,
}

// -- What is answered --

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Joined {
    pub key: String,
    pub me: Me,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Me {
    pub id: String,
    pub name: String,
    pub game_master: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub game_master: bool,
    /// How many characters would be deleted with the member.
    pub characters: u32,
    pub keys: Vec<Key>,
}

/// One computer of a member.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub id: String,
    /// All times are seconds since 1970.
    pub created: i64,
    /// To the hour.
    pub used: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invited {
    /// The line for the player.
    pub invitation: String,
    pub open: OpenInvitation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenInvitation {
    pub id: String,
    /// None: for somebody new.
    pub member: Option<String>,
    pub created: i64,
    pub expires: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub id: String,
    pub owner: String,
    pub owner_name: String,
    pub mine: bool,
    pub name: String,
    pub edition: String,
    pub format: u32,
    pub shared: bool,
    pub created: i64,
    pub updated: i64,
    pub bytes: u64,
    /// Of the last change. None: it is somebody else's.
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    pub about: Listed,
    pub content: String,
}

/// What went wrong. The app has the words for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// The request can't be understood.
    Odd,
    /// No such key, or no longer.
    NoKey,
    /// It was the key of a member who has left or was removed, with all characters.
    NoMember,
    /// Never there, used, taken back or too old.
    NoInvitation,
    /// It isn't there, or the one who asks may not know that it is.
    NotThere,
    /// It can be seen, but not changed.
    NotYours,
    /// The upload or sharing comes late: there was a newer one.
    Older,
    /// The group can see what the player thought it can't, or the other way round. Nothing is
    /// stored.
    SharedChanged,
    /// Its owner has deleted it. It never comes back under the same id.
    Deleted,
    OnlyGameMaster,
    TooOften,
    TooLarge,
    TooManyCharacters,
    TooManyMembers,
    TooManyInvitations,
    /// The server couldn't do it. Its own window says why.
    Failed,
    /// From a newer server.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Problem {
    pub code: Code,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invitation() -> Invitation {
        Invitation {
            address: "example.org:8645".to_string(),
            trust: Trust::Certificate("ab".repeat(32)),
            code: Token::new().unwrap(),
        }
    }

    #[test]
    fn an_invitation_is_one_line() {
        let one = invitation();
        let line = one.reveal();
        assert!(!line.contains(char::is_whitespace) && line.len() < 400);
        assert_eq!(Invitation::read(&line), Ok(one));
        let broken = format!(" {}\n{} ", &line[..80], &line[80..]);
        assert!(Invitation::read(&broken).is_ok());
    }

    #[test]
    fn odd_invitations_are_refused() {
        let with = |change: &dyn Fn(&mut serde_json::Value)| {
            let line = invitation().reveal();
            let inside = URL_SAFE_NO_PAD.decode(&line[START.len()..]).unwrap();
            let mut inside = serde_json::from_slice(&inside).unwrap();
            change(&mut inside);
            Invitation::read(&format!(
                "{START}{}",
                URL_SAFE_NO_PAD.encode(inside.to_string())
            ))
        };
        assert!(with(&|_| {}).is_ok());
        assert_eq!(with(&|i| i["v"] = 2.into()), Err(NotInvited::Newer));
        let odd = Err(NotInvited::Unreadable);
        assert_eq!(with(&|i| i["address"] = "a/b:1".into()), odd);
        assert_eq!(with(&|i| i["address"] = "a".into()), odd);
        assert_eq!(with(&|i| i["trust"]["certificate"] = "ab".into()), odd);
        assert_eq!(with(&|i| i["code"] = "ab".into()), odd);
        for text in ["", "hello", START, "https://example.org"] {
            assert_eq!(Invitation::read(text), odd);
        }
    }

    #[test]
    fn addresses_have_a_host_and_a_port() {
        assert_eq!(split_address("a.b:80"), Some(("a.b".to_string(), 80)));
        assert_eq!(split_address("[::1]:80"), Some(("::1".to_string(), 80)));
        for bad in [
            "a", "a:", "a:0", ":80", "a b:80", "::1:80", "[a]:80", "u@h:80",
        ] {
            assert_eq!(split_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_address_has_one_spelling() {
        let read = |address: &str, print: String| {
            let line = Invitation {
                address: address.to_string(),
                trust: Trust::Certificate(print),
                code: Token::new().unwrap(),
            };
            Invitation::read(&line.reveal()).unwrap()
        };
        for (odd, plain) in [
            ("HUB.Example.:0443", "hub.example:443"),
            ("[2001:DB8:0:0::1]:8645", "[2001:db8::1]:8645"),
            ("[::ffff:7f00:1]:80", "[::ffff:127.0.0.1]:80"),
        ] {
            let one = read(odd, "AB".repeat(32));
            assert_eq!(one.address, plain);
            assert_eq!(one.trust, Trust::Certificate("ab".repeat(32)));
        }
        for bad in ["a:+443", "a: 443", ".:80", "a..:80"] {
            assert!(canonical(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn names_are_one_plain_line() {
        for odd in [
            '\u{ad}',
            '\u{61c}',
            '\u{180e}',
            '\u{fff9}',
            '\u{e0041}',
            '\u{202e}',
        ] {
            assert!(!is_name(&format!("a{odd}b")), "{odd:?}");
        }
        assert!(is_name("Zoë \"X\" <b>"));
        for bad in ["", "  ", "a\nb", "a\u{202e}b", &"a".repeat(101)] {
            assert!(!is_name(bad), "{bad:?}");
        }
    }
}
