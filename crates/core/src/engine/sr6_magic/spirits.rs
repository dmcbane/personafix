//! Spirits that someone summoned. The rating of the item is their Force, the quantity the
//! services they still owe, and the choice their optional powers. p. 146-150.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::tradition::SPIRIT;
use crate::engine::{expr::evaluate, pools::Pools, sr6::ATTRIBUTES};
use crate::model::said::{self, Said};
use crate::model::{character::CharacterBase, items::OwnedItem, magic::MagicTradition};
use crate::say;

/// Full points of Force for each optional power.
const FORCE_PER_POWER: i32 = 3;
/// All spirits together have at most this many times the Force of the summoner's Magic.
const MOST_FORCE: i32 = 3;
/// Between the optional powers in what the player chose.
const BETWEEN: &str = "; ";

pub fn summons(talent: Option<MagicTradition>) -> bool {
    use MagicTradition::*;
    matches!(talent, Some(Magician | MysticAdept | AspectedConjuring))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpiritAttack {
    pub name: String,
    pub damage: String,
    /// From close to extreme range.
    pub attack_ratings: Vec<Option<i32>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SpiritSheet {
    pub id: String,
    pub name: String,
    pub force: i32,
    pub services: i32,
    /// Name and rating.
    pub attributes: Vec<(String, i32)>,
    pub initiative: i32,
    pub initiative_dice: i32,
    pub astral_initiative: i32,
    pub astral_initiative_dice: i32,
    /// Boxes on its only condition monitor.
    pub monitor: i32,
    pub defense_rating: i32,
    /// Name and dice.
    pub skills: Vec<(String, i32)>,
    pub powers: Vec<String>,
    pub weaknesses: Vec<String>,
    pub attacks: Vec<SpiritAttack>,
}

fn list(data: &Value, field: &str) -> Vec<String> {
    let all = data[field].as_array().into_iter().flatten();
    all.filter_map(|v| Some(v.as_str()?.to_string())).collect()
}

/// Reads formulas of the book such as "(F x 2) + 4", in which F is the Force.
struct Formulas<'a> {
    spirit: &'a OwnedItem,
    force: i32,
}

impl Formulas<'_> {
    fn number(&self, text: &str) -> Result<i32, Said> {
        let force = f64::from(self.force);
        let text = text.replace(" x ", " * ").replace('–', "-");
        let value = evaluate(&text, &[("F", force), ("Force", force)][..]);
        // Halves are rounded up.
        let value = value.map_err(|e| {
            say!(
                "{name}: {problem}",
                name = said::name(&self.spirit.kind, &self.spirit.name),
                problem = e.to_string()
            )
        })?;
        Ok(value.ceil().clamp(-1e6, 1e6) as i32)
    }

    fn text(&self, field: &str) -> Result<&str, Said> {
        let text = self.spirit.data[field].as_str();
        text.ok_or_else(|| {
            say!(
                "{name}: the data has no {field}",
                name = said::name(&self.spirit.kind, &self.spirit.name),
                field
            )
        })
    }

    /// "(F x 2) + 4 + 2D6": what is added to the roll, and the dice.
    fn initiative(&self, field: &str) -> Result<(i32, i32), Said> {
        let text = self.text(field)?;
        let wrong = || {
            say!(
                "{name}: '{text}' isn't an initiative",
                name = said::name(&self.spirit.kind, &self.spirit.name),
                text
            )
        };
        let (score, dice) = text.rsplit_once('+').ok_or_else(wrong)?;
        let dice = dice.trim().strip_suffix("D6").ok_or_else(wrong)?;
        Ok((self.number(score)?, dice.parse().map_err(|_| wrong())?))
    }

    /// "(F + 2)S + Fatigue": the number is worked out and the rest kept.
    fn damage(&self, text: &str) -> Result<String, Said> {
        match text.strip_prefix('(').and_then(|t| t.split_once(')')) {
            Some((formula, rest)) => Ok(format!("{}{rest}", self.number(formula)?)),
            None => Ok(text.to_string()),
        }
    }

    fn attack(&self, attack: &Value) -> Result<SpiritAttack, Said> {
        let ratings = attack["attackRatings"].as_array().into_iter().flatten();
        let ratings = ratings.map(|r| match r.as_str() {
            Some(formula) => self.number(formula).map(|r| Some(r.max(0))),
            None => Ok(None),
        });
        Ok(SpiritAttack {
            name: attack["name"].as_str().unwrap_or("Attack").to_string(),
            damage: self.damage(attack["damageText"].as_str().unwrap_or(""))?,
            attack_ratings: ratings.collect::<Result<_, _>>()?,
        })
    }
}

