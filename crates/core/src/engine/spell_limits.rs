//! Which spells and metamagics a character's talent, tradition and qualities allow, and what
//! learning them costs in play.

use crate::model::said::{Said, name, names};
use crate::say;
use serde_json::Value;

use super::effects::{Effect, EffectKind};
use super::{arts, magic};
use crate::ledger::events::LedgerEvent;
use crate::model::rule_table::Rule;
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    edition::Edition,
    magic::{MagicTradition, Spell},
};

const RITUALS: &str = "Rituals";
const LESSONS: [&str; 2] = ["metamagic/metamagics", "metamagic/arts"];

/// What an adept without the quality of that name may learn: rituals that aren't spells.
fn adept(base: &CharacterBase) -> bool {
    match base.edition {
        Edition::SR5 => base.magic_tradition == Some(MagicTradition::Adept),
        Edition::SR4 | Edition::SR6 => false,
    }
}

fn named(effects: &[Effect], kind: EffectKind) -> impl Iterator<Item = &str> {
    let all = effects.iter().filter(move |e| e.kind == kind);
    all.map(|e| e.name.as_str())
}

/// Whether an apprentice's quality says which spells and which spirits it is for.
pub fn kind_chosen(base: &CharacterBase) -> bool {
    let mut own = base.qualities.iter();
    let own = own.find(|q| MagicTradition::of_quality(&q.name) == Some(MagicTradition::Apprentice));
    // The quality comes with the talent; until it is there, nothing can be chosen.
    own.is_none_or(|q| {
        let picked = q.choice.split(',').filter(|part| !part.trim().is_empty());
        picked.count() > 1
    })
}

/// Whether the character can learn a spell of this category, range and descriptors.
pub fn allows(
    base: &CharacterBase,
    effects: &[Effect],
    category: &str,
    range: &str,
    descriptors: &str,
) -> bool {
    let is = |kind, value: &str| named(effects, kind).any(|name| name == value);
    if is(EffectKind::SpellCategoryAllowed, category) || is(EffectKind::SpellRangeAllowed, range) {
        return true;
    }
    let ruled_out = match base
        .magic_tradition
        .filter(|_| base.edition == Edition::SR5)
    {
        Some(MagicTradition::AspectedSorcery) => category == "Enchantments",
        // Which kind it can learn is a choice, and until that is made there is none.
        Some(MagicTradition::Apprentice) => {
            category == "Enchantments"
                || named(effects, EffectKind::OnlySpellCategory)
                    .next()
                    .is_none()
        }
        Some(MagicTradition::AspectedEnchanting | MagicTradition::Enchanter) => category == RITUALS,
        Some(
            MagicTradition::AspectedConjuring | MagicTradition::Explorer | MagicTradition::Aware,
        ) => true,
        Some(
            MagicTradition::Magician
            | MagicTradition::Adept
            | MagicTradition::MysticAdept
            | MagicTradition::AlternateMystic
            | MagicTradition::Technomancer,
        )
        | None => false,
    };
    if ruled_out {
        return false;
    }
    let adept = adept(base);
    let mut barred = named(effects, EffectKind::SpellDescriptorBlocked);
    if barred.any(|one| descriptors.contains(one)) || (adept && descriptors.contains("Spell")) {
        return false;
    }
    let mut only: Vec<&str> = named(effects, EffectKind::OnlySpellCategory).collect();
    only.extend(adept.then_some(RITUALS));
    only.is_empty() || only.contains(&category)
}

pub fn allows_entry(base: &CharacterBase, effects: &[Effect], spell: &Value) -> bool {
    let field = |key: &str| spell[key].as_str().unwrap_or_default();
    let (category, range) = (field("category"), field("range"));
    allows(base, effects, category, range, field("descriptor"))
}

fn allows_spell(base: &CharacterBase, effects: &[Effect], spell: &Spell) -> bool {
    let (range, descriptors) = (&spell.range, &spell.descriptors);
    allows(base, effects, spell.category.name(), range, descriptors)
}

/// The only metamagics a tradition teaches at some grades.
pub fn metamagics(effects: &[Effect]) -> Vec<(i32, String)> {
    let all = effects
        .iter()
        .filter(|e| e.kind == EffectKind::OnlyMetamagic);
    all.map(|e| (e.value as i32, e.name.clone())).collect()
}

