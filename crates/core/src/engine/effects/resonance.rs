//! What game data does to complex forms, sprites and the living persona.

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, text};
use crate::engine::{expr::Variables, resonance};
use crate::model::edition::Edition;
use crate::say;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    let sr4 = edition == Edition::SR4;
    Some(match tag {
        "livingpersona" | "selectsprite" => Support::Applied,
        "selectparagon" => Support::Recorded,
        "matrixinitiativepass" | "matrixinitiativepassadd" if sr4 => Support::Applied,
        _ if sr4 => return None,
        "matrixinitiative"
        | "matrixinitiativedice"
        | "matrixinitiativediceadd"
        | "fadingvalue"
        | "actiondicepool"
        | "allowspritefettering"
        | "cyberadeptdaemon"
        | "specialattburnmultiplier"
        | "penaltyfreesustain"
        | "addecho" => Support::Applied,
        _ => return None,
    })
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it isn't about Resonance.
    pub(super) fn resonance(&mut self, tag: &str, node: &Value) -> bool {
        // The sheet has the living persona without this gear.
        if tag == "addgear" && text(node, "name") == "Living Persona" {
            return true;
        }
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        let add = |c: &mut Self, kind, name: &str, field: &str| {
            let mut e = Effect::new(kind, name, c.number(tag, node, &[field]));
            e.condition = text(node, "condition");
            c.out.effects.push(e);
        };
        match tag {
            "livingpersona" => {
                let parts = node.as_object().into_iter().flatten();
                for (part, _) in parts.filter(|(part, _)| !part.starts_with('@')) {
                    match resonance::persona_part(part) {
                        Some(name) => add(self, K::LivingPersona, name, part),
                        None => self.problem(say!("{tag}: {part} isn't known", tag, part)),
                    }
                }
            }
            "matrixinitiative" => add(self, K::MatrixInitiative, "", ""),
            "matrixinitiativepass" | "matrixinitiativedice" => {
                let mut e = Effect::new(
                    K::MatrixInitiativeDice,
                    "",
                    self.number(tag, node, &["", "val"]),
                );
                // Several sources of these never add up, whatever the data says.
                e.group = self.precedence(node).or(Some(tag.to_string()));
                self.out.effects.push(e);
            }
            "matrixinitiativepassadd" | "matrixinitiativediceadd" => {
                add(self, K::MatrixInitiativeDiceExtra, "", "");
            }
            "fadingvalue" => add(self, K::FadingValue, &text(node, "@specific"), ""),
            "selectsprite" => {
                if let Some(name) = self.choice(tag) {
                    add(self, K::SpriteType, &name, "val");
                }
            }
            "actiondicepool" => self.matrix_action(tag, node),
            "allowspritefettering" => add(self, K::SpriteFettering, "", ""),
            "cyberadeptdaemon" => add(self, K::ResonanceRecovery, "", ""),
            "specialattburnmultiplier" => add(self, K::SpecialBurn, "", ""),
            "penaltyfreesustain" => {
                let count = self.number(tag, node, &["count"]).ceil();
                let limit = text(node, "force");
                let mut e = Effect::new(K::FreeSustain, "", count);
                if !limit.is_empty() {
                    e.condition = format!("up to {limit}");
                }
                self.out.effects.push(e);
            }
            // The character gets those as things of its own, or picks them elsewhere.
            _ => {}
        }
        true
    }

    /// Dice for one Matrix action, shown with the skill it is rolled with.
    fn matrix_action(&mut self, tag: &str, node: &Value) {
        let action = match text(node, "name") {
            name if name.is_empty() => match self.choice(tag) {
                Some(choice) => choice,
                None => return,
            },
            name => name,
        };
        let Some(skill) = resonance::action_skill(&action) else {
            return self.problem(say!("{tag}: no skill known for {action}", tag, action));
        };
        // The one quality that leaves the action open doesn't say it gives 2 dice (SR5 p. 72).
        let value = match text(node, "val").is_empty() {
            true => 2.0,
            false => self.number(tag, node, &["val"]),
        };
        let mut e = Effect::new(K::Skill, skill, value);
        e.condition = action;
        self.out.effects.push(e);
    }
}