fn chosen(item: &OwnedItem) -> Vec<&str> {
    let all = item.choice.split(BETWEEN);
    all.map(str::trim).filter(|c| !c.is_empty()).collect()
}

pub fn sheet(item: &OwnedItem, pools: &Pools) -> Result<SpiritSheet, Said> {
    // More than any spirit has, so that a file can't ask for absurd numbers.
    let force = item.rating.clamp(1, 1_000);
    let read = Formulas {
        spirit: item,
        force,
    };
    let mut attributes = vec![];
    for (_, code, name) in ATTRIBUTES {
        let value = read.number(read.text(&code.to_lowercase())?)?;
        // p. 147
        attributes.push((name.to_string(), value.max(1)));
    }
    let rating = |code: &str| {
        let name = ATTRIBUTES.iter().find(|a| a.1 == code).map(|a| a.2);
        let known = name.and_then(|n| attributes.iter().find(|a| a.0 == n));
        // Magic is the only other one.
        known.map_or(force, |a| a.1)
    };
    let skill = |name: String| {
        let base = name.split(" (").next().unwrap_or(&name);
        let known = pools.skills.iter().find(|s| s.name == base);
        // Exotic weapons go by Agility, and are printed under other names.
        let code = known.map_or("AGI", |s| s.attribute.as_str());
        let dice = force + rating(code);
        (name, dice)
    };
    let mut powers = list(&item.data, "powerList");
    powers.extend(chosen(item).iter().map(|p| p.to_string()));
    let attacks = item.data["attacks"].as_array().into_iter().flatten();
    let attacks = attacks.map(|a| read.attack(a)).collect::<Result<_, _>>()?;
    let (initiative, initiative_dice) = read.initiative("initiative")?;
    let (astral_initiative, astral_initiative_dice) = read.initiative("astralInitiative")?;
    Ok(SpiritSheet {
        id: item.id.clone(),
        name: item.name.clone(),
        force,
        services: item.quantity.clamp(0.0, 1e6) as i32,
        initiative,
        initiative_dice,
        astral_initiative,
        astral_initiative_dice,
        monitor: read.number(read.text("conditionMonitor")?)?,
        defense_rating: read.number(read.text("defenseRating")?)?.max(1),
        skills: list(&item.data, "skillList")
            .into_iter()
            .map(skill)
            .collect(),
        powers,
        weaknesses: list(&item.data, "weaknessList"),
        attacks,
        attributes,
    })
}

fn own(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    base.items.iter().filter(|i| i.kind == SPIRIT)
}

/// Force of all spirits that are there, and how much there can be.
pub fn force(base: &CharacterBase) -> super::Points {
    super::Points {
        used: own(base).map(|s| s.rating).fold(0, i32::saturating_add),
        available: i32::from(super::grades::magic(base)) * MOST_FORCE,
    }
}

/// Those that can't be read are among the [`problems`].
pub fn all(base: &CharacterBase, pools: &Pools) -> Vec<SpiritSheet> {
    own(base).filter_map(|s| sheet(s, pools).ok()).collect()
}

