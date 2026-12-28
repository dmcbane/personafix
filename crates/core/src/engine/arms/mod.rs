//! Weapons as they are used: the numbers of each with its parts, its ammunition and the character
//! holding it, and natural weapons the character has. Also armor against particular kinds of
//! damage. Rules are in `docs/parity/effects-sr4.md` and `effects-sr5.md`.

mod ammo;
mod damage;
mod skill;
mod weapon;

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use super::{
    armor,
    effects::{EffectKind, stack, total},
    pools, sheet, two_forms,
};
use crate::model::said::{Said, k};
use crate::model::{
    attributes::RacialLimits,
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    items::OwnedItem,
};
use crate::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};

/// The weapon everyone has.
pub const UNARMED: &str = "Unarmed Attack";

/// What the game data says about weapons in general.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    /// Range tables by name.
    pub ranges: HashMap<String, Value>,
    /// SR5: dice for shooting at each range.
    pub range_modifiers: Vec<i32>,
    /// SR5: which ammunition a category takes, unless the weapon says otherwise.
    pub weapon_types: HashMap<String, String>,
    /// The weapons [`needed`] asks for.
    pub weapons: HashMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Arms {
    pub weapons: Vec<WeaponStats>,
    /// Names of the range bands, with the dice they cost where the game data has them.
    pub range_bands: Vec<String>,
    /// SR5: total armor against kinds of damage where it differs.
    pub special_armor: Vec<SpecialArmor>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpecialArmor {
    pub against: String,
    pub rating: i32,
}

/// Final numbers of a weapon.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WeaponStats {
    /// The item's id, for one that is owned.
    pub id: String,
    pub name: String,
    pub category: String,
    /// Fitted to this weapon.
    pub holder: String,
    pub parts: Vec<String>,
    /// Exotic skills include what they cover.
    pub skill: String,
    /// None: the character can't use it.
    pub pool: Option<i32>,
    /// The specialization counted in the pool.
    pub specialization: String,
    /// Held in the worse hand, which costs dice. None: it makes no difference.
    pub off_hand: Option<bool>,
    pub damage: String,
    pub ap: String,
    /// "" before SR5.
    pub accuracy: String,
    /// None: it isn't for close combat.
    pub reach: Option<i32>,
    pub modes: String,
    pub recoil: Option<Recoil>,
    /// What it holds.
    pub ammo: String,
    pub ranges: Vec<RangeLine>,
    pub conceal: i32,
    /// Id of the ammunition in it.
    pub loaded: String,
    /// Owned ammunition that fits.
    pub loadable: Vec<Ammunition>,
    /// What couldn't be worked out.
    pub problems: Vec<Said>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Recoil {
    pub normal: i32,
    /// With its bipod or stock in use.
    pub deployed: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RangeLine {
    pub name: String,
    /// In meters: "6-15". "" for a band it doesn't reach.
    pub bands: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Ammunition {
    pub id: String,
    pub label: String,
}

/// A weapon and where it is.
struct Held {
    item: OwnedItem,
    /// Strength and Agility of the cyberlimb it is in.
    limb: Option<(i32, i32)>,
    /// What it is fitted to.
    holder: Option<OwnedItem>,
}

/// Weapons to look up in the game data for this character.
pub fn needed(c: &ComputedCharacter) -> Vec<String> {
    let mut names = sheet::weapons_given(&c.base).1;
    names.push(UNARMED.to_string());
    names
}

/// Names of the weapons that are part of its body.
pub(super) fn bodily(base: &CharacterBase) -> Vec<String> {
    let (own, mut names) = sheet::weapons_given(base);
    let own = own.iter().filter_map(|w| w["name"].as_str());
    names.extend(own.map(str::to_string));
    names.push(UNARMED.to_string());
    names
}

/// Call this once [`pools`] are known.
pub fn of(c: &ComputedCharacter, facts: &Facts) -> Arms {
    let user = User { c, facts };
    let weapons = user.held().iter().map(|w| user.stats(w)).collect();
    let bands = [k("Short"), k("Medium"), k("Long"), k("Extreme")]
        .into_iter()
        .enumerate();
    let band = |(i, name): (usize, &str)| match facts.range_modifiers.get(i) {
        Some(0) | None => name.to_string(),
        Some(dice) => format!("{name} ({dice})"),
    };
    Arms {
        weapons,
        range_bands: bands.map(band).collect(),
        special_armor: user.special_armor(),
    }
}

/// A vehicle with a weapon on it.
pub struct Mounted<'a> {
    pub vehicle: &'a OwnedItem,
    pub body: i32,
    pub handling: i32,
}

/// Numbers of a weapon on a vehicle, which uses its Body for Strength and its Handling for the
/// Physical limit. None of the character's bonuses count.
pub fn mounted(
    c: &ComputedCharacter,
    on: &Mounted,
    weapon: &OwnedItem,
    facts: &Facts,
) -> WeaponStats {
    let mut user = c.clone();
    user.effects.clear();
    user.base.build = None;
    user.computed_attributes.strength = on.body.clamp(0, 255) as u8;
    user.pools.limits = vec![pools::Pool {
        name: "Physical".to_string(),
        value: on.handling,
        ..Default::default()
    }];
    user.base.weapons.clear();
    // Ammunition can be in the vehicle.
    user.base.items.extend(on.vehicle.children.iter().cloned());
    let held = Held {
        item: weapon.clone(),
        limb: None,
        holder: None,
    };
    let mut out = User { c: &user, facts }.stats(&held);
    (out.pool, out.specialization) = (None, String::new());
    out
}

struct User<'a> {
    c: &'a ComputedCharacter,
    facts: &'a Facts,
}

impl User<'_> {
    fn edition(&self) -> Edition {
        self.c.base.edition
    }

    fn attribute(&self, code: &str) -> i32 {
        pools::attribute(self.c, code)
    }

    /// Bonuses of one kind for the names that apply.
    fn sum(&self, kind: EffectKind, applies: impl Fn(&str) -> bool) -> i32 {
        let all = self.c.effects.iter();
        let mine = all.filter(|e| e.kind == kind && e.condition.is_empty() && applies(&e.name));
        match self.edition() {
            // For weapons SR4 adds up everything.
            Edition::SR4 if kind != EffectKind::Smartlink => {
                mine.map(|e| e.value).sum::<f64>() as i32
            }
            edition => stack(mine.map(|e| (e.value, e.group.as_deref())), edition) as i32,
        }
    }

    fn has(&self, kind: EffectKind) -> bool {
        self.c.effects.iter().any(|e| e.kind == kind)
    }

    fn special_armor(&self) -> Vec<SpecialArmor> {
        let effects = &self.c.effects;
        if self.edition() == Edition::SR4 {
            return self.elements();
        }
        let (body, _) = armor::bonus(effects, self.edition());
        let mut found = armor::special(&self.c.base, self.attribute("STR"));
        for e in effects
            .iter()
            .filter(|e| e.kind == EffectKind::SpecialArmor)
        {
            if !found.iter().any(|(kind, _)| *kind == e.name) {
                // General armor bonuses are taken out, as they are added below.
                found.push((e.name.clone(), self.c.effective_armor as i32 - body));
            }
        }
        found.sort();
        let more = |kind: &str| {
            let mine = effects.iter().filter(|e| e.name == kind).cloned();
            let mine: Vec<_> = mine.collect();
            total(&mine, EffectKind::SpecialArmor, self.edition()) as i32
        };
        let ratings = found.into_iter().map(|(against, worn)| SpecialArmor {
            rating: (worn + body + more(&against)).max(0),
            against,
        });
        ratings.collect()
    }

    /// SR4: half the Impact armor, rounded up, and the whole rating of what is made against that
    /// element (SR4A p. 163-164, 327).
    fn elements(&self) -> Vec<SpecialArmor> {
        let mut best: BTreeMap<String, i32> = BTreeMap::new();
        // Of armor worn together only the best counts.
        for (_, against, rating) in armor::linings(&self.c.base) {
            let most = best.entry(against).or_default();
            *most = (*most).max(rating);
        }
        let others = self.c.effects.iter();
        for e in others.filter(|e| e.kind == EffectKind::SpecialArmor) {
            *best.entry(e.name.clone()).or_default() += e.value as i32;
        }
        let impact = self.c.impact_armor.unwrap_or(self.c.effective_armor);
        let half = impact.div_ceil(2) as i32;
        let all = best.into_iter();
        all.map(|(against, rating)| SpecialArmor {
            against,
            rating: (half + rating).max(0),
        })
        .collect()
    }

    fn racial_limits(&self) -> Option<RacialLimits> {
        let base = &self.c.base;
        base.racial_limits.clone().or_else(|| match base.edition {
            Edition::SR4 => SR4Rules.racial_limits(&base.metatype),
            _ => SR5Rules.racial_limits(&base.metatype),
        })
    }

    /// Every weapon the character can use, those from items first.
    fn held(&self) -> Vec<Held> {
        let base = &self.c.base;
        let limits = self.racial_limits();
        let mut gathered = Gathered {
            limb_of: &|ware| {
                sheet::limb_strength_and_agility(base, limits.as_ref(), &self.c.effects, ware)
            },
            limbs: HashMap::new(),
            out: vec![],
        };
        gathered.add(&base.items, None, None);
        let Gathered { limbs, mut out, .. } = gathered;
        let of_animal = two_forms::only_animal_has(base);
        out.retain(|held| !of_animal(&held.item));
        // Chummer keeps an implant's weapon with the others, and each names the other in one
        // edition.
        for held in &mut out {
            let (parent, own) = (held.item.field("parentid"), held.item.id.as_str());
            held.limb = held.limb.or_else(|| {
                let linked = [parent, own].into_iter().filter(|id| !id.is_empty());
                linked.filter_map(|id| limbs.get(id)).next().copied()
            });
        }
        let plain = |id: String, name: String, data: Value| Held {
            item: OwnedItem {
                id,
                kind: "weapons/weapons".to_string(),
                name,
                wireless: true,
                data,
                ..Default::default()
            },
            limb: None,
            holder: None,
        };
        for w in &base.weapons {
            let data = json!({
                "category": w.category, "damage": w.damage, "ap": w.ap, "mode": w.mode,
                "ammo": w.ammo, "rc": w.recoil_comp.to_string(),
            });
            out.push(plain(w.id.clone(), w.name.clone(), data));
        }
        // Imported characters have these among their weapons already.
        let (own, named) = sheet::weapons_given(base);
        for data in own {
            let name = data["name"]
                .as_str()
                .unwrap_or("Natural weapon")
                .to_string();
            if out
                .iter()
                .any(|w| two_forms::plain(&w.item.name) == two_forms::plain(&name))
            {
                continue;
            }
            let mut held = plain(String::new(), name, data);
            for (field, usual) in [
                ("damage", "({STR})S"),
                ("ap", "0"),
                ("accuracy", "Physical"),
                ("reach", "0"),
                ("useskill", "Unarmed Combat"),
                ("category", "Natural"),
                ("type", "Melee"),
            ] {
                if held.item.field(field).is_empty() {
                    held.item.data[field] = json!(usual);
                }
            }
            out.push(held);
        }
        for name in named.into_iter().chain([UNARMED.to_string()]) {
            if out.iter().any(|w| w.item.name == name) {
                continue;
            }
            match self.facts.weapons.get(&name) {
                Some(data) => out.push(plain(String::new(), name, data.clone())),
                None => {
                    let mut lost = plain(String::new(), name, json!({}));
                    lost.item.data["missing"] = json!("True");
                    out.push(lost);
                }
            }
        }
        out
    }
}

struct Gathered<'a> {
    limb_of: &'a dyn Fn(&OwnedItem) -> Option<(i32, i32)>,
    /// Ids of what is in a cyberlimb, and of the weapons that belong to it.
    limbs: HashMap<String, (i32, i32)>,
    out: Vec<Held>,
}

impl Gathered<'_> {
    fn add(&mut self, items: &[OwnedItem], limb: Option<(i32, i32)>, holder: Option<&OwnedItem>) {
        for item in items {
            // Weapons on a vehicle are its own.
            if item.file() == "vehicles" || !item.stored.is_empty() {
                continue;
            }
            let limb = limb.or_else(|| (self.limb_of)(item));
            if let Some(limb) = limb {
                for id in [item.id.as_str(), item.field("weaponguid")] {
                    self.limbs.insert(id.to_string(), limb);
                }
            }
            let weapon = item.kind == "weapons/weapons";
            if weapon {
                self.out.push(Held {
                    item: item.clone(),
                    limb,
                    holder: holder.cloned(),
                });
            }
            let within = match item.file() {
                "weapons" if !weapon => holder,
                _ => weapon.then_some(item),
            };
            self.add(&item.children, limb, within);
        }
    }
}

#[cfg(test)]
mod tests;
