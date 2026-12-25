//! What says which powers of critters a character can have; see [`crate::engine::critter`].

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, text};
use crate::engine::expr::Variables;
use crate::model::edition::Edition;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    let known = match edition {
        Edition::SR4 => tag == "freespiritpowerpoints",
        Edition::SR5 => matches!(
            tag,
            "critterpowers" | "optionalpowers" | "critterpowerlevels" | "limitcritterpowercategory"
        ),
        Edition::SR6 => false,
    };
    known.then_some(Support::Applied)
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it isn't about powers of critters.
    pub(super) fn critter(&mut self, tag: &str, node: &Value) -> bool {
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        match tag {
            // The power is an item, given by `personafix_data::critter`.
            "optionalpowers" => _ = self.choice(tag),
            "limitcritterpowercategory" => {
                let e = Effect::new(K::CritterPowerCategory, text(node, ""), 0.0);
                self.out.effects.push(e);
            }
            "freespiritpowerpoints" => {
                let points = self.number(tag, node, &[""]);
                let e = Effect::new(K::CritterPowerPoints, "", points);
                self.out.effects.push(e);
            }
            // So is this one; levels are added by [`crate::engine::critter::raised`].
            _ => {}
        }
        true
    }
}
