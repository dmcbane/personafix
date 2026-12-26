//! The Infected: what the virus makes of a character. Companion p. 104-114.
//!
//! The quality keeps what was picked for it, so the changes can be worked out again at any time.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    data::{QualityRules, entry, is, rules},
    requirements::{Findings, awakened},
};
use crate::engine::sr6::{ATTRIBUTES, attribute, range};
use crate::engine::sr6_gear::essence;
use crate::engine::sr6_magic::grades;
use crate::model::{
    attributes::RacialLimits,
    character::CharacterBase,
    items::OwnedItem,
    magic::MagicTradition,
    qualities::Quality,
    said::{self, Said, word},
    skills::KnowledgeSkill,
};
use crate::say;

/// Points for the physical attributes, and as many for the mental ones.
const FREE_POINTS: usize = 2;
/// Essence that one of strains II and III has at most.
const CARRIER_ESSENCE: i32 = 500;
/// What the first strain leaves.
const FIRST_ESSENCE: i32 = 100;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Infection {
    /// As printed: "I", "Ia", "II" or "III".
    pub strain: String,
    /// Added to the attributes after the free points.
    pub attributes: BTreeMap<String, i32>,
    /// Essence can be drained up to this many times the usual maximum.
    pub most_essence: i32,
    /// Months in which a point of Essence goes.
    pub months: i32,
    /// Ids of powers of which one is free.
    pub free: Vec<String>,
    /// Ids of powers that can be bought in play.
    pub optional: Vec<String>,
    /// Magic it brings: "Magician" or "Adept". "": only the attribute.
    pub awakens: String,
    /// Added to the price of those who had magic.
    pub if_awakened: i32,
    /// Other metatypes that can have it, and what that adds to the price.
    pub others: Vec<String>,
    pub others_karma: i32,
    /// Ids of the qualities that it ends.
    pub ends: Vec<String>,
}

impl Infection {
    /// It lives on the Essence of others.
    fn drains(&self) -> bool {
        self.strain.starts_with("I") && !self.strain.starts_with("II")
    }
}

/// What the player chose, saved in the quality's data as `picks`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default, deny_unknown_fields)]
pub struct InfectedPicks {
    /// Fields of the attributes that get the free points.
    pub physical: Vec<String>,
    pub mental: Vec<String>,
    /// Id of the free power.
    pub power: String,
    /// The magic it had before. None: none.
    pub was: Option<MagicTradition>,
    /// Hundredths, for those who drain it. None: what the infection left.
    pub essence: Option<i32>,
}

/// An augmentation that was there when the virus came, and what the virus does to it (p. 105).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AtRisk {
    pub id: String,
    pub name: String,
    pub rating: i32,
    pub harm: Harm,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Harm {
    /// It drops by a point of its rating.
    Worse,
    Lost,
    /// A test decides whether the body keeps it.
    #[default]
    Test,
    /// The body doesn't keep it.
    Rejected,
}

/// The grade that the virus leaves alone.
const SAFE: &str = "Deltaware";
/// Where the quality keeps the ids of what was there. Only while events are replayed.
const CARRIED: &str = "carried";

/// How the sheet shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InfectedSheet {
    pub id: String,
    pub name: String,
    pub strain: String,
    /// Hundredths: what there is before augmentations, and the most there can be. None: it isn't
    /// drained.
    pub essence: Option<(i32, i32)>,
    pub months: i32,
    /// Ids of the powers it can still buy.
    pub optional: Vec<String>,
    /// Those that are still there, if the infection came in play.
    pub at_risk: Vec<AtRisk>,
    /// Dice for whether the body keeps an augmentation: Body and whole points of Essence.
    pub acceptance: i32,
}

pub struct Infected<'a> {
    pub quality: &'a Quality,
    pub infection: Infection,
    pub picks: InfectedPicks,
}

fn picks(q: &Quality) -> Result<InfectedPicks, Said> {
    match q.data.as_ref().and_then(|d| d.get("picks")) {
        None => Ok(InfectedPicks::default()),
        Some(p) => InfectedPicks::deserialize(p).map_err(|e| {
            say!(
                "{name}: what was picked can't be read: {problem}",
                name = said::name("qualities/qualities", &q.name),
                problem = e.to_string()
            )
        }),
    }
}

/// None: this quality doesn't infect, or can't be read, which is among the findings.
pub fn read(q: &Quality) -> Option<Infected<'_>> {
    Some(Infected {
        quality: q,
        infection: rules(q).ok()?.infection?,
        picks: picks(q).ok()?,
    })
}

pub fn of(qualities: &[Quality]) -> Option<Infected<'_>> {
    qualities.iter().find_map(read)
}

fn code(field: &str) -> String {
    field.chars().take(3).collect()
}

