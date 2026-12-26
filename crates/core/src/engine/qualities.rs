//! Qualities that other things make free or switch off.

use crate::model::said::Said;
use crate::say;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::effects::{Effect, EffectKind, total};
use super::sheet;
use crate::model::{
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    items::OwnedItem,
    qualities::{Quality, QualityType},
};

/// Whether `named`, a quality's name or its id in the game data, means this one.
fn is(quality: &Quality, named: &str) -> bool {
    let data = quality.data.as_ref();
    let id = |key: &str| data.and_then(|d| d[key].as_str()) == Some(named);
    // Chummer's newer files have it as "sourceid".
    quality.name == named || id("id") || id("sourceid")
}

/// What switches a quality off, out of labelled bonuses.
pub(super) fn off<'a>(quality: &Quality, bonuses: &[(&'a str, &'a Value)]) -> Option<&'a str> {
    let names = |bonus: &'a Value| match &bonus["disablequality"] {
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    };
    let by = bonuses.iter().find(|(_, bonus)| {
        let mut names = names(bonus).into_iter().filter_map(Value::as_str);
        names.any(|name| is(quality, name))
    });
    by.map(|(label, _)| *label)
}

/// Whether something the character has makes this quality free.
pub fn is_free(quality: &Quality, effects: &[Effect]) -> bool {
    let mut free = effects.iter().filter(|e| e.kind == EffectKind::FreeQuality);
    quality.free || free.any(|e| is(quality, &e.name))
}

/// SR5: karma of mutations a changeling can have, each way. None: not a changeling.
pub fn metagenic_limit(qualities: &[Quality], effects: &[Effect]) -> Option<i32> {
    let limit = total(effects, EffectKind::MetagenicLimit, Edition::SR5) as i32;
    // Saved before qualities had their game data with them.
    let old = |q: &Quality| q.data.is_none() && q.name.starts_with("Changeling");
    match limit {
        0 => qualities.iter().any(old).then_some(30),
        limit => Some(limit),
    }
}

/// SR4: build points of this kind of quality that aren't counted.
pub fn allowance(draft: &CharacterDraft, kind: QualityType) -> i32 {
    match draft.edition {
        Edition::SR4 => {}
        Edition::SR5 | Edition::SR6 => return 0,
    }
    let (tag, kind) = match kind {
        QualityType::Positive => ("freepositivequalities", EffectKind::FreePositiveQualities),
        QualityType::Negative => ("freenegativequalities", EffectKind::FreeNegativeQualities),
    };
    let effects = sheet::effects_of(&draft.as_base(), &|t, _| t == tag);
    total(&effects, kind, draft.edition).abs() as i32
}

/// What isn't counted against the limits on qualities, for the player to see.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
pub struct Uncounted {
    /// Ids of qualities: free ones, and the mutations of a changeling, which are balanced instead.
    pub ids: Vec<String>,
    /// SR4: build points off the positive and the negative ones.
    pub points: [i32; 2],
}

pub fn uncounted(draft: &CharacterDraft) -> Uncounted {
    let effects = sheet::compute(&draft.as_base(), draft.racial_limits.as_ref()).effects;
    let changeling = match draft.edition {
        Edition::SR5 => metagenic_limit(&draft.qualities, &effects).is_some(),
        Edition::SR4 | Edition::SR6 => false,
    };
    let out = |q: &&Quality| is_free(q, &effects) || (changeling && q.metagenic);
    Uncounted {
        ids: draft
            .qualities
            .iter()
            .filter(out)
            .map(|q| q.id.clone())
            .collect(),
        points: [QualityType::Positive, QualityType::Negative].map(|kind| allowance(draft, kind)),
    }
}

