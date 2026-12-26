//! Claws and teeth of critters, which the game data only has as text: "Bite: DV 5P, AP -2".

use serde_json::{Value, json};

use super::{critter::POWER, expr};
use crate::model::said::Said;
use crate::model::{character::CharacterBase, items::OwnedItem};
use crate::say;

const NATURAL: &str = "Natural Weapon";

/// A weapon like those of the catalogue. The error is what couldn't be read.
fn read(text: &str) -> Result<Value, Said> {
    let (name, rest) = match text.split_once(':') {
        Some((name, rest)) => (name.trim(), rest),
        None => (NATURAL, text),
    };
    let mut out = json!({"category": "Natural", "type": "Melee"});
    let mut more: Vec<&str> = vec![];
    let mut damage = None;
    for part in rest.split(',').map(str::trim) {
        if let Some(ap) = part.strip_prefix("AP") {
            let vars: &[(&str, f64)] = &[];
            let ap = expr::evaluate(ap.trim().trim_start_matches('+'), vars);
            let ap = ap.map_err(|_| say!("{name}: armor penetration '{part}'", name, part))?;
            out["ap"] = json!(format!("{ap}"));
        } else if part.contains("Reach") {
            let reach = part.replace("Reach", "").replace('+', "");
            let reach: i32 = reach
                .trim()
                .parse()
                .map_err(|_| say!("{name}: '{part}'", name, part))?;
            out["reach"] = json!(reach.to_string());
        } else if damage.is_none() {
            damage = Some(part);
        } else {
            more.push(part);
        }
    }
    let damage = damage.unwrap_or_default();
    let damage = damage.strip_prefix("DV").unwrap_or(damage).trim();
    // Of two kinds of damage the first is the usual one.
    let (damage, other) = damage.split_once(" or ").unwrap_or((damage, ""));
    let formula = damage.trim_end_matches(['P', 'S']);
    let kind = &damage[formula.len()..];
    let kind = if kind.is_empty() { "P" } else { kind };
    if expr::evaluate(formula, &[("STR", 1.0)]).is_err() {
        return Err(say!("{name}: damage '{damage}'", name, damage));
    }
    let formula = formula.replace("{STR}", "STR").replace("STR", "{STR}");
    out["damage"] = json!(format!("({formula}){kind}"));
    let other = Some(other).filter(|o| !o.is_empty());
    let other = other.map(|o| format!("or {o}"));
    if more.contains(&"Ranged") {
        out["type"] = json!("Ranged");
        out["useskill"] = json!("Exotic Ranged Weapon");
        out["useskillspec"] = json!(name);
        more.retain(|m| *m != "Ranged");
    }
    let more: Vec<&str> = more.into_iter().chain(other.as_deref()).collect();
    out["name"] = json!(match more.is_empty() {
        true => name.to_string(),
        false => format!("{name} ({})", more.join(", ")),
    });
    Ok(out)
}

fn powers(base: &CharacterBase) -> impl Iterator<Item = &OwnedItem> {
    let all = base.items.iter();
    all.filter(|i| i.kind == POWER && i.name == NATURAL && !i.choice.is_empty())
}

pub(super) fn of(base: &CharacterBase) -> Vec<Value> {
    powers(base).filter_map(|p| read(&p.choice).ok()).collect()
}

/// Those whose text says too little.
pub(super) fn problems(base: &CharacterBase) -> Vec<Said> {
    powers(base).filter_map(|p| read(&p.choice).err()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapon_is_read_from_its_text() {
        let get = |text: &str| {
            let w = read(text).unwrap();
            ["name", "damage", "ap", "reach", "type"]
                .map(|k| w[k].as_str().unwrap_or("-").to_string())
        };
        assert_eq!(
            get("Bite: DV (STR/2)+1P, AP -2, -1 Reach"),
            ["Bite", "(({STR}/2)+1)P", "-2", "-1", "Melee"]
        );
        assert_eq!(
            get("Claws: DV ({STR} + 1)S, AP +1, Reach +2, Knockdown"),
            ["Claws (Knockdown)", "(({STR} + 1))S", "1", "2", "Melee"]
        );
        assert_eq!(get("DV 5+3P, AP -1")[..2], ["Natural Weapon", "(5+3)P"]);
        assert_eq!(get("Horns: 5P, AP 0")[1], "(5)P");
        assert_eq!(get("Bite: DV2, AP 0")[1], "(2)P");
        assert_eq!(get("Fangs: DV 13P or 13S, AP -2")[0], "Fangs (or 13S)");
        assert_eq!(get("Quill: DV 3P, AP -2, Ranged")[4], "Ranged");
        assert!(read("Frog Tongue").is_err());
        assert!(read("Bite: DV 3P, AP some").is_err());
    }
}