impl Infected<'_> {
    /// Highest rating of an attribute for someone of this metatype. None: that of the metatype.
    pub fn maximum(&self, metatype: &str, field: &str) -> Option<i32> {
        let all = &self.quality.data.as_ref()?["infectedMaximums"];
        let most = all[metatype][code(field)].as_i64()?;
        i32::try_from(most).ok()
    }

    /// What it adds to an attribute.
    pub fn change(&self, field: &str) -> i32 {
        let picked = self.picks.physical.iter().chain(&self.picks.mental);
        let points = picked.take(2 * FREE_POINTS).filter(|p| *p == field);
        points.count() as i32 + self.infection.attributes.get(field).copied().unwrap_or(0)
    }

    /// What it does to Magic, for someone who has this much of it.
    fn change_magic(&self, before: Option<u8>) -> i32 {
        match before.unwrap_or(0) {
            0 => 1,
            _ if self.infection.drains() => 0,
            _ => -1,
        }
    }

    /// Before augmentations, in hundredths.
    fn essence(&self) -> i32 {
        match self.infection.drains() {
            true => self.picks.essence.unwrap_or(FIRST_ESSENCE),
            false => CARRIER_ESSENCE,
        }
    }

    pub fn most_essence(&self) -> Option<i32> {
        let times = self.infection.most_essence.clamp(1, 10);
        self.infection.drains().then_some(600 * times)
    }

    /// The magic someone has who had this before.
    pub fn talent(&self, before: Option<MagicTradition>) -> Option<MagicTradition> {
        use MagicTradition::*;
        match (self.infection.awakens.as_str(), before) {
            (_, Some(Technomancer)) => None,
            ("Magician", None) => Some(Magician),
            ("Adept", None) => Some(Adept),
            ("Magician", Some(Adept)) | ("Adept", Some(Magician)) => Some(MysticAdept),
            ("Adept", Some(t)) if t.aspect().is_some() => Some(MysticAdept),
            (_, before) => before,
        }
    }
}

/// Karma for becoming one, which play doesn't double (p. 105).
pub fn price(q: &Quality, metatype: &str, talent: Option<MagicTradition>) -> Result<i32, Said> {
    let printed = q.data.as_ref().map(|d| &d["karma"]);
    let printed = printed.and_then(|k| {
        let number = k.as_i64().or_else(|| k.as_str()?.parse().ok());
        i32::try_from(number?).ok()
    });
    let printed = printed.ok_or_else(|| {
        say!(
            "{name}: it has no price",
            name = said::name("qualities/qualities", &q.name)
        )
    })?;
    let infection = rules(q)?.infection.unwrap_or_default();
    let magic = match awakened(talent) {
        true => infection.if_awakened,
        false => 0,
    };
    let other = match infection.others.iter().any(|m| m == metatype) {
        true => infection.others_karma,
        false => 0,
    };
    Ok(printed + magic + other)
}

/// The same in play, less what the qualities cost that it ends (p. 106).
pub fn price_in_play(base: &CharacterBase, q: &Quality) -> Result<i32, Said> {
    let ends = rules(q)?.infection.unwrap_or_default().ends;
    let own = base.qualities.iter().filter(|q| !q.free);
    let ended = own.filter(|q| ends.iter().any(|e| e == entry(q)));
    let refund: i32 = ended.map(|q| q.cost.max(0)).sum();
    Ok(price(q, base.metatype.name(), base.magic_tradition)? - refund)
}

/// Magic of a new character before the infection, which its priority has to allow.
pub fn first_talent(qualities: &[Quality], now: Option<MagicTradition>) -> Option<MagicTradition> {
    of(qualities).map_or(now, |i| i.picks.was)
}

/// Levels that a new character has or lacks because of the infection.
pub fn change(qualities: &[Quality], limits: &RacialLimits, field: &str) -> i32 {
    let Some(infected) = of(qualities) else {
        return 0;
    };
    match field {
        "magic" => {
            let had = awakened(infected.picks.was) || innate_magic(limits) > 0;
            infected.change_magic(had.then_some(1))
        }
        _ => infected.change(field),
    }
}

/// Magic that every member of a species has, magician or not (p. 92).
pub fn innate_magic(limits: &RacialLimits) -> u8 {
    let bonus = limits.bonus.as_ref();
    let least = bonus.and_then(|b| b["magic"][0].as_u64()).unwrap_or(0);
    u8::try_from(least).unwrap_or(0)
}

/// The Essence before augmentations. None: as usual.
pub fn full_essence(base: &CharacterBase) -> Option<i32> {
    of(&base.qualities).map(|i| i.essence())
}

pub fn lives_on_essence(base: &CharacterBase) -> bool {
    of(&base.qualities).is_some_and(|i| i.infection.drains())
}

