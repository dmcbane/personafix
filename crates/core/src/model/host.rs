//! A host of the Matrix, or a node in SR4, and the IC in it. The rules are in `src/host.ts` of the app.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// SR4A p. 238, SR5 p. 246-248, SR6 core p. 185-187.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Host {
    /// The marks that it has on somebody in SR5 are kept under this name.
    pub name: String,
    /// Not in SR4.
    pub rating: u32,
    pub attack: u32,
    pub sleaze: u32,
    pub data_processing: u32,
    pub firewall: u32,
    /// These two and what follows only in SR4.
    pub response: u32,
    pub system: u32,
    /// "", "general" or "restricted".
    pub alert: String,
    /// Hits so far for cutting the connection, and for restarting.
    pub cutting: u32,
    pub restarting: u32,
    /// The turn in which it last launched IC: once in each.
    pub launched: u32,
    /// Characters of the campaign that are in it.
    pub inside: Vec<String>,
}

/// What a fighter that is IC does. Its Initiative and its boxes follow from the host.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Ic {
    /// Its name in the game data, or one that the game master made up.
    pub kind: String,
    /// What the target rolls: "INT Firewall". "": it attacks nobody.
    pub defense: String,
    /// The attribute of the host that limits its attack in SR5.
    pub limit: String,
    pub effect: String,
    pub source: String,
    pub page: String,
    /// SR4: its own, not that of the host.
    pub rating: u32,
    /// SR4: the program that it attacks with, and the rating of that.
    pub program: String,
    pub program_rating: u32,
}

/// A kind of IC in the game data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IcKind {
    pub name: String,
    pub defense: String,
    pub limit: String,
    pub effect: String,
    pub source: String,
    pub page: String,
}
