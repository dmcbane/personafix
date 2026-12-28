//! What game data does to spells, powers, foci and spirits.

use serde_json::Value;

use super::{Compiler, Effect, EffectKind as K, Support, each, text};
use crate::engine::expr::Variables;
use crate::model::{
    edition::Edition,
    magic::{SpellCategory, power_key},
};
use crate::say;

pub(super) fn support(tag: &str, edition: Edition) -> Option<Support> {
    Some(match tag {
        "drainresist" | "adeptpowerpoints" | "spellcategory" => Support::Applied,
        "quickeningmetamagic" => Support::Applied,
        "selectmentorspirit" => Support::Recorded,
        // The character gets the spell that was picked.
        "selectspell" => Support::Applied,
        _ if edition == Edition::SR4 => return None,
        "spelldicepool"
        | "spellcategorydrain"
        | "spelldescriptordrain"
        | "drainvalue"
        | "spellcategorydamage"
        | "spelldescriptordamage"
        | "specificpower"
        | "selectpowers"
        | "focusbindingkarmacost"
        | "newspellkarmacost"
        | "freespells"
        | "addspirit"
        | "limitspiritcategory"
        | "addmetamagic"
        | "addspell"
        | "magicianswaydiscount" => Support::Applied,
        "limitspellcategory"
        | "allowspellcategory"
        | "allowspellrange"
        | "blockspelldescriptor"
        | "metamagiclimit"
            if edition == Edition::SR5 =>
        {
            Support::Applied
        }
        // It is what reagents are worth that depends on it.
        "selecttradition" => Support::Applied,
        _ => return None,
    })
}