/// What there is and the most there can be, for those who drain it. What augmentations and the like
/// take only lowers the most (p. 106).
pub fn store(base: &CharacterBase, lost: i32) -> Option<(i32, i32)> {
    let infected = of(&base.qualities)?;
    let most = (infected.most_essence()? - lost).max(0);
    Some((infected.essence().min(most), most))
}

/// Augmentations with everything that was fitted later.
fn ware(items: &[OwnedItem]) -> Vec<&OwnedItem> {
    let mut out = vec![];
    for item in items {
        if item.is_ware() && !item.included {
            out.push(item);
        }
        out.extend(ware(&item.children));
    }
    out
}

/// Whether it was there before the virus.
pub fn was_carried(base: &CharacterBase, id: &str) -> bool {
    let all = base.qualities.iter().filter_map(|q| q.data.as_ref());
    let mut carried = all.filter_map(|d| d[CARRIED].as_array()).flatten();
    carried.any(|c| c == id)
}

fn at_risk(base: &CharacterBase) -> Vec<AtRisk> {
    let mends = base.qualities.iter().filter_map(|q| rules(q).ok());
    let mends = mends.into_iter().any(|r| !r.only_grade.is_empty());
    let all = ware(&base.items).into_iter();
    let harmed = all.filter(|i| was_carried(base, &i.id)).filter_map(|i| {
        let safe = i.grade.as_ref().is_some_and(|g| g.name == SAFE);
        let harm = match i.file() {
            // A body that mends itself keeps nothing else (core p. 227).
            _ if mends && !safe => Harm::Rejected,
            "bioware" if i.rating > 1 => Harm::Worse,
            "bioware" => Harm::Lost,
            _ if safe => return None,
            _ => Harm::Test,
        };
        Some(AtRisk {
            id: i.id.clone(),
            name: i.label(),
            rating: i.rating,
            harm,
        })
    });
    harmed.collect()
}

/// How much of Magic can't be used while there is this little Essence (p. 106).
pub fn magic_out_of_reach(base: &CharacterBase, essence: i32) -> u8 {
    if !lives_on_essence(base) {
        return 0;
    }
    let grade = base.purchases.initiations.len() as i32;
    let magic = i32::from(base.attributes.magic.unwrap_or(0));
    (magic - essence.max(0) / 100 - grade).clamp(0, 255) as u8
}

/// The virus takes over in play. The quality is among the character's already.
pub fn begin(base: &mut CharacterBase, q: &Quality) {
    let Some(infected) = read(q) else { return };
    let metatype = base.metatype.name().to_string();
    let usual = base.racial_limits.clone();
    let a = &mut base.attributes;
    for (field, value) in [
        ("body", &mut a.body),
        ("agility", &mut a.agility),
        ("reaction", &mut a.reaction),
        ("strength", &mut a.strength),
        ("willpower", &mut a.willpower),
        ("logic", &mut a.logic),
        ("intuition", &mut a.intuition),
        ("charisma", &mut a.charisma),
    ] {
        let traits = crate::engine::sr6::Traits::of(&base.qualities);
        let most = match (&usual, infected.maximum(&metatype, field)) {
            (Some(limits), _) => traits.attribute_range(limits, field).1,
            (None, Some(most)) => most,
            (None, None) => 255,
        };
        let now = i32::from(*value) + infected.change(field);
        *value = now.min(most).clamp(1, 255) as u8;
    }
    let emerged = base.magic_tradition == Some(MagicTradition::Technomancer);
    if emerged {
        lose_resonance(base);
    }
    let magic = base.attributes.magic;
    let now = i32::from(magic.unwrap_or(0)) + infected.change_magic(magic);
    base.attributes.magic = Some(now.clamp(0, 255) as u8);
    base.magic_tradition = infected.talent(base.magic_tradition);
    let carried: Vec<String> = ware(&base.items).iter().map(|i| i.id.clone()).collect();
    let own = base.qualities.iter_mut().find(|own| own.id == q.id);
    if let Some(Value::Object(data)) = own.and_then(|own| own.data.as_mut()) {
        data.insert(CARRIED.to_string(), carried.into());
    }
    let ends = &infected.infection.ends;
    base.qualities
        .retain(|q| !ends.iter().any(|e| e == entry(q)));
}

/// Its skills are only something to know about now (p. 106).
fn lose_resonance(base: &mut CharacterBase) {
    base.attributes.resonance = None;
    base.complex_forms.clear();
    base.purchases.submersions.clear();
    base.items
        .retain(|i| !["echoes", "streams"].contains(&i.file()));
    let (lost, kept) = std::mem::take(&mut base.skills)
        .into_iter()
        .partition(|s| s.linked_attribute == "RES");
    base.skills = kept;
    let lost: Vec<crate::model::skills::Skill> = lost;
    base.knowledge_skills
        .extend(lost.into_iter().map(|s| KnowledgeSkill {
            name: s.name,
            category: "Knowledge".to_string(),
            rating: 1,
            ..Default::default()
        }));
}

