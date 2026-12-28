//! SR6: the Matrix, technomancers and what rigs do there. Page numbers are those of the core
//! rulebook.

pub mod actions;
pub mod data;
pub mod devices;
pub mod emerged;
pub mod learning;
pub mod rigging;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use self::actions::{ActionFacts, Sr6Action, Sr6MatrixDefense, Sr6MatrixMode, Surfer};
use self::data::{AutosoftFacts, MatrixEffect};
use self::devices::{Sr6Device, Sr6Persona};
use self::emerged::Sr6Resonance;
use super::pools::SkillFacts;
use crate::model::{character::ComputedCharacter, items::find};

/// What the game data has for the Matrix.
#[derive(Debug, Default)]
pub struct Facts {
    pub actions: Vec<ActionFacts>,
    /// What programs do, by name.
    pub programs: Vec<(String, MatrixEffect)>,
    /// The same for autosofts.
    pub autosofts: Vec<(String, AutosoftFacts)>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Sr6Matrix {
    /// None: nothing to go into the Matrix with.
    pub persona: Option<Sr6Persona>,
    pub devices: Vec<Sr6Device>,
    pub modes: Vec<Sr6MatrixMode>,
    pub actions: Vec<Sr6Action>,
    pub defenses: Vec<Sr6MatrixDefense>,
    /// Edge actions of the Matrix can be used (p. 175).
    pub edge_actions: bool,
    /// None: no technomancer.
    pub resonance: Option<Sr6Resonance>,
}

/// Fills in what needs the pools.
pub fn connect(c: &mut ComputedCharacter, skills: &[SkillFacts], facts: &Facts) {
    let mut notes = vec![];
    let mut setup = devices::of(
        &c.base.items,
        &c.base.qualities,
        &c.condition.sr6_matrix,
        &mut notes,
    );
    // A living persona is used unless the player chose a device.
    let chosen = |d: &Sr6Device| find(&c.base.items, &d.id).is_some_and(|i| i.active);
    let living = !setup.devices.iter().any(|d| d.used && chosen(d));
    let emerged = emerged::of(c, skills, living, facts, &mut notes);
    let resonance = emerged.map(|(resonance, mut own)| {
        // A rig in the head or an echo works with either persona.
        if own.gives.contains(rigging::RIG) || setup.gives.contains(rigging::RIG) {
            own.gives.insert(rigging::RIG.to_string());
            setup.gives.insert(rigging::RIG.to_string());
        }
        if living {
            setup.devices.iter_mut().for_each(|d| d.used = false);
            let devices = std::mem::take(&mut setup.devices);
            let network = std::mem::take(&mut setup.network);
            if let Some(persona) = &mut own.persona {
                persona.noise_reduction += network.iter().map(|(_, e)| e.noise).sum::<i32>();
            }
            own.effects.extend(network);
            setup = devices::Setup { devices, ..own };
        }
        resonance
    });
    let sprite = emerged::sprite_persona(c);
    let is_sprite = sprite.is_some();
    if let Some(own) = sprite {
        setup = own;
    }
    let mut matrix = Sr6Matrix {
        resonance,
        devices: setup.devices,
        edge_actions: setup.gives.contains("Matrix Edge"),
        ..Default::default()
    };
    if let Some(persona) = setup.persona {
        let surfer = Surfer {
            character: c,
            skills,
            persona: &persona,
            effects: &setup.effects,
            gives: &setup.gives,
            vr_dice: setup.vr_dice,
            device_rating: setup.device_rating,
        };
        matrix.modes = match matrix.resonance.as_ref().filter(|r| r.in_use) {
            // It has only one initiative, that of its entry.
            _ if is_sprite => vec![],
            // p. 189: without the bonus points
            Some(r) => surfer.modes(r.attributes[1].base + r.attributes[2].base, false),
            None => surfer.modes(surfer.rank(), true),
        };
        (matrix.actions, matrix.defenses) = surfer.actions(&facts.actions, &mut notes);
        matrix.persona = Some(persona);
    }
    let vehicles = c.sr6.as_ref().map(|s| s.vehicles.clone());
    let mut vehicles = vehicles.unwrap_or_default();
    rigging::fill(c, &matrix, &setup.gives, facts, &mut vehicles, &mut notes);
    c.unapplied.extend(notes);
    if let Some(sheet) = &mut c.sr6 {
        (sheet.matrix, sheet.vehicles) = (matrix, vehicles);
    }
}