impl<V: Variables + ?Sized> Compiler<'_, V> {
    /// False: it isn't about magic.
    pub(super) fn magic(&mut self, tag: &str, node: &Value) -> bool {
        if support(tag, self.ctx.edition).is_none() {
            return false;
        }
        match tag {
            "limitspellcategory" => {
                let named = match text(node, "") {
                    named if named.is_empty() => self.choice(tag).unwrap_or_default(),
                    named => named,
                };
                // What kind of spirit can be picked along with it.
                let is = |name: &&str| SpellCategory::ALL.iter().any(|c| c.name() == *name);
                let picked = named.split(',').map(str::trim).filter(is);
                let picked = picked.map(|name| Effect::new(K::OnlySpellCategory, name, 0.0));
                let known = self.out.effects.len();
                self.out.effects.extend(picked);
                if self.out.effects.len() == known && !named.is_empty() {
                    self.problem(say!("{tag}: '{named}' names no kind of spell", tag, named));
                }
            }
            "allowspellcategory" => self.named(K::SpellCategoryAllowed, node),
            "allowspellrange" => self.named(K::SpellRangeAllowed, node),
            "blockspelldescriptor" => self.named(K::SpellDescriptorBlocked, node),
            "metamagiclimit" => {
                for one in node.get("metamagic").map(each).unwrap_or_default() {
                    let grade = self.number(tag, one, &["@grade"]);
                    let e = Effect::new(K::OnlyMetamagic, text(one, ""), grade);
                    self.out.effects.push(e);
                }
            }
            "drainresist" => self.amount(K::DrainResistance, "", tag, node, &[""]),
            "adeptpowerpoints" => self.amount(K::PowerPoints, "", tag, node, &[""]),
            "drainvalue" => {
                let name = text(node, "@specific");
                self.amount(K::DrainValue, &name, tag, node, &[""]);
            }
            "spellcategory" => {
                let name = text(node, "name");
                self.amount(K::SpellCategory, &name, tag, node, &["val"]);
            }
            "spelldicepool" => {
                let name = [text(node, "name"), text(node, "id")].concat();
                self.amount(K::SpellDice, &name, tag, node, &["val"]);
            }
            "spellcategorydrain" | "spellcategorydamage" => {
                let named = text(node, "category");
                let name = match named.is_empty() {
                    true => self.choice(tag),
                    false => Some(named),
                };
                let kind = match tag {
                    "spellcategorydrain" => K::CategoryDrain,
                    _ => K::CategoryDamage,
                };
                if let Some(name) = name {
                    self.amount(kind, &name, tag, node, &["val"]);
                }
            }
            "spelldescriptordrain" => {
                let name = text(node, "descriptor");
                self.amount(K::DescriptorDrain, &name, tag, node, &["val"]);
            }
            "spelldescriptordamage" => {
                let name = text(node, "descriptor");
                self.amount(K::DescriptorDamage, &name, tag, node, &["val"]);
            }
            "specificpower" => {
                let name = power_key(&text(node, "name"), &text(node, "bonusoverride"));
                self.power(tag, node, &name);
            }
            "selectpowers" => {
                let picks = node.get("selectpower").map(each).unwrap_or_default();
                if let Some(choice) = self.choice(tag) {
                    for pick in picks {
                        self.power(tag, pick, &choice);
                    }
                }
            }
            "focusbindingkarmacost" => {
                let name = text(node, "name");
                let val = self.number(tag, node, &["val"]);
                let mut e = Effect::new(K::FocusBonding, name, val);
                e.condition = text(node, "extracontains");
                self.out.effects.push(e);
            }
            "newspellkarmacost" => {
                let kind = text(node, "@type");
                self.amount(K::SpellKarma, &kind, tag, node, &[""]);
            }
            "freespells" => {
                let name = [text(node, "@attribute"), text(node, "@skill")].concat();
                let mut e = Effect::new(K::FreeSpells, name, 0.0);
                e.condition = text(node, "@limit");
                self.out.effects.push(e);
            }
            "addspirit" | "limitspiritcategory" => {
                let kind = match tag {
                    "addspirit" => K::SpiritType,
                    _ => K::OnlySpiritType,
                };
                let nodes = node.get("spirit").map(each).unwrap_or_default();
                for one in &nodes {
                    self.named(kind, one);
                }
                let picked = match nodes.is_empty() {
                    true => self.choice(tag),
                    false => None,
                };
                // A kind of spell can be picked along with it.
                let spell = |one: &str| SpellCategory::ALL.iter().any(|c| c.name() == one);
                let picked = picked.iter().flat_map(|p| p.split(','));
                for one in picked.filter(|one| kind != K::OnlySpiritType || !spell(one.trim())) {
                    self.out.effects.push(Effect::new(kind, one.trim(), 0.0));
                }
            }
            // A formula, which is limited to a category, only says what it is for.
            "selectspell" if node.get("@category").is_none() => {
                if let Some(name) = self.choice(tag) {
                    self.out.effects.push(Effect::new(K::Choice, name, 0.0));
                }
            }
            "quickeningmetamagic" => self.out.effects.push(Effect::new(K::Quickening, "", 1.0)),
            "magicianswaydiscount" => self.named(K::WayDiscount, node),
            // The character gets those as things of its own, or picks them elsewhere.
            _ => {}
        }
        true
    }

    fn amount(&mut self, kind: K, name: &str, tag: &str, node: &Value, fields: &[&str]) {
        let mut e = Effect::new(kind, name, self.number(tag, node, fields));
        e.condition = text(node, "condition");
        e.group = node
            .get("name")
            .and_then(|n| self.precedence(n))
            .or_else(|| self.group(node));
        self.out.effects.push(e);
    }

    /// Free levels of a power, or power points towards it. A power without levels needs no number.
    fn power(&mut self, tag: &str, node: &Value, name: &str) {
        let levels = self.number(tag, node, &["val"]);
        let points = self.number(tag, node, &["pointsperlevel"]);
        self.out.effects.push(match points > 0.0 {
            true => Effect::new(K::PowerFreePoints, name, points * levels),
            false => Effect::new(K::PowerFreeLevels, name, levels),
        });
    }
}