/// Another amount of Essence, by draining it or by not doing so.
pub fn drain(base: &mut CharacterBase, now: i32) -> Result<(), Said> {
    let found = base.qualities.iter().position(|q| read(q).is_some());
    let at = found.ok_or_else(|| say!("Only the Infected live on Essence"))?;
    let infected =
        read(&base.qualities[at]).ok_or_else(|| say!("Only the Infected live on Essence"))?;
    let most = infected.most_essence();
    let most = most.ok_or_else(|| {
        say!(
            "{name} drains no Essence",
            name = said::name("qualities/qualities", &infected.quality.name)
        )
    })?;
    if !(0..=most).contains(&now) {
        let most = f64::from(most) / 100.0;
        return Err(say!("Essence goes from 0 to {most}", most));
    }
    let mut picks = infected.picks.clone();
    picks.essence = Some(now);
    let picks = serde_json::to_value(picks).map_err(|e| Said::untranslated(e.to_string()))?;
    if let Some(Value::Object(data)) = &mut base.qualities[at].data {
        data.insert("picks".to_string(), picks);
    }
    Ok(())
}

pub(super) fn check(base: &CharacterBase, creation: bool, out: &mut Findings) {
    let mut error = |problem: Said| out.errors.push(problem);
    let read_rules = |q: &Quality| -> QualityRules { rules(q).unwrap_or_default() };
    let all: Vec<&Quality> = base.qualities.iter().collect();
    let infecting: Vec<&&Quality> = all
        .iter()
        .filter(|q| read_rules(q).infection.is_some())
        .collect();
    let powers = all.iter().filter(|q| read_rules(q).infected_power);
    let Some(q) = infecting.first() else {
        for power in powers {
            error(say!(
                "{name}: only the Infected have it",
                name = power.said()
            ));
        }
        return;
    };
    if infecting.len() > 1 {
        error(say!("There can only be one kind of infection"));
    }
    if let Err(problem) = picks(q) {
        return error(problem);
    }
    let Some(infected) = read(q) else { return };
    let (infection, name) = (&infected.infection, &q.name);
    let metatype = base.metatype.name();
    let known = q.data.as_ref().map(|d| &d["infectedMaximums"]);
    let usual = known.is_some_and(|k| k.get(metatype).is_some());
    if !usual && !infection.others.iter().any(|m| m == metatype) {
        error(say!(
            "{name}: the virus does something else to {metatype}",
            name = said::name("qualities/qualities", name),
            metatype = said::name("metatypes/metatypes", metatype)
        ));
    }
    let spent = |picked: &[String], at: std::ops::Range<usize>| {
        let fits = |p: &String| ATTRIBUTES[at.clone()].iter().any(|a| a.0 == p);
        picked.len() == FREE_POINTS && picked.iter().all(fits)
    };
    if !spent(&infected.picks.physical, 0..4) {
        error(say!(
            "{name}: choose where its {points} physical points go",
            name = said::name("qualities/qualities", name),
            points = FREE_POINTS
        ));
    }
    if !spent(&infected.picks.mental, 4..8) {
        error(say!(
            "{name}: choose where its {points} mental points go",
            name = said::name("qualities/qualities", name),
            points = FREE_POINTS
        ));
    }
    let free = &infected.picks.power;
    if free.is_empty() != infection.free.is_empty()
        || !free.is_empty() && !infection.free.contains(free)
    {
        error(say!(
            "{name}: choose its free power",
            name = said::name("qualities/qualities", name)
        ));
    }
    for power in powers.filter(|p| !p.free) {
        if creation {
            error(say!(
                "{name}: such powers come in play",
                name = power.said()
            ));
        }
        if !infection.optional.iter().any(|o| o == entry(power)) {
            error(say!(
                "{name}: not a power of {infection}",
                name = power.said(),
                infection = said::name("qualities/qualities", name)
            ));
        }
    }
    if creation {
        let Some(magic) = base.attributes.magic else {
            return error(say!(
                "{name}: it has Magic",
                name = said::name("qualities/qualities", name)
            ));
        };
        let most = CARRIER_ESSENCE / 100;
        if !infection.drains() && i32::from(magic) > most {
            error(say!(
                "{name}: Magic can be {most} at most",
                name = said::name("qualities/qualities", name),
                most
            ));
        }
        if infected.talent(infected.picks.was) != base.magic_tradition {
            error(say!(
                "{name}: its magic doesn't fit the talent",
                name = said::name("qualities/qualities", name)
            ));
        }
        if infected.picks.was == Some(MagicTradition::Technomancer) {
            error(say!("The virus doesn't go with Resonance"));
        }
        let limits = base.racial_limits.as_ref();
        for (field, _, label) in ATTRIBUTES {
            let Some(limits) = limits else { break };
            let karma = base.purchases.attribute_karma.get(field).copied();
            let value = attribute(&base.attributes, field).unwrap_or(0);
            let before = i32::from(value) - i32::from(karma.unwrap_or(0)) - infected.change(field);
            let most = i32::from(range(limits, field).1);
            if before > most {
                error(say!(
                    "{name}: before it, {label} can only be raised to {most}",
                    name = said::name("qualities/qualities", name),
                    label = word(label),
                    most
                ));
            }
        }
        if infected.picks.essence.is_some() {
            error(say!(
                "{name}: Essence is drained in play",
                name = said::name("qualities/qualities", name)
            ));
        }
    }
    for q in all
        .iter()
        .filter(|q| infection.ends.iter().any(|e| e == entry(q)))
    {
        let problem = say!(
            "{name}: {infection} rules it out",
            name = q.said(),
            infection = said::name("qualities/qualities", name)
        );
        match q.free {
            true => out.warnings.push(problem),
            false => out.errors.push(problem),
        }
    }
}