/// SR5: what is wrong with the special modifications of the character's weapons.
pub fn special_modifications(base: &CharacterBase) -> Option<Said> {
    match base.edition {
        Edition::SR5 => {}
        Edition::SR4 | Edition::SR6 => return None,
    }
    fn needed(items: &[OwnedItem]) -> i32 {
        let one = |i: &OwnedItem| {
            let own = i.data.pointer("/required/oneof/specialmodificationlimit");
            let own = own.and_then(Value::as_str).and_then(|n| n.parse().ok());
            needed(&i.children).saturating_add(own.unwrap_or(0))
        };
        items.iter().map(one).fold(0, i32::saturating_add)
    }
    let needed = needed(&base.items);
    if needed == 0 {
        return None;
    }
    let effects = sheet::effects_of(base, &|tag, _| tag == "specialmodificationlimit");
    let allowed = total(&effects, EffectKind::SpecialModifications, base.edition) as i32;
    (needed > allowed).then(|| {
        say!("Special modifications count for {needed}, and the character's qualities allow {allowed}", needed, allowed)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::build::{BuildMethod, BuildSettings};
    use crate::rules::{sr4_bp, sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn quality(name: &str, cost: i32, bonus: Value) -> Quality {
        Quality {
            id: name.to_string(),
            name: name.to_string(),
            cost,
            data: Some(json!({"id": format!("id-{name}"), "bonus": bonus})),
            ..Default::default()
        }
    }

    fn item(kind: &str, data: Value) -> OwnedItem {
        OwnedItem {
            kind: kind.to_string(),
            name: "Thing".to_string(),
            data,
            ..Default::default()
        }
    }

    #[test]
    fn an_implant_switches_a_quality_off() {
        for named in [json!("Fast"), json!(["x", "id-Fast"])] {
            let mut c = base(Edition::SR5);
            c.qualities = vec![quality("Fast", 5, json!({"dodge": "3"}))];
            let dodge = |c: &CharacterBase| {
                let sheet = sheet::compute(c, None);
                (
                    total(&sheet.effects, EffectKind::Dodge, Edition::SR5),
                    sheet.unapplied,
                )
            };
            assert_eq!(dodge(&c), (3.0, vec![]));
            let data = json!({"bonus": {"disablequality": named}});
            c.items = vec![item("bioware/biowares", data)];
            let (now, why) = dodge(&c);
            assert_eq!(now, 0.0);
            assert_eq!(why, ["Fast: switched off by Thing"]);
            c.items[0].equipped = false;
            assert_eq!(dodge(&c).0, 3.0);
        }
    }

    #[test]
    fn some_qualities_come_free_with_others() {
        let mut c = base(Edition::SR5);
        c.qualities = vec![quality("Mentor Spirit", 5, json!({}))];
        let karma = |c: &CharacterBase| {
            let mut draft = c.as_draft();
            draft.build = Some(BuildSettings {
                method: BuildMethod::Karma,
                ..BuildSettings::standard(Edition::SR5)
            });
            let budget = SR5Rules.budget(&draft);
            budget.iter().find(|l| l.key == "karma").unwrap().spent
        };
        let without = karma(&base(Edition::SR5));
        assert_eq!(karma(&c) - without, 5);
        let way = json!({"freequality": "id-Mentor Spirit"});
        c.qualities.push(quality("A Way", 20, way));
        assert_eq!(karma(&c) - without, 20);
    }

    #[test]
    fn a_changeling_of_sr4_has_points_for_free() {
        let mut draft = base(Edition::SR4).as_draft();
        let free = json!({"freepositivequalities": "10", "freenegativequalities": "-5"});
        let mut bad = quality("Bad", 15, json!({}));
        bad.quality_type = QualityType::Negative;
        draft.qualities = vec![
            quality("Changeling", 5, free),
            quality("Good", 20, json!({})),
            bad,
        ];
        let points = |kind, limited| sr4_bp::quality_points(&draft, kind, limited);
        assert_eq!(points(QualityType::Positive, true), 15);
        assert_eq!(points(QualityType::Negative, true), 10);
        assert_eq!(sr4_bp::cost_qualities(&draft), 5);
    }

    #[test]
    fn special_modifications_need_a_quality() {
        let mut c = base(Edition::SR5);
        let need = |n: &str| json!({"required": {"oneof": {"specialmodificationlimit": n}}});
        let mut gun = item("weapons/weapons", json!({}));
        gun.children = vec![item("weapons/accessories", need("2"))];
        c.items = vec![gun];
        assert!(special_modifications(&c).unwrap().contains("allow 0"));
        c.qualities = vec![quality("S", 5, json!({"specialmodificationlimit": "2"}))];
        assert_eq!(special_modifications(&c), None);
        c.items[0]
            .children
            .push(item("weapons/accessories", need("1")));
        assert!(special_modifications(&c).is_some());
    }
}