pub fn problems(base: &CharacterBase) -> Vec<Said> {
    let mut out = vec![];
    for item in own(base) {
        let name = said::name(&item.kind, &item.name);
        if !summons(base.magic_tradition) {
            out.push(say!(
                "{name}: this kind of character doesn't summon",
                name = &name
            ));
        }
        if item.rating < 1 || !(0.0..=1e6).contains(&item.quantity) {
            out.push(say!("{name}: it needs a Force, and services", name = &name));
        }
        let (can, own) = (list(&item.data, "optionalPowerList"), chosen(item));
        let most = item.rating / FORCE_PER_POWER;
        if own.len() as i64 > i64::from(most) {
            out.push(say!(
                "{name}: Force {rating} gives {most} optional powers",
                name = &name,
                rating = item.rating,
                most
            ));
        }
        for (i, power) in own.iter().enumerate() {
            if !can.iter().any(|c| c == power) || own[..i].contains(power) {
                out.push(say!(
                    "{name}: '{power}' can't be chosen",
                    name = &name,
                    power = said::name("", *power)
                ));
            }
        }
        out.extend(sheet(item, &Pools::default()).err());
    }
    let force = force(base);
    if force.is_over() {
        let (used, most) = (force.used, force.available);
        out.push(say!("The spirits have Force {used} of {most}", used, most));
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::grades::tests::initiate;
    use super::*;
    use crate::engine::pools::SkillPool;
    use serde_json::json;

    pub(crate) fn soap(force: i32, choice: &str) -> OwnedItem {
        OwnedItem {
            id: "soap".to_string(),
            kind: SPIRIT.to_string(),
            name: "Spirit of Soap".to_string(),
            rating: force,
            quantity: 2.0,
            choice: choice.to_string(),
            data: json!({
                "bod": "F - 5", "agi": "F + 3", "rea": "F", "str": "F", "wil": "F", "log": "F",
                "int": "F", "cha": "F + 1", "initiative": "(F x 2) – 1 + 3D6",
                "astralInitiative": "(F x 2) +2D6", "conditionMonitor": "(F / 2) + 5",
                "defenseRating": "F - 1", "skillList": ["Bubble (Big)", "Slip"],
                "powerList": ["Foam"], "optionalPowerList": ["Rinse", "Itch (Eyes)"],
                "attacks": [{"name": "Splash", "damageText": "(F/2)S + Wet",
                    "attackRatings": ["F * 2", "(F * 2) - 20", null]}],
            }),
            ..Default::default()
        }
    }

    #[test]
    fn everything_comes_from_its_force() {
        let pools = Pools {
            skills: vec![SkillPool {
                name: "Bubble".to_string(),
                attribute: "CHA".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let s = sheet(&soap(3, "Rinse"), &pools).unwrap();
        assert_eq!((s.initiative, s.initiative_dice), (5, 3));
        assert_eq!((s.astral_initiative, s.astral_initiative_dice), (6, 2));
        assert_eq!((s.monitor, s.defense_rating, s.services), (7, 2, 2));
        // Never below 1.
        assert_eq!(s.attributes[0], ("Body".to_string(), 1));
        assert_eq!(s.skills[0], ("Bubble (Big)".to_string(), 7));
        assert_eq!(s.skills[1].1, 9);
        assert_eq!(s.powers, ["Foam", "Rinse"]);
        assert_eq!(s.attacks[0].damage, "2S + Wet");
        assert_eq!(s.attacks[0].attack_ratings, [Some(6), Some(0), None]);
        let mut odd = soap(3, "");
        odd.data["initiative"] = json!("fast");
        assert!(sheet(&odd, &pools).is_err());
    }

    #[test]
    fn magic_limits_their_force() {
        let mut c = initiate(2, 0);
        c.items = vec![soap(3, "Rinse"), soap(3, "Itch (Eyes)")];
        assert!(problems(&c).is_empty());
        c.items.push(soap(1, ""));
        assert_eq!(problems(&c), ["The spirits have Force 7 of 6"]);
        for wrong in [soap(3, "Rinse; Itch (Eyes)"), soap(3, "Dry"), soap(0, "")] {
            c.items = vec![wrong];
            assert_eq!(problems(&c).len(), 1);
        }
        c.items = vec![soap(6, "Rinse; Itch (Eyes)")];
        assert!(problems(&c).is_empty());
        c.items = vec![soap(6, "Rinse; Rinse")];
        assert_eq!(problems(&c).len(), 1);
        c.items = vec![soap(1, "")];
        c.magic_tradition = Some(MagicTradition::Adept);
        assert_eq!(problems(&c).len(), 1);
    }
}
