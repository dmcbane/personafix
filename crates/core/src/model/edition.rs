use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Edition {
    SR4,
    SR5,
    SR6,
}

impl std::fmt::Display for Edition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Edition::SR4 => write!(f, "SR4"),
            Edition::SR5 => write!(f, "SR5"),
            Edition::SR6 => write!(f, "SR6"),
        }
    }
}

/// The text was not a known edition code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownEdition(pub String);

impl std::fmt::Display for UnknownEdition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Unknown edition: {}", self.0)
    }
}

impl std::error::Error for UnknownEdition {}

impl std::str::FromStr for Edition {
    type Err = UnknownEdition;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "SR4" => Ok(Edition::SR4),
            "SR5" => Ok(Edition::SR5),
            "SR6" => Ok(Edition::SR6),
            other => Err(UnknownEdition(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editions_round_trip_and_unknown_is_an_error() {
        for e in [Edition::SR4, Edition::SR5, Edition::SR6] {
            assert_eq!(e.to_string().parse::<Edition>(), Ok(e));
        }
        assert!("SR3".parse::<Edition>().is_err());
    }
}