fn metamagic_allowed(effects: &[Effect], grade: i32, name: &str) -> Result<(), Said> {
    let all = metamagics(effects).into_iter();
    let taught: Vec<String> = all.filter(|(g, _)| *g == grade).map(|(_, n)| n).collect();
    match taught.is_empty() || taught.iter().any(|n| n == name) {
        true => Ok(()),
        false => Err(say!(
            "At grade {grade} the tradition teaches only {names}",
            grade,
            names = names(LESSONS[0], taught)
        )),
    }
}

/// SR4 allows as many metamagics as Magic and the initiate grade together (Street Magic p. 52).
/// Those known already stay when Magic goes down.
fn room_for_metamagic(c: &ComputedCharacter) -> Result<(), Said> {
    let grade = c.base.purchases.initiations.len();
    let most = usize::from(c.computed_attributes.magic.unwrap_or(0)) + grade;
    let known = magic::lessons(&c.base, LESSONS[0]).count();
    match c.base.edition != Edition::SR4 || known < most {
        true => Ok(()),
        false => Err(say!(
            "Magic and the initiate grade allow {most} metamagics",
            most
        )),
    }
}

/// Spells and metamagics the character has and couldn't have learned.
pub fn problems(c: &ComputedCharacter) -> Vec<(&'static str, Said)> {
    let mut out = vec![];
    let own = c.base.spells.iter().filter(|s| !s.free);
    for spell in own.filter(|s| !allows_spell(&c.base, &c.effects, s)) {
        let message = say!(
            "{name} isn't a spell this character can learn",
            name = name("spells/spells", &spell.name)
        );
        out.push(("spells", message));
    }
    for item in magic::lessons(&c.base, LESSONS[0]) {
        if let Err(problem) = metamagic_allowed(&c.effects, item.rating, &item.name) {
            out.push((
                "initiations",
                say!(
                    "{name}: {problem}",
                    name = name(&item.kind, &item.name),
                    problem
                ),
            ));
        }
    }
    out
}

/// The price of a spell, metamagic, art or enhancement learned in play. None: the event is about
/// something else. `c.magic` must be filled in.
/// Karma for learning a spell now. SR6 has its own.
pub fn price(c: &ComputedCharacter, spell: &Spell) -> i32 {
    let [plain, ritual, preparation] = c.magic.new_spell;
    match (spell.alchemical, spell.category.name()) {
        (true, _) => preparation,
        (false, RITUALS) => ritual,
        (false, _) => plain,
    }
}

