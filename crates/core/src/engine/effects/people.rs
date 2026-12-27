//! Bonuses to contacts and to what others think of the character.

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, text};
use crate::engine::expr::Variables;
use crate::model::edition::Edition;
use crate::say;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    match edition {
        Edition::SR5 => {}
        Edition::SR4 if matches!(tag, "addcontact" | "mademan") => {}
        Edition::SR4 | Edition::SR6 => return None,
    }
    match tag {
        "publicawareness"
        | "astralreputation"
        | "astralreputationwild"
        | "streetcred"
        | "streetcredmultiplier"
        | "erased"
        | "contactkarma"
        | "contactkarmaminimum"
        | "addcontact"
        | "friendsinhighplaces" => Some(Support::Applied),
        // They only say what the character is, or who a contact is.
        "fame" | "mademan" | "excon" | "selectcontact" => Some(Support::Recorded),
        _ => None,
    }
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it is another bonus.
    pub(super) fn people(&mut self, tag: &str, node: &Value) -> bool {
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        let kind = match tag {
            "publicawareness" => K::PublicAwareness,
            "astralreputation" => K::AstralReputation,
            "astralreputationwild" => K::WildReputation,
            "streetcred" => K::StreetCred,
            "streetcredmultiplier" => K::StreetCredKarma,
            "contactkarma" => K::ContactPoints,
            "contactkarmaminimum" => K::ContactMinimum,
            "erased" => {
                self.out
                    .effects
                    .push(Effect::new(K::Erased, text(node, ""), 0.0));
                return true;
            }
            "selectcontact" => {
                self.choice(tag);
                let forced = ["forcedloyalty", "free", "forcegroup"];
                if forced.iter().any(|f| node.get(f).is_some()) {
                    self.problem(say!(
                        "{tag}: what it does to the contact isn't applied",
                        tag
                    ));
                }
                return true;
            }
            // `engine::people::contacts` and the rules read these from the quality.
            _ => return true,
        };
        let value = self.number(tag, node, &["", "val"]);
        self.out.effects.push(Effect::new(kind, "", value));
        true
    }
}
