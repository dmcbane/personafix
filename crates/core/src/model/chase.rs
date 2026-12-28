//! A chase of vehicles, as part of a fight. The rules are in `src/chase.ts` of the app.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// SR4A p. 169-171, SR5 p. 201-205.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Chase {
    pub turn: u32,
    /// SR4: of all, from 0 (Short) to 3 (Extreme).
    pub range: u32,
    /// SR5: the environment is one of speed, not of handling.
    pub fast: bool,
    /// What the terrain adds to thresholds.
    pub terrain: u32,
    pub cars: Vec<Car>,
    pub tests: Vec<ChaseTest>,
}

/// A vehicle that takes part.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Car {
    pub id: String,
    pub name: String,
    /// Hunted by the others.
    pub flees: bool,
    /// A character of the campaign, with a vehicle of their own. "": typed by the game master.
    pub driver: String,
    pub vehicle: String,
    /// With which test they drive it.
    pub way: String,
    /// SR5: the rating of the control rig of someone who is jumped in.
    pub rig: u32,
    /// Of a Vehicle Test, with Handling in SR4.
    pub dice: u32,
    pub handling: i32,
    pub speed: u32,
    pub accel: u32,
    pub body: u32,
    /// SR5: how far a pursuer is behind.
    pub range: u32,
    /// SR4: dice from the last turn's maneuver, and from this one's.
    pub bonus: u32,
    pub earned: u32,
    /// SR4: turns in a row in which it could break off, and whether it tried in this one.
    pub broke: u32,
    pub tried: bool,
    /// The driver's one action of this turn is spent.
    pub drove: bool,
    /// The turn in which control was lost. 0: it wasn't.
    pub loose: u32,
    /// "", "escaped", "lost" or "crashed".
    pub gone: String,
}

/// A test that somebody still has to make because of what another one did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ChaseTest {
    pub car: String,
    /// "crash", "sight" or "follow".
    pub kind: String,
    pub threshold: u32,
    pub dice: i32,
}