/// The most Essence there can be now. None: it isn't drained.
pub fn most_now(base: &CharacterBase) -> Option<i32> {
    store(base, essence::lost(base)).map(|(_, most)| most)
}

pub fn sheet(base: &CharacterBase) -> Option<InfectedSheet> {
    let infected = of(&base.qualities)?;
    let most = infected.most_essence();
    let has = |id: &String| base.qualities.iter().any(|q| entry(q) == id);
    let mut optional = infected.infection.optional.clone();
    // Some can be bought again and again.
    let again = |id: &String| {
        let own = base.qualities.iter().find(|q| entry(q) == id);
        own.is_some_and(|q| is(q, "perLevel"))
    };
    optional.retain(|id| !has(id) || again(id));
    let essence = base.essence().essence.0.max(0);
    let left = essence / 100;
    Some(InfectedSheet {
        at_risk: at_risk(base),
        acceptance: i32::from(base.attributes.body) + left,
        id: infected.quality.id.clone(),
        name: infected.quality.name.clone(),
        strain: infected.infection.strain.clone(),
        essence: most.map(|_| (essence, most_now(base).unwrap_or(0))),
        months: infected.infection.months,
        optional,
    })
}

/// Without Magic, only the powers of the body are left (p. 106).
pub fn has_lost_magic(base: &CharacterBase) -> bool {
    of(&base.qualities).is_some() && grades::magic(base) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        sr6,
        sr6_arts::{check as allowed, price as price_of},
        sr6_learning,
    };
    use crate::ledger::{events::LedgerEvent, projection::project};
    use crate::model::{
        attributes::Metatype,
        character::{CharacterDraft, ComputedCharacter},
        items::{Grade, OwnedItem},
    };
    use crate::rules::{sr6::SR6Rules, sr6_creation::tests::blank, traits::CharacterRules};
    use serde_json::json;

    /// An invented infection: strain, then the rest of its rules.
    fn rot(strain: &str, more: Value) -> Quality {
        let mut infection = json!({"strain": strain, "attributes": {"logic": -1}});
        for (field, value) in more.as_object().unwrap() {
            infection[field] = value.clone();
        }
        Quality {
            id: "rot".to_string(),
            name: "Rot".to_string(),
            cost: 9,
            data: Some(json!({
                "id": "rot", "karma": "9",
                "infectedMaximums": {"Mole": {"bod": 11, "agi": 4, "rea": 6, "str": 7, "wil": 6,
                    "log": 5, "int": 6, "cha": 6}},
                "picks": {"physical": ["body", "body"], "mental": ["logic", "charisma"]},
                "arts": {"infection": infection, "effects": {"defenseRating": 2, "initiativeDice": 1}},
            })),
            ..Default::default()
        }
    }

    fn pick(q: &mut Quality, field: &str, value: Value) {
        q.data.as_mut().unwrap()["picks"][field] = value;
    }

    fn mole(q: Quality) -> CharacterDraft {
        let mut draft = blank();
        draft.metatype = Metatype::from("Mole");
        // What the infection leaves of ones.
        draft.attributes.body = 3;
        draft.attributes.charisma = 2;
        draft.attributes.magic = Some(1);
        draft.qualities = vec![q];
        draft
    }

    fn problems(draft: &CharacterDraft) -> Vec<Said> {
        let all = SR6Rules.validate_creation(draft);
        let mine = all.into_iter().map(|p| p.message);
        mine.filter(|p| p.contains("Rot") || p.contains("Magic") || p.contains("infect"))
            .collect()
    }

    fn infected(base: CharacterBase, q: Quality, karma_cost: i32) -> ComputedCharacter {
        let event = LedgerEvent::QualityAdded {
            quality_id: q.id.clone(),
            quality_name: q.name.clone(),
            karma_cost,
            quality: Some(Box::new(q)),
        };
        project(&base, &[event], &SR6Rules)
    }

    #[test]
    fn a_new_character_gets_the_points_and_the_magic() {
        let draft = mole(rot("II", json!({})));
        assert_eq!(problems(&draft), Vec::<String>::new());
        let base = draft.as_base();
        assert_eq!(base.essence().essence.0, 500);
        assert_eq!(
            change(
                &base.qualities,
                base.racial_limits.as_ref().unwrap(),
                "logic"
            ),
            0
        );
        assert_eq!(
            change(
                &base.qualities,
                base.racial_limits.as_ref().unwrap(),
                "body"
            ),
            2
        );
    }

    #[test]
    fn some_species_have_magic_without_a_talent() {
        let mut draft = blank();
        let limits = draft.racial_limits.as_mut().unwrap();
        assert_eq!(innate_magic(limits), 0);
        limits.bonus = Some(json!({"magic": [1, 6]}));
        assert_eq!(problems(&draft).len(), 1);
        draft.attributes.magic = Some(1);
        assert_eq!(problems(&draft), Vec::<String>::new());
        let more = project(&draft.as_base(), &[], &SR6Rules);
        assert_eq!(more.base.attributes.magic, Some(1));
        draft.racial_limits.as_mut().unwrap().bonus = None;
        assert!(!problems(&draft).is_empty());
    }

    #[test]
    fn the_picks_are_checked() {
        let mut q = rot("II", json!({"free": ["howl", "stare"]}));
        assert!(
            problems(&mole(q.clone()))
                .iter()
                .any(|p| p.contains("free power"))
        );
        pick(&mut q, "power", json!("stare"));
        assert_eq!(problems(&mole(q.clone())), Vec::<String>::new());
        pick(&mut q, "physical", json!(["body"]));
        assert!(
            problems(&mole(q.clone()))
                .iter()
                .any(|p| p.contains("physical"))
        );
        pick(&mut q, "physical", json!(["body", "logic"]));
        assert!(problems(&mole(q)).iter().any(|p| p.contains("physical")));
        let mut other = mole(rot("II", json!({})));
        other.metatype = Metatype::from("Vole");
        assert!(problems(&other).iter().any(|p| p.contains("Vole")));
    }

    #[test]
    fn maxima_change_with_the_infection() {
        let base = mole(rot("II", json!({}))).as_base();
        let traits = sr6::Traits::of(&base.qualities);
        let limits = base.racial_limits.as_ref().unwrap();
        assert_eq!(traits.attribute_range(limits, "body").1, 11);
        assert_eq!(traits.attribute_range(limits, "agility").1, 4);
        assert_eq!(traits.attribute_range(limits, "edge").1, 5);
    }

    #[test]
    fn the_price_depends_on_magic_and_metatype() {
        let q = rot(
            "I",
            json!({"ifAwakened": -4, "others": ["Vole"], "othersKarma": 6}),
        );
        assert_eq!(price(&q, "Mole", None), Ok(9));
        assert_eq!(price(&q, "Mole", Some(MagicTradition::Adept)), Ok(5));
        assert_eq!(price(&q, "Vole", None), Ok(15));
    }

    #[test]
    fn magic_wakes_or_widens() {
        use MagicTradition::*;
        let read_as = |awakens: &str, was| {
            let q = rot("I", json!({"awakens": awakens}));
            read(&q).unwrap().talent(was)
        };
        assert_eq!(read_as("Magician", None), Some(Magician));
        assert_eq!(read_as("Magician", Some(Adept)), Some(MysticAdept));
        assert_eq!(read_as("Adept", Some(Magician)), Some(MysticAdept));
        assert_eq!(read_as("Adept", Some(Technomancer)), None);
        assert_eq!(read_as("", None), None);
    }

    #[test]
    fn play_changes_attributes_essence_and_debt() {
        let mut draft = blank();
        draft.metatype = Metatype::from("Mole");
        draft.attributes.agility = 6;
        draft.attributes.logic = 3;
        draft.attributes.magic = Some(4);
        draft.magic_tradition = Some(MagicTradition::Magician);
        let base = draft.as_base();
        let c = infected(base.clone(), rot("II", json!({})), 9);
        let a = &c.base.attributes;
        // One free point and one lost.
        assert_eq!((a.body, a.logic, a.charisma), (3, 3, 2));
        // Down to the new maximum.
        assert_eq!(a.agility, 4);
        assert_eq!(a.magic, Some(3));
        assert_eq!(c.base.essence().essence.0, 500);
        // Not doubled, and it can be owed.
        assert_eq!(price_of(&base, &rot("II", json!({})), false), Ok(Some(9)));
        let clean = project(&base, &[], &SR6Rules);
        let event = LedgerEvent::QualityAdded {
            quality_id: "rot".to_string(),
            quality_name: "Rot".to_string(),
            karma_cost: 9,
            quality: Some(Box::new(rot("II", json!({})))),
        };
        assert_eq!(sr6_learning::check(&clean, &event), Ok(()));
        assert_eq!(c.total_karma_spent, 9);
    }

    #[test]
    fn those_who_drain_have_the_magic_that_their_essence_allows() {
        let mut draft = blank();
        draft.attributes.magic = Some(4);
        draft.magic_tradition = Some(MagicTradition::Magician);
        let q = rot("I", json!({"mostEssence": 2, "months": 1}));
        let mut c = infected(draft.as_base(), q, 9);
        assert_eq!(c.base.essence().essence.0, 100);
        assert_eq!(grades::magic(&c.base), 1);
        // The highest it can be raised to counts what is out of reach: 4, which it has.
        assert_eq!(6 + grades::more_magic(&c.base), 4);
        drain(&mut c.base, 300).unwrap();
        assert_eq!(grades::magic(&c.base), 3);
        drain(&mut c.base, 1_200).unwrap();
        // What was there comes back, and no more.
        assert_eq!(grades::magic(&c.base), 4);
        assert_eq!(6 + grades::more_magic(&c.base), 12);
        assert!(drain(&mut c.base, 1_201).is_err());
        assert!(drain(&mut c.base, -1).is_err());
        drain(&mut c.base, 0).unwrap();
        assert!(has_lost_magic(&c.base));
        let left = crate::engine::sr6_arts::as_items(&c.base);
        assert_eq!(
            left[0].data["effects"],
            json!({"defenseRating": 2, "group": "rot"})
        );
    }

    fn part(id: &str, file: &str, grade: &str, rating: i32) -> OwnedItem {
        OwnedItem {
            id: id.to_string(),
            kind: format!("{file}/{file}s"),
            name: id.to_string(),
            rating,
            grade: Some(Grade {
                name: grade.to_string(),
                essence: 1.0,
                ..Default::default()
            }),
            quantity: 1.0,
            data: json!({"ess": 2.5}),
            ..Default::default()
        }
    }

    #[test]
    fn augmentations_only_lower_the_most_essence_there_can_be() {
        let mut draft = blank();
        draft.items = vec![part("drill", "cyberware", "Coarse", 0)];
        let q = rot("I", json!({"mostEssence": 2, "months": 1}));
        let c = infected(draft.as_base(), q, 9);
        assert_eq!(c.base.essence().essence.0, 100);
        assert_eq!(sheet(&c.base).unwrap().essence, Some((100, 950)));
        let drained = |now| LedgerEvent::EssenceDrained {
            now,
            reason: String::new(),
        };
        assert!(sr6_learning::check(&c, &drained(1_000)).is_err());
        let gone = LedgerEvent::ItemRemoved {
            item_id: "drill".to_string(),
            item_name: String::new(),
            nuyen: 0,
            reason: String::new(),
        };
        let mut events = vec![drained(900), gone];
        let after = project(&c.base, &events, &SR6Rules);
        // What the drill took stays lost.
        assert_eq!(sheet(&after.base).unwrap().essence, Some((900, 950)));
        events.push(LedgerEvent::EssenceLost {
            amount: 100,
            reason: String::new(),
        });
        let after = project(&c.base, &events, &SR6Rules);
        assert_eq!(sheet(&after.base).unwrap().essence, Some((850, 850)));
    }

    #[test]
    fn the_virus_harms_what_was_implanted_before() {
        let mut draft = blank();
        draft.metatype = Metatype::from("Mole");
        draft.items = vec![
            part("gland", "bioware", "Coarse", 2),
            part("nerve", "bioware", SAFE, 1),
            part("drill", "cyberware", "Coarse", 1),
            part("lamp", "cyberware", SAFE, 1),
        ];
        for item in &mut draft.items {
            item.data = json!({"ess": 0.1});
        }
        let harms = |q: Quality| {
            let clean = project(&draft.as_base(), &[], &SR6Rules);
            let event = LedgerEvent::QualityAdded {
                quality_id: q.id.clone(),
                quality_name: String::new(),
                karma_cost: 9,
                quality: Some(Box::new(q.clone())),
            };
            assert_eq!(sr6_learning::check(&clean, &event), Ok(()));
            let mut base = infected(draft.as_base(), q, 9).base;
            base.items.push(part("later", "bioware", SAFE, 1));
            let all = sheet(&base).unwrap().at_risk.into_iter();
            all.map(|r| (r.id, r.harm)).collect::<Vec<_>>()
        };
        let own = |id: &str, harm| (id.to_string(), harm);
        let mut q = rot("II", json!({}));
        let bio = own("nerve", Harm::Lost);
        let all = [
            own("gland", Harm::Worse),
            bio.clone(),
            own("drill", Harm::Test),
        ];
        assert_eq!(harms(q.clone()), all);
        q.data.as_mut().unwrap()["arts"]["onlyGrade"] = json!(SAFE);
        let (gland, drill) = (own("gland", Harm::Rejected), own("drill", Harm::Rejected));
        assert_eq!(harms(q), [gland, bio, drill]);
        // Those who start out infected were never without it.
        let base = mole(rot("II", json!({}))).as_base();
        assert!(sheet(&base).unwrap().at_risk.is_empty());
    }

    #[test]
    fn the_strains_that_feed_differently_have_no_store() {
        let mut c = infected(blank().as_base(), rot("III", json!({})), 9).base;
        assert!(drain(&mut c, 300).is_err());
        let sheet = sheet(&c).unwrap();
        assert_eq!(sheet.essence, None);
        assert!(drain(&mut blank().as_base(), 300).is_err());
    }

    #[test]
    fn resonance_and_resistance_are_lost() {
        let mut base = blank().as_base();
        base.magic_tradition = Some(MagicTradition::Technomancer);
        base.attributes.resonance = Some(3);
        base.skills.push(crate::model::skills::Skill {
            name: "Weaving".to_string(),
            linked_attribute: "RES".to_string(),
            rating: 4,
            ..Default::default()
        });
        base.qualities.push(Quality {
            id: "ward".to_string(),
            cost: 5,
            data: Some(json!({"id": "ward"})),
            ..Default::default()
        });
        let q = rot("II", json!({"ends": ["ward"]}));
        // Its price is taken off.
        assert_eq!(price_in_play(&base, &q), Ok(4));
        let c = infected(base, q, 4).base;
        assert_eq!(
            (c.attributes.resonance, c.attributes.magic),
            (None, Some(1))
        );
        assert!(c.skills.is_empty());
        assert_eq!(c.knowledge_skills[0].name, "Weaving");
        assert_eq!(c.qualities.len(), 1);
    }

    #[test]
    fn a_power_has_to_be_on_the_list_and_comes_in_play() {
        let howl = |id: &str| Quality {
            id: id.to_string(),
            name: id.to_string(),
            data: Some(json!({"id": id, "arts": {"infectedPower": true}})),
            ..Default::default()
        };
        let mut draft = mole(rot("II", json!({"optional": ["howl"]})));
        draft.qualities.push(howl("howl"));
        let count = |draft: &CharacterDraft, creation| {
            let mut out = Findings::default();
            check(&draft.as_base(), creation, &mut out);
            out.errors.len()
        };
        assert_eq!(count(&draft, true), 1);
        assert_eq!(count(&draft, false), 0);
        draft.qualities[1] = howl("stare");
        assert_eq!(count(&draft, false), 1);
        draft.qualities.remove(0);
        assert_eq!(count(&draft, false), 1);
    }

    #[test]
    fn what_was_wrong_before_does_not_stop_play() {
        let mut base = mole(rot("II", json!({}))).as_base();
        let rule = json!({"id": "knit", "arts": {"onlyGrade": "Fine"}});
        base.qualities.push(Quality {
            id: "knit".to_string(),
            data: Some(rule),
            ..Default::default()
        });
        let plate = |id: &str, grade: &str| OwnedItem {
            id: id.to_string(),
            kind: "cyberware/cyberwares".to_string(),
            name: "Plate".to_string(),
            grade: Some(Grade {
                name: grade.to_string(),
                ..Default::default()
            }),
            quantity: 1.0,
            data: json!({"ess": 0.1}),
            ..Default::default()
        };
        let c = project(&base, &[], &SR6Rules);
        let buy = |id: &str, grade: &str| LedgerEvent::ItemAcquired {
            item: Box::new(plate(id, grade)),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        assert!(allowed(&c, &buy("a", "Coarse")).is_err());
        assert_eq!(allowed(&c, &buy("a", "Fine")), Ok(()));
        base.items.push(plate("a", "Coarse"));
        let c = project(&base, &[], &SR6Rules);
        assert_eq!(allowed(&c, &buy("b", "Fine")), Ok(()));
    }
}
