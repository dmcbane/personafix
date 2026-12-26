//! What changes how fast a character moves; see [`crate::engine::movement`].

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, text};
use crate::engine::expr::Variables;
use crate::model::edition::Edition;
use crate::say;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    let known = match edition {
        Edition::SR4 => matches!(tag, "movementpercent" | "swimpercent" | "flyspeed"),
        Edition::SR5 => matches!(
            tag,
            "walkmultiplier" | "runmultiplier" | "sprintbonus" | "movementreplace"
        ),
        Edition::SR6 => false,
    };
    known.then_some(Support::Applied)
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it isn't about movement.
    pub(super) fn movement(&mut self, tag: &str, node: &Value) -> bool {
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        let speed = match tag {
            "walkmultiplier" => "walk",
            "runmultiplier" => "run",
            "sprintbonus" => "sprint",
            "movementreplace" => match text(node, "speed").as_str() {
                "run" => "run",
                "sprint" => "sprint",
                _ => "walk",
            },
            // SR4: walking and running both.
            _ => "",
        };
        // The data has centimetres per hit.
        let unit = if speed == "sprint" { 100.0 } else { 1.0 };
        let effect = |kind, way: &str, value: f64, percent: f64| Effect {
            aug: percent,
            ..Effect::new(kind, way, value / unit).with(speed)
        };
        let [plain, value, percent] =
            ["", "val", "percent"].map(|field| self.number(tag, node, &[field]));
        let way = text(node, "category");
        let effects = match tag {
            "movementpercent" => vec![effect(K::Movement, "Ground", 0.0, plain)],
            "swimpercent" => vec![effect(K::Movement, "Swim", 0.0, plain)],
            "flyspeed" => vec![effect(K::MovementRate, "Fly", plain, 0.0)],
            "movementreplace" if way.is_empty() => ["Ground", "Swim", "Fly"]
                .map(|way| effect(K::MovementRate, way, value, 0.0))
                .to_vec(),
            "movementreplace" => vec![effect(K::MovementRate, &way, value, 0.0)],
            _ if way.is_empty() => {
                self.problem(say!("{tag}: it doesn't say how the character moves", tag));
                vec![]
            }
            _ => vec![effect(K::Movement, &way, value, percent)],
        };
        self.out.effects.extend(effects);
        true
    }
}
