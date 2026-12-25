//! What bonuses do to qualities: which cost nothing, which stop working, and how much karma or how
//! many build points of them are free. See [`crate::engine::qualities`].

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, text};
use crate::engine::expr::Variables;
use crate::model::edition::Edition;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    let known = match edition {
        Edition::SR4 => matches!(tag, "freepositivequalities" | "freenegativequalities"),
        Edition::SR5 => matches!(
            tag,
            "disablequality"
                | "freequality"
                | "metageniclimit"
                // Older files of Chummer's.
                | "metageneticlimit"
                | "selectquality"
                | "addware"
                | "addgear"
                | "specialmodificationlimit"
        ),
        Edition::SR6 => false,
    };
    known.then_some(Support::Applied)
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it isn't about qualities.
    pub(super) fn qualities(&mut self, tag: &str, node: &Value) -> bool {
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        let amount = match tag {
            "freepositivequalities" => K::FreePositiveQualities,
            "freenegativequalities" => K::FreeNegativeQualities,
            "metageniclimit" | "metageneticlimit" => K::MetagenicLimit,
            "specialmodificationlimit" => K::SpecialModifications,
            "freequality" => {
                let e = Effect::new(K::FreeQuality, text(node, ""), 0.0);
                self.out.effects.push(e);
                return true;
            }
            // The game data crate gives the quality chosen.
            "selectquality" => {
                self.choice(tag);
                return true;
            }
            // It gives these things too, and `sheet` leaves out qualities that are switched off.
            _ => return true,
        };
        let number = self.number(tag, node, &["", "val"]);
        self.out.effects.push(Effect::new(amount, "", number));
        true
    }
}