pub(super) fn check(c: &ComputedCharacter, event: &LedgerEvent) -> Result<Option<i32>, Said> {
    let (what, right, says) = match event {
        LedgerEvent::SpellLearned { spell, karma_cost } => {
            if !allows_spell(&c.base, &c.effects, spell) {
                return Err(say!(
                    "{name} isn't a spell this character can learn",
                    name = name("spells/spells", &spell.name)
                ));
            }
            let data = spell.data.as_ref().unwrap_or(&Value::Null);
            let right = match spell.free && arts::brings(&c.base, data) {
                true => 0,
                false => price(c, spell),
            };
            (name("spells/spells", &spell.name), right, *karma_cost)
        }
        LedgerEvent::ItemAcquired { item, karma, .. } => {
            let right = match item.kind.as_str() {
                magic::ENHANCEMENT => c.base.rules().get(Rule::EnhancementKarma),
                kind if LESSONS.contains(&kind) => {
                    if kind == LESSONS[0] {
                        metamagic_allowed(&c.effects, item.rating, &item.name)?;
                        room_for_metamagic(c)?;
                    }
                    if arts::came_along(item) {
                        arts::check(&c.base, &item.kind, &item.name, &item.data)?;
                    }
                    let known = LESSONS.map(|kind| magic::lessons(&c.base, kind).count());
                    let grades = c.base.purchases.initiations.len();
                    match arts::came_along(item) || known.iter().sum::<usize>() < grades {
                        true => 0,
                        false => c.base.rules().get(Rule::MetamagicKarma),
                    }
                }
                _ => return Ok(None),
            };
            (name(&item.kind, &item.name), right, *karma)
        }
        _ => return Ok(None),
    };
    match right == says {
        true => Ok(Some(right)),
        false => Err(say!(
            "{name} costs {karma} karma",
            name = what,
            karma = right
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{items::OwnedItem, qualities::Quality};
    use crate::rules::{sr5::SR5Rules, traits::CharacterRules};
    use serde_json::json;

    fn with(bonus: Value, choice: &str) -> ComputedCharacter {
        let mut c = base(Edition::SR5);
        c.attributes.magic = Some(5);
        c.magic_tradition = Some(MagicTradition::Magician);
        c.qualities = vec![Quality {
            name: "Q".to_string(),
            choice: choice.to_string(),
            data: Some(json!({ "bonus": bonus })),
            ..Default::default()
        }];
        now(c)
    }

    fn now(c: CharacterBase) -> ComputedCharacter {
        let mut now = SR5Rules.apply_improvements(&c, &[]);
        now.magic = magic::of(&now);
        now
    }

    fn can(c: &ComputedCharacter, category: &str, range: &str, descriptors: &str) -> bool {
        allows(&c.base, &c.effects, category, range, descriptors)
    }

    #[test]
    fn talents_and_traditions_limit_spells() {
        let c = with(json!({}), "");
        assert!(can(&c, "Combat", "LOS", ""));

        let c = with(json!({"limitspellcategory": ""}), "Health");
        assert!(can(&c, "Health", "T", "") && !can(&c, "Combat", "LOS", ""));
        let c = with(json!({"limitspellcategory": ["Combat", "Health"]}), "");
        assert!(can(&c, "Health", "T", "") && can(&c, "Combat", "LOS", ""));
        assert!(!can(&c, "Illusion", "LOS", ""));

        let hedge = json!({"allowspellcategory": "Rituals",
            "limitspellcategory": {"@exclude": "Rituals"}});
        let c = with(hedge, "Illusion");
        assert!(can(&c, "Rituals", "Special", "Spell") && can(&c, "Illusion", "LOS", ""));
        assert!(!can(&c, "Combat", "LOS", ""));
    }

    #[test]
    fn adepts_learn_rituals_and_some_learn_touch_spells() {
        let quality = json!({"limitspellcategory": "Rituals", "blockspelldescriptor": "Spell"});
        for bonus in [quality, json!({})] {
            let mut c = with(bonus, "").base;
            c.magic_tradition = Some(MagicTradition::Adept);
            let c = now(c);
            assert!(can(&c, "Rituals", "Special", "Anchored"));
            assert!(!can(&c, "Rituals", "Special", "Spell"));
            assert!(!can(&c, "Health", "T", ""));
        }
        let mut c = with(json!({"allowspellrange": ["T", "T (A)"]}), "").base;
        c.magic_tradition = Some(MagicTradition::Adept);
        let c = now(c);
        assert!(can(&c, "Health", "T", "") && !can(&c, "Combat", "LOS", ""));
    }

    #[test]
    fn lessons_have_a_price() {
        let taught =
            json!({"metamagiclimit": {"metamagic": {"$text": "Centering", "@grade": "1"}}});
        let mut c = with(taught, "").base;
        let learn = |c: &CharacterBase, name: &str, grade, karma| {
            let item = OwnedItem {
                kind: LESSONS[0].to_string(),
                name: name.to_string(),
                rating: grade,
                ..Default::default()
            };
            let event = LedgerEvent::ItemAcquired {
                item: Box::new(item.clone()),
                parent_id: None,
                nuyen: 0,
                karma,
            };
            check(&now(c.clone()), &event).map(|_| item)
        };
        assert!(
            learn(&c, "Centering", 1, 0)
                .unwrap_err()
                .contains("15 karma")
        );
        c.purchases.initiations = vec![Default::default(); 2];
        assert!(
            learn(&c, "Masking", 1, 0)
                .unwrap_err()
                .contains("only Centering")
        );
        assert!(
            learn(&c, "Centering", 1, 15)
                .unwrap_err()
                .contains("0 karma")
        );
        c.items = vec![learn(&c, "Centering", 1, 0).unwrap()];
        c.items.push(learn(&c, "Masking", 2, 0).unwrap());
        assert!(learn(&c, "Shielding", 2, 0).is_err());
        assert!(learn(&c, "Shielding", 2, 15).is_ok());
        assert_eq!(problems(&now(c.clone())), []);
        c.items[1].rating = 1;
        assert_eq!(problems(&now(c)).len(), 1);
    }

    #[test]
    fn a_spell_costs_what_it_costs() {
        let c = with(json!({}), "");
        let learn = |karma_cost| LedgerEvent::SpellLearned {
            spell: Box::default(),
            karma_cost,
        };
        assert_eq!(check(&c, &learn(5)), Ok(Some(5)));
        assert!(check(&c, &learn(0)).is_err());
    }
}
