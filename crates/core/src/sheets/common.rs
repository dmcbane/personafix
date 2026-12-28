//! What sheets of all editions have.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{
    Block, Monitor, Options, Row, Section, SkillOrder, Stat, Subject, Table, classic, dice, joined,
    place, signed, text,
};
use crate::engine::{
    ai, critter, drugs, magic, pools::Situational, resonance, sr6_traits::play::Sr6State,
};
use crate::model::said::k;
use crate::model::{
    character::ComputedCharacter,
    contacts::Contact,
    edition::Edition,
    items::{self, OwnedItem},
    magic::MagicTradition,
    people::Standing,
    rule_table::{self, RuleFact, RuleKind},
    skills::Specialization,
};
use crate::rules::martial_arts::{ART, MANEUVER};
use crate::say;

/// The short names of attributes, for the list of texts.
#[allow(dead_code)]
const CODES: [&str; 12] = [
    k("BOD"),
    k("AGI"),
    k("REA"),
    k("STR"),
    k("CHA"),
    k("INT"),
    k("LOG"),
    k("WIL"),
    k("EDG"),
    k("MAG"),
    k("RES"),
    k("DEP"),
];

/// The limits there are. The engine has their names without the word.
const LIMITS: [&str; 4] = [
    k("Physical limit"),
    k("Mental limit"),
    k("Social limit"),
    k("Astral limit"),
];

fn limit_name(s: &Subject, name: &str) -> String {
    let known = LIMITS
        .iter()
        .find(|l| l.strip_suffix(" limit") == Some(name));
    known.map_or_else(|| format!("{name} limit"), |l| s.t(l))
}

fn stats(all: impl IntoIterator<Item = Stat>) -> Option<Block> {
    let all = all.into_iter().filter(|x| !x.value.is_empty());
    let stats: Vec<Stat> = all.collect();
    (!stats.is_empty()).then_some(Block::Stats { stats })
}

pub(super) fn metatype(s: &Subject) -> String {
    let base = &s.character.base;
    let metatype = s.name(
        &["metatypes/metatypes", "critters/metatypes"],
        base.metatype.name(),
    );
    let limits = base.racial_limits.as_ref();
    match limits.and_then(|l| l.metavariant.as_ref()) {
        Some(variant) if !variant.is_empty() => {
            let kinds = ["metatypes/metavariants", "critters/metavariants"];
            format!("{metatype} ({})", s.name(&kinds, variant))
        }
        _ => metatype,
    }
}

pub(super) fn tradition_name(s: &Subject, tradition: MagicTradition) -> String {
    match tradition {
        MagicTradition::Magician => s.t("Magician"),
        MagicTradition::Adept => s.t("Adept"),
        MagicTradition::MysticAdept => s.t("Mystic Adept"),
        MagicTradition::AlternateMystic => s.t("Alternate mystic adept"),
        MagicTradition::Technomancer => s.t("Technomancer"),
        MagicTradition::AspectedSorcery => s.t("Aspected Magician: Sorcery"),
        MagicTradition::AspectedConjuring => s.t("Aspected Magician: Conjuring"),
        MagicTradition::AspectedEnchanting => s.t("Aspected Magician: Enchanting"),
        MagicTradition::Apprentice => s.t("Apprentice"),
        MagicTradition::Enchanter => s.t("Enchanter"),
        MagicTradition::Explorer => s.t("Explorer"),
        MagicTradition::Aware => s.t("Aware"),
    }
}

/// "+2 climbing (Gloves)"
pub(super) fn situational(s: &Subject, all: &[Situational]) -> String {
    let one = |x: &Situational| {
        let source = s.name(&["", "qualities/qualities"], &x.source);
        let when = s.language.said(&x.when);
        format!("{} {when} ({source})", signed(x.value))
    };
    all.iter().map(one).collect::<Vec<_>>().join("; ")
}

pub(super) fn specializations(s: &Subject, all: &[Specialization]) -> String {
    let one = |x: &Specialization| {
        let name = s.name(&["skills/specs"], &x.name);
        match x.bonus {
            0 => name,
            bonus => format!("{name} +{bonus}"),
        }
    };
    all.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// What the player wrote about a thing.
pub(super) fn own_note(s: &Subject, id: &str) -> String {
    let item = items::find(&s.character.base.items, id);
    match item.map(|i| i.by_hand.notes.as_str()) {
        None | Some("") => s.extras.note(id, id).to_string(),
        Some(own) => own.to_string(),
    }
}

pub(super) fn portrait(s: &Subject) -> Section {
    let mut all = s.extras.portraits.iter().enumerate();
    let own = all.find(|(_, p)| p.contact_id.is_empty());
    let picture = own.map(|(portrait, _)| Block::Picture {
        portrait,
        caption: String::new(),
    });
    s.section("portrait", "Portrait", picture)
}

pub(super) fn identity(s: &Subject) -> Section {
    let base = &s.character.base;
    let d = &s.extras.details;
    let limits = base.racial_limits.as_ref();
    let karma = s.character.total_karma_earned - s.character.total_karma_spent;
    let income = match s.character.people.income {
        0 => String::new(),
        some => s.grouped(some.into()),
    };
    let own = [
        s.stat("alias", "Alias", &d.alias),
        s.stat("player", "Player", &d.player),
        s.stat("metatype", "Metatype", metatype(s)),
        s.stat(
            "category",
            "Kind",
            limits.map_or(String::new(), |l| {
                s.name(
                    &["metatypes/categories", "critters/categories"],
                    &l.category,
                )
            }),
        ),
        s.stat("sex", "Sex", &d.sex),
        s.stat("age", "Age", &d.age),
        s.stat("height", "Height", &d.height),
        s.stat("weight", "Weight", &d.weight),
        s.stat("eyes", "Eyes", &d.eyes),
        s.stat("hair", "Hair", &d.hair),
        s.stat("skin", "Skin", &d.skin),
        s.stat("group", "Group", &d.group_name),
        s.stat("karma", "Karma", karma),
        s.stat("nuyen", "Nuyen", s.grouped(s.character.nuyen)),
        s.stat(
            "career_karma",
            "Career karma",
            s.character.people.career_karma,
        ),
        s.stat("income", "Monthly income", income),
    ];
    s.section("identity", "Personal Data", stats(own))
}

pub(super) fn attributes(s: &Subject) -> Section {
    let (now, own) = (
        &s.character.computed_attributes,
        &s.character.base.attributes,
    );
    let one = |mut stat: Stat, now: u8, own: u8| {
        stat.value = now.to_string();
        if now != own {
            stat.note = s.named("natural", own);
        }
        stat
    };
    let mut all = vec![
        one(s.stat("body", "Body", ""), now.body, own.body),
        one(s.stat("agility", "Agility", ""), now.agility, own.agility),
        one(
            s.stat("reaction", "Reaction", ""),
            now.reaction,
            own.reaction,
        ),
        one(
            s.stat("strength", "Strength", ""),
            now.strength,
            own.strength,
        ),
        one(
            s.stat("willpower", "Willpower", ""),
            now.willpower,
            own.willpower,
        ),
        one(s.stat("logic", "Logic", ""), now.logic, own.logic),
        one(
            s.stat("intuition", "Intuition", ""),
            now.intuition,
            own.intuition,
        ),
        one(
            s.stat("charisma", "Charisma", ""),
            now.charisma,
            own.charisma,
        ),
        one(s.stat("edge", "Edge", ""), now.edge, own.edge),
    ];
    let essence = s.hundredths(now.essence);
    all.push(s.stat("essence", "Essence", essence));
    let special = |stat: Stat, now: Option<u8>, own: Option<u8>| {
        now.map(|now| one(stat, now, own.unwrap_or(now)))
    };
    all.extend(special(s.stat("magic", "Magic", ""), now.magic, own.magic));
    all.extend(special(
        s.stat("resonance", "Resonance", ""),
        now.resonance,
        own.resonance,
    ));
    all.extend(special(s.stat("depth", "Depth", ""), now.depth, own.depth));
    let limbs = s.character.sr6.iter().flat_map(|sr6| &sr6.limbs);
    let limbs: Vec<Row> = limbs
        .map(|l| Row {
            cells: vec![
                s.name(&[""], &l.name),
                l.agility.to_string(),
                l.strength.to_string(),
            ],
            ..Default::default()
        })
        .collect();
    let columns = vec![
        s.wide("limb", "Limb"),
        s.number("agility", "Agility"),
        s.number("strength", "Strength"),
    ];
    let limbs = Table::block("", columns, limbs);
    s.section(
        "attributes",
        "Attributes",
        stats(all)
            .into_iter()
            .chain(limbs)
            .chain(animal(s))
            .chain(animal_weapons(s)),
    )
}

/// What is different about a shapeshifter as the animal.
fn animal(s: &Subject) -> Option<Block> {
    let a = s.character.animal.as_ref()?;
    let names = [
        "Body",
        "Agility",
        "Reaction",
        "Strength",
        "Willpower",
        "Logic",
        "Intuition",
        "Charisma",
    ];
    let start = initiative_shown(s, Edition::SR5, a.initiative, a.initiative_dice.into());
    let values = a.attributes.map(|v| v.to_string());
    let own = names.into_iter().zip(values);
    let others = [
        ("Initiative", start),
        ("Physical limit", a.physical_limit.to_string()),
        ("Mental limit", a.mental_limit.to_string()),
        ("Social limit", a.social_limit.to_string()),
        ("Physical", a.physical_condition_monitor.to_string()),
        ("Stun", a.stun_condition_monitor.to_string()),
    ];
    let rows = own.chain(others).map(|(name, value)| Row {
        cells: vec![s.t(name), value],
        ..Default::default()
    });
    let columns = vec![
        s.wide("animal", "Animal form"),
        s.number("animal_value", "Rating"),
    ];
    Table::block("", columns, rows.collect())
}

/// What the animal fights with, with the animal's numbers.
fn animal_weapons(s: &Subject) -> Option<Block> {
    let own = s.character.animal.iter().flat_map(|a| &a.weapons);
    let mut block = classic::weapon_table(s, own)?;
    if let Block::Table(table) = &mut block {
        table.title = s.t("Animal form");
    }
    Some(block)
}

/// SR4 acts several times; the others add dice.
pub(super) fn initiative(edition: Edition, score: i32, dice: i32) -> String {
    match edition {
        Edition::SR4 => format!("{score} / {dice}"),
        _ => format!("{score} + {dice}d6"),
    }
}

/// The same with the dice of the player's language.
pub(super) fn initiative_shown(s: &Subject, edition: Edition, score: i32, dice: i32) -> String {
    match edition {
        Edition::SR4 => initiative(edition, score, dice),
        _ => s.language.said(&say!("{score} + {dice}d6", score, dice)),
    }
}

pub(super) fn values(s: &Subject) -> Section {
    let c = s.character;
    let edition = c.base.edition;
    let start = initiative_shown(s, edition, c.initiative, c.initiative_dice.into());
    let mut all = vec![match edition {
        Edition::SR4 => s.stat("initiative", "Initiative / passes", start),
        _ => s.stat("initiative", "Initiative", start),
    }];
    all.push(match c.impact_armor {
        Some(impact) => s.stat(
            "armor",
            "Armor, ballistic / impact",
            format!("{} / {impact}", c.effective_armor),
        ),
        None => s.stat("armor", "Armor", c.effective_armor),
    });
    if let Some(sr6) = &c.sr6 {
        // Armor only counts for the Defense Rating.
        all.pop();
        let actions = format!("{} / {}", sr6.major_actions, sr6.minor_actions);
        let lift = format!("{} / {} kg", sr6.lift_kg, sr6.lift_overhead_kg);
        all.extend([
            s.stat("defense_rating", "Defense Rating", sr6.defense_rating),
            s.stat(
                "unarmed",
                "Unarmed Attack Rating",
                sr6.unarmed_attack_rating,
            ),
            s.stat("actions", "Major / Minor Actions", actions),
            s.stat("lift", "Lift / overhead", lift),
        ]);
        if let Some(rating) = sr6.social_rating {
            all.push(s.stat("social_rating", "Social Rating", rating));
        }
    }
    for special in &c.arms.special_armor {
        all.push(Stat {
            id: format!("armor_{}", special.against.to_lowercase().replace(' ', "_")),
            label: format!("{} {}", s.t("Armor against"), s.t(&special.against)),
            value: special.rating.to_string(),
            note: String::new(),
        });
    }
    if c.initiation_grade > 0 {
        all.push(s.stat("initiation", "Initiate grade", c.initiation_grade));
    }
    if c.submersion_grade > 0 {
        all.push(s.stat("submersion", "Submersion grade", c.submersion_grade));
    }
    let limit = |l: &crate::engine::pools::Pool| Stat {
        id: format!("limit_{}", l.name.to_lowercase().replace(' ', "_")),
        label: limit_name(s, &l.name),
        value: l.value.to_string(),
        note: String::new(),
    };
    all.extend(c.pools.limits.iter().map(limit));
    let test = |p: &crate::engine::pools::Pool| Row {
        cells: vec![
            s.t(&p.name),
            if p.immune {
                s.t("immune")
            } else {
                p.value.to_string()
            },
        ],
        details: vec![situational(s, &p.situational)],
        depth: 0,
    };
    let columns = vec![s.wide("test", "Test"), s.number("dice", "Dice")];
    let tests = c.pools.tests.iter().map(test).collect();
    let limits = c.pools.limits.iter().filter(|l| !l.situational.is_empty());
    let limits: Vec<String> = limits
        .map(|l| {
            format!(
                "{}: {}",
                limit_name(s, &l.name),
                situational(s, &l.situational)
            )
        })
        .collect();
    let blocks = [
        stats(all),
        text("", &limits.join("\n")),
        Table::block("", columns, tests),
    ];
    s.section(
        "values",
        "Initiative, Limits and Tests",
        blocks.into_iter().flatten(),
    )
}

pub(super) fn monitors(s: &Subject) -> Section {
    let c = s.character;
    let line = c.pools.wound_step.clamp(1, 20) as u32;
    let own = |label: String, boxes: u8, filled: u32| Monitor {
        line,
        ..Monitor::new(label, boxes.into(), filled)
    };
    let (first, second) = match (&c.ai, c.stun_condition_monitor) {
        (Some(_), _) => (s.t("Core"), s.t("Matrix")),
        (_, 0) => (s.t("Condition Monitor"), String::new()),
        _ => (s.t("Physical"), s.t("Stun")),
    };
    let mut all = vec![own(
        first,
        c.physical_condition_monitor,
        c.condition.physical,
    )];
    if c.stun_condition_monitor > 0 {
        all.push(own(second, c.stun_condition_monitor, c.condition.stun));
    }
    if let Some(sr6) = &c.sr6
        && sr6.play.overflow > 0
    {
        all.push(Monitor::new(s.t("Overflow"), sr6.play.overflow.into(), 0));
    }
    let edge = c.computed_attributes.edge;
    all.push(own(s.t("Edge"), edge, c.condition.edge_spent));
    let filled = |map: &BTreeMap<String, u32>, id: &str| map.get(id).copied().unwrap_or(0);
    let thing = |name: &str| s.name(&["", "vehicles/vehicles", "gear/gears"], name);
    let matrix = |name: &str| format!("{name}, {}", s.t("Matrix"));
    for d in &c.matrix.devices {
        let filled = filled(&c.condition.matrix, &d.item_id);
        all.push(Monitor::new(
            matrix(&thing(&d.name)),
            d.boxes.into(),
            filled,
        ));
    }
    for v in &c.vehicles {
        let damage = filled(&c.condition.vehicles, &v.item_id);
        all.push(Monitor::new(
            thing(&v.name),
            v.condition_monitor.into(),
            damage,
        ));
        if let Some(boxes) = v.matrix_monitor {
            let damage = filled(&c.condition.matrix, &v.item_id);
            all.push(Monitor::new(matrix(&thing(&v.name)), boxes.into(), damage));
        }
    }
    if let Some(sr6) = &c.sr6 {
        for d in &sr6.matrix.devices {
            let filled = filled(&c.condition.matrix, &d.id);
            let boxes = d.condition_monitor.into();
            all.push(Monitor::new(matrix(&d.name), boxes, filled));
        }
        for v in &sr6.vehicles {
            let filled = filled(&c.condition.vehicles, &v.id);
            let boxes = v.condition_monitor.into();
            all.push(Monitor::new(v.name.clone(), boxes, filled));
        }
        for spirit in sr6.magic.iter().flat_map(|m| &m.spirits) {
            let filled = filled(&c.condition.spirits, &spirit.id);
            let boxes = spirit.monitor.into();
            all.push(Monitor::new(spirit.name.clone(), boxes, filled));
        }
    }
    all.retain(|m| m.boxes > 0);
    s.section(
        "monitors",
        "Condition Monitors",
        all.into_iter().map(Block::Monitor),
    )
}

pub(super) fn movement(s: &Subject) -> Section {
    let rows = s.character.movement.iter().map(|m| {
        let way = match m.way.as_str() {
            "Ground" => s.t("On foot"),
            "Swim" => s.t("Swimming"),
            "Fly" => s.t("Flying"),
            other => other.to_string(),
        };
        let metres = |n: f64| {
            if n > 0.0 {
                s.language.said(&say!("{n} m", n))
            } else {
                String::new()
            }
        };
        let sprint = metres(m.sprint);
        let name = joined([way, s.t(&m.form)]);
        let sprint = if sprint.is_empty() {
            sprint
        } else {
            format!("+{sprint}")
        };
        Row {
            cells: vec![name, metres(m.walk), metres(m.run), sprint],
            ..Default::default()
        }
    });
    let columns = vec![
        s.wide("way", "Way"),
        s.number("walk", "Walking"),
        s.number("run", "Running"),
        s.number("sprint", "Each hit sprinting"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("movement", "Movement in a Combat Turn", table)
}

pub(super) fn skills(s: &Subject, options: &Options) -> Section {
    let c = s.character;
    let learned = |name: &str| c.base.skills.iter().find(|x| x.name == name);
    let mut all: Vec<_> = c.pools.skills.iter().filter(|p| !p.knowledge).collect();
    all.retain(|p| p.rating > 0 || options.untrained || learned(&p.name).is_some());
    let category = |name: &str| learned(name).map_or("", |s| &s.category);
    type Skill = crate::engine::pools::SkillPool;
    let by_name = |a: &Skill, b: &Skill| s.language.order(&s.skill(&a.name), &s.skill(&b.name));
    match options.skills {
        SkillOrder::Name => all.sort_by(|a, b| by_name(a, b)),
        SkillOrder::Rating => {
            all.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| by_name(a, b)));
        }
        SkillOrder::Category => {
            let shown = |p: &Skill| s.name(&["skills/categories"], category(&p.name));
            all.sort_by(|a, b| {
                let first = s.language.order(&shown(a), &shown(b));
                first.then_with(|| by_name(a, b))
            });
        }
    }
    let rows = all.into_iter().map(|p| Row {
        cells: vec![
            s.skill(&p.name),
            s.t(&p.attribute),
            p.rating.to_string(),
            dice(p.pool),
            match options.skills {
                SkillOrder::Category => s.name(&["skills/categories"], category(&p.name)),
                _ => String::new(),
            },
        ],
        details: vec![
            specializations(s, &p.specializations),
            situational(s, &p.situational),
        ],
        depth: 0,
    });
    let columns = vec![
        s.wide("skill", "Skill"),
        s.number("attribute", "Attribute"),
        s.number("rating", "Rating"),
        s.number("dice", "Dice"),
        s.wide("category", "Category"),
    ];
    s.section(
        "skills",
        "Skills",
        Table::block("", columns, rows.collect()),
    )
}

pub(super) fn skill_groups(s: &Subject) -> Section {
    let groups = s
        .character
        .base
        .skill_groups
        .iter()
        .filter(|g| g.rating > 0);
    let rows = groups.map(|g| Row {
        cells: vec![
            s.name(&["skills/skillgroups"], &g.name),
            g.rating.to_string(),
        ],
        details: vec![s.names("skills/skills", &g.skills)],
        depth: 0,
    });
    let columns = vec![s.wide("group", "Group"), s.number("rating", "Rating")];
    let table = Table::block("", columns, rows.collect());
    s.section("groups", "Skill Groups", table)
}

pub(super) fn knowledge(s: &Subject) -> Section {
    let c = s.character;
    let pool = |name: &str| {
        let mut all = c.pools.skills.iter();
        all.find(|p| p.knowledge && p.name == name)
    };
    let own = c.base.knowledge_skills.iter().map(|k| {
        let rating = match (k.native, c.base.edition) {
            (true, _) => s.t("native"),
            // Knowledge has no ratings there, and languages have named levels.
            (_, Edition::SR6) if k.category != "Language" => String::new(),
            (_, Edition::SR6) => match k.rating {
                0 | 1 => s.t("basic"),
                2 => s.t("specialist"),
                _ => s.t("expert"),
            },
            _ => k.rating.to_string(),
        };
        let pool = pool(&k.name).filter(|_| !k.native);
        Row {
            cells: vec![
                s.skill(&k.name),
                s.name(&["skills/categories"], &k.category),
                rating,
                pool.and_then(|p| p.pool)
                    .map_or(String::new(), |p| p.to_string()),
            ],
            details: vec![
                specializations(s, &k.specializations),
                pool.map_or(String::new(), |p| situational(s, &p.situational)),
            ],
            depth: 0,
        }
    });
    let known = |name: &str| c.base.knowledge_skills.iter().any(|k| k.name == name);
    let software = c.pools.skills.iter();
    let software = software.filter(|p| p.knowledge && p.rating > 0 && !known(&p.name));
    let software = software.map(|p| Row {
        cells: vec![
            s.skill(&p.name),
            s.t("software"),
            p.rating.to_string(),
            dice(p.pool),
        ],
        ..Default::default()
    });
    let columns = vec![
        s.wide("skill", "Skill"),
        s.wide("category", "Category"),
        s.number("rating", "Rating"),
        s.number("dice", "Dice"),
    ];
    let table = Table::block("", columns, own.chain(software).collect());
    s.section("knowledge", "Knowledge and Languages", table)
}

/// A quality with what was picked for it. SR4 imports have that in the name already.
fn quality_name(s: &Subject, q: &crate::model::qualities::Quality) -> String {
    let mut out = s.name(&["qualities/qualities"], &q.name);
    if q.level > 0 {
        out += &format!(" {}", q.level);
    }
    if !q.choice.is_empty() && !q.name.ends_with(&format!("({})", q.choice)) {
        out += &format!(" ({})", s.picked(&q.choice));
    }
    out
}

pub(super) fn qualities(s: &Subject) -> Section {
    let base = &s.character.base;
    let mut all: Vec<_> = base.qualities.iter().collect();
    all.sort_by_key(|q| q.quality_type != crate::model::qualities::QualityType::Positive);
    let rows = all.into_iter().map(|q| Row {
        cells: vec![
            quality_name(s, q),
            match q.free {
                true => s.t("free"),
                false => q.cost.to_string(),
            },
            place(&q.source, &q.page),
        ],
        details: vec![q.option.clone(), s.extras.quality_note(q).to_string()],
        depth: 0,
    });
    let cost = match base.edition {
        Edition::SR4 => s.number("cost", "Points"),
        _ => s.number("cost", "Karma"),
    };
    let columns = vec![
        s.wide("quality", "Quality"),
        cost,
        s.number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("qualities", "Qualities", table)
}

pub(super) fn critter_powers(s: &Subject) -> Section {
    let rows = s.character.critter.powers.iter().map(|p| {
        let rating = if p.rating > 0 {
            p.rating.to_string()
        } else {
            String::new()
        };
        let name = s.chosen("critterpowers/powers", &p.name, &p.choice);
        Row {
            cells: vec![name, rating, place(&p.source, &p.page)],
            details: vec![s.terms(&p.details), own_note(s, &p.item_id)],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("power", "Power"),
        s.number("rating", "Rating"),
        s.number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("critter", "Powers of Critters", table)
}

pub(super) fn martial_arts(s: &Subject) -> Section {
    let items = &s.character.base.items;
    let mine = items.iter().filter(|i| i.kind == ART || i.kind == MANEUVER);
    let rows = mine.map(|i| {
        let learned = i.children.iter().map(|c| {
            let name = s.name(&[&c.kind], &c.name);
            match c.choice.as_str() {
                "" => name,
                choice => format!("{name} ({})", s.name(&[""], choice)),
            }
        });
        Row {
            cells: vec![
                s.name(&[&i.kind], &i.name),
                if i.kind == ART {
                    s.t("style")
                } else {
                    s.t("maneuver")
                },
                if i.rating > 0 {
                    i.rating.to_string()
                } else {
                    String::new()
                },
                place(i.field("source"), i.field("page")),
            ],
            details: vec![learned.collect::<Vec<_>>().join(", "), own_note(s, &i.id)],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("art", "Name"),
        s.wide("kind", "Kind"),
        s.number("rating", "Rating"),
        s.number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("martial", "Martial Arts", table)
}

/// Items inside items deeper than this come from a broken file.
const DEEPEST: usize = 12;

/// Things and all that is in them, each on its own line. `more` says what its own number is.
pub(super) fn tree(
    s: &Subject,
    items: &[&OwnedItem],
    depth: usize,
    more: &dyn Fn(&OwnedItem) -> String,
    out: &mut Vec<Row>,
) {
    if depth > DEEPEST {
        return;
    }
    // Empty places for weapons have things called this in them.
    for item in items.iter().filter(|i| i.name != "None") {
        let mut name = match item.by_hand.name.as_str() {
            "" => s.name(&[&item.kind], &item.name),
            _ => item.title(),
        };
        if !item.choice.is_empty() {
            name += &format!(" ({})", s.picked(&item.choice));
        }
        let loaded = |rounds: i32| match rounds {
            0 => String::new(),
            n => format!("{n} {}", s.t("rounds")),
        };
        let facts = joined([
            more(item),
            item.grade.as_ref().map_or(String::new(), |g| {
                s.name(
                    &["cyberware/grades", "bioware/grades", "drugs/grades"],
                    &g.name,
                )
            }),
            if item.equipped || item.included {
                String::new()
            } else {
                s.t("not in use")
            },
            if item.bonded {
                s.t("bonded")
            } else {
                String::new()
            },
            if item.active {
                s.t("active")
            } else {
                String::new()
            },
            loaded(item.rounds),
            s.named("at", &item.stored),
            s.named("overclocked", &item.overclocked),
        ]);
        out.push(Row {
            cells: vec![
                name,
                if item.rating > 0 {
                    item.rating.to_string()
                } else {
                    String::new()
                },
                if item.quantity != 1.0 {
                    item.quantity.to_string()
                } else {
                    String::new()
                },
                facts,
                place(item.field("source"), item.field("page")),
            ],
            details: vec![own_note(s, &item.id)],
            depth,
        });
        let inside: Vec<&OwnedItem> = item.children.iter().collect();
        tree(s, &inside, depth + 1, more, out);
    }
}

pub(super) fn things(
    s: &Subject,
    title: &str,
    wanted: impl Fn(&OwnedItem) -> bool,
    more: &dyn Fn(&OwnedItem) -> String,
) -> Option<Block> {
    let items = s.character.base.items.iter();
    let items: Vec<&OwnedItem> = items.filter(|i| wanted(i)).collect();
    let mut rows = vec![];
    tree(s, &items, 0, more, &mut rows);
    let columns = vec![
        s.wide("name", "Name"),
        s.number("rating", "Rating"),
        s.number("quantity", "Number"),
        s.wide("facts", "About it"),
        s.number("place", "Rules"),
    ];
    Table::block(title, columns, rows)
}

/// Rows for belongings from before things had parts: a name, a number and its place in the rules.
fn plain(s: &Subject, title: &str, rows: Vec<(String, String, String)>) -> Option<Block> {
    let rows = rows.into_iter().map(|(name, facts, place)| Row {
        cells: vec![name, facts, place],
        ..Default::default()
    });
    let columns = vec![
        s.wide("name", "Name"),
        s.wide("facts", "About it"),
        s.number("place", "Rules"),
    ];
    Table::block(title, columns, rows.collect())
}

pub(super) fn armor(s: &Subject) -> Section {
    let c = s.character;
    let value = |item: &OwnedItem| {
        let mut worn = c.belongings.armor.iter();
        let value = worn.find(|a| a.id == item.id).map(|a| a.armor_value);
        match (item.field("b"), item.field("i")) {
            ("", _) => value.map_or(String::new(), |v| s.named("armor", v)),
            (b, i) => format!("{} {b}/{i}", s.t("armor")),
        }
    };
    let old = c.base.armor.iter();
    let old = old.map(|a| {
        let armor = s.named("armor", a.armor_value);
        (
            s.name(&["armor/armors"], &a.name),
            armor,
            place(&a.source, &a.page),
        )
    });
    let blocks = [
        things(s, "", |i| i.file() == "armor", &value),
        plain(s, "", old.collect()),
    ];
    s.section("armor", "Armor", blocks.into_iter().flatten())
}

pub(super) fn augmentations(s: &Subject) -> Section {
    let c = s.character;
    let essence = |item: &OwnedItem| {
        let mut all = c.belongings.augmentations.iter();
        let own = all.find(|a| a.id == item.id);
        own.map_or(String::new(), |a| {
            let percent = f64::from(a.grade_percent.unwrap_or(100));
            s.named(
                "Essence",
                s.language
                    .number(f64::from(a.essence_cost) * percent / 10_000.0, 2),
            )
        })
    };
    let old = c.base.augmentations.iter();
    let old = old.map(|a| {
        let essence = s.hundredths(a.essence_cost);
        (
            s.name(&["cyberware/cyberwares", "bioware/biowares"], &a.name),
            s.named("Essence", essence),
            place(&a.source, &a.page),
        )
    });
    let blocks = [
        things(s, "", OwnedItem::is_ware, &essence),
        plain(s, "", old.collect()),
    ];
    s.section(
        "augmentations",
        "Augmentations",
        blocks.into_iter().flatten(),
    )
}

pub(super) fn gear(s: &Subject) -> Section {
    let old = s.character.base.gear.iter();
    let old = old.map(|g| {
        let rating = g.rating.map_or(String::new(), |r| s.named("rating", r));
        (
            s.name(&["gear/gears"], &g.name),
            rating,
            place(&g.source, &g.page),
        )
    });
    let blocks = [
        things(s, "", |i| i.file() == "gear", &|_| String::new()),
        plain(s, "", old.collect()),
    ];
    s.section("gear", "Gear", blocks.into_iter().flatten())
}

pub(super) fn drugs(s: &Subject) -> Section {
    let rows = s.character.drugs.iter().map(|d| Row {
        cells: vec![
            s.name(&["", "gear/gears"], &d.name),
            d.quantity.to_string(),
            if d.taken { s.t("taken") } else { String::new() },
        ],
        details: vec![
            d.facts
                .iter()
                .map(|f| s.language.said(f))
                .collect::<Vec<_>>()
                .join("; "),
            own_note(s, &d.item_id),
        ],
        depth: 0,
    });
    let columns = vec![
        s.wide("name", "Name"),
        s.number("quantity", "Number"),
        s.wide("facts", "About it"),
    ];
    let listed = |i: &OwnedItem| s.character.drugs.iter().any(|d| d.item_id == i.id);
    let parts = |i: &OwnedItem| i.kind == drugs::DRUG && (!listed(i) || !i.children.is_empty());
    let blocks = [
        Table::block("", columns, rows.collect()),
        things(s, "", parts, &|_| String::new()),
    ];
    s.section("drugs", "Drugs", blocks.into_iter().flatten())
}

pub(super) fn lifestyles(s: &Subject) -> Section {
    let level = |i: &OwnedItem| match i.field("baselifestyle") {
        base if base == i.name => String::new(),
        base => s.name(&["lifestyles/lifestyles"], base),
    };
    let table = things(s, "", |i| i.file() == "lifestyles", &level);
    s.section("lifestyles", "Lifestyles", table)
}

/// What there is to say about a contact without any number.
fn about(s: &Subject, c: &Contact) -> Vec<String> {
    let told = |label: String, value: &str| match value.trim() {
        "" => String::new(),
        value => format!("{label}: {value}"),
    };
    let short = joined([
        if c.enemy { s.t("enemy") } else { String::new() },
        if c.group { s.t("group") } else { String::new() },
        if c.family {
            s.t("family")
        } else {
            String::new()
        },
        if c.blackmail {
            s.t("blackmailed")
        } else {
            String::new()
        },
        if c.pet { s.t("pet") } else { String::new() },
        s.name(&["metatypes/metatypes", ""], &c.metatype),
        s.name(&["contacts/genders", "contacts/sexes"], &c.gender),
        s.name(&["contacts/ages"], &c.age),
        c.location.clone(),
        c.group_name.clone(),
    ]);
    vec![
        short,
        told(s.t("How they know each other"), &c.relation),
        told(
            s.t("Paid with"),
            &s.name(&["contacts/preferredpayments"], &c.payment),
        ),
        told(
            s.t("Hobby or vice"),
            &s.name(&["contacts/hobbiesvices"], &c.hobby),
        ),
        told(
            s.t("Personal life"),
            &s.name(&["contacts/personallives"], &c.personal_life),
        ),
        c.notes.clone(),
    ]
}

fn contact_name(s: &Subject, c: &Contact) -> String {
    match (c.name.as_str(), c.archetype.as_str()) {
        ("", "") => s.t("Unnamed contact"),
        ("", archetype) => s.name(&["contacts/contacts"], archetype),
        (name, _) => name.to_string(),
    }
}

fn pictures(s: &Subject) -> Vec<Block> {
    let contacts = &s.character.base.contacts;
    let all = s.extras.portraits.iter().enumerate();
    let picture = |(portrait, p): (usize, &crate::model::details::Portrait)| {
        let of = contacts.iter().find(|c| c.id == p.contact_id)?;
        Some(Block::Picture {
            portrait,
            caption: contact_name(s, of),
        })
    };
    all.filter_map(picture).collect()
}

pub(super) fn contacts(s: &Subject) -> Section {
    let rows = s.character.base.contacts.iter().map(|c| {
        let reach = &c.reach;
        let reach = joined([
            s.named("members", some(reach.members)),
            s.named("area", some(reach.area)),
            s.named("resources", some(reach.resources)),
            s.named("magic", some(reach.magic)),
            s.named("Matrix", some(reach.matrix)),
        ]);
        let mut details = about(s, c);
        details.push(reach);
        details.push(s.named(
            "favors",
            if c.favors == 0 {
                String::new()
            } else {
                signed(c.favors)
            },
        ));
        Row {
            cells: vec![
                contact_name(s, c),
                if c.name.is_empty() {
                    String::new()
                } else {
                    s.name(&["contacts/contacts"], &c.archetype)
                },
                c.connection.to_string(),
                c.loyalty.to_string(),
            ],
            details,
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("name", "Name"),
        s.wide("archetype", "What they do"),
        s.number("connection", "Connection"),
        s.number("loyalty", "Loyalty"),
    ];
    let table = Table::block("", columns, rows.collect());
    let blocks = table.into_iter().chain(pictures(s));
    s.section("contacts", "Contacts", blocks)
}

fn some(n: u8) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}

pub(super) fn reputation(s: &Subject) -> Section {
    let rows = s.character.people.scores.iter();
    let rows = rows.filter(|r| r.total != 0 || !r.parts.is_empty());
    let rows = rows.map(|r| {
        let what = match r.what {
            Standing::StreetCred => s.t("Street cred"),
            Standing::Notoriety => s.t("Notoriety"),
            Standing::PublicAwareness => s.t("Public awareness"),
            Standing::Astral => s.t("Astral reputation"),
            Standing::Wild => s.t("Wild reputation"),
            Standing::Reputation => s.t("Reputation"),
            Standing::Heat => s.t("Heat"),
        };
        let parts = r.parts.iter();
        let parts = parts.map(|p| {
            format!(
                "{} {}",
                s.either(&["qualities/qualities", ""], &p.label),
                signed(p.value)
            )
        });
        Row {
            cells: vec![what, r.faction.clone(), r.total.to_string()],
            details: vec![parts.collect::<Vec<_>>().join(", ")],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("what", "What"),
        s.wide("faction", "With"),
        s.number("total", "Total"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("reputation", "Reputation", table)
}

pub(super) fn background(s: &Subject) -> Section {
    let d = &s.extras.details;
    let blocks = [
        text(&s.t("Concept"), &d.concept),
        text(&s.t("Description"), &d.description),
        text(&s.t("Background"), &d.background),
        text(&s.t("About the group"), &d.group_notes),
    ];
    s.section("background", "Background", blocks.into_iter().flatten())
}

pub(super) fn notes(s: &Subject) -> Section {
    let blocks = [
        text("", &s.character.base.notes),
        text(&s.t("From play"), &s.extras.details.game_notes),
    ];
    s.section("notes", "Notes", blocks.into_iter().flatten())
}

/// What the table plays in another way than the rulebook.
pub(super) fn house_rules(s: &Subject) -> Section {
    let base = &s.character.base;
    let Some(build) = &base.build else {
        return s.section("house_rules", "House Rules", []);
    };
    let house = &build.house;
    let shown = |fact: &RuleFact, value: i32| match fact.kind {
        RuleKind::Number => value.to_string(),
        RuleKind::Percent => format!("{value} %"),
        RuleKind::Nuyen => format!("{} ¥", s.grouped(value.into())),
        RuleKind::Switch if value == 0 => s.t("no"),
        RuleKind::Switch => s.t("yes"),
    };
    let facts = rule_table::list(base.edition).into_iter();
    let rows = facts.filter_map(|fact| {
        let changed = house.rules.get(&fact.rule).or(build.rules.get(&fact.rule));
        let value = *changed.filter(|v| fact.usual != Some(**v))?;
        let usual = fact.usual.map(|u| shown(&fact, u));
        Some(Row {
            cells: vec![
                s.t(&fact.label),
                shown(&fact, value),
                usual.unwrap_or_default(),
            ],
            ..Default::default()
        })
    });
    let columns = vec![
        s.wide("name", "Rule"),
        s.number("value", "Here"),
        s.number("usual", "Usually"),
    ];
    let rows = Table::block("", columns, rows.collect());
    let books = house.books.as_ref().map(|b| b.join(", "));
    let data = house.data.iter().map(|d| match d.version.as_str() {
        "" => d.name.clone(),
        version => format!("{} ({version})", d.name),
    });
    let data = data.collect::<Vec<_>>().join("\n");
    let blocks = [
        text("", &house.name),
        rows,
        text(&s.t("Only these books"), &books.unwrap_or_default()),
        text(&s.t("Custom data"), &data),
    ];
    s.section("house_rules", "House Rules", blocks.into_iter().flatten())
}

pub(super) fn calendar(s: &Subject) -> Section {
    let rows = s.character.people.calendar.iter().map(|w| Row {
        cells: vec![w.year.to_string(), w.week.to_string(), w.notes.clone()],
        ..Default::default()
    });
    let columns = vec![
        s.number("year", "Year"),
        s.number("week", "Week"),
        s.wide("notes", "What happened"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("calendar", "Calendar", table)
}

pub(super) fn accounts(s: &Subject) -> Section {
    let change = |n: i64| match n {
        0 => String::new(),
        n if n > 0 => format!("+{}", s.grouped(n)),
        n => s.grouped(n),
    };
    let rows = s.accounts.lines.iter().map(|l| Row {
        cells: vec![
            l.date.get(..10).unwrap_or(&l.date).to_string(),
            s.language.said(&l.reason),
            change(l.karma.into()),
            change(l.nuyen),
            l.karma_left.to_string(),
            s.grouped(l.nuyen_left),
        ],
        ..Default::default()
    });
    let columns = vec![
        s.number("date", "Date"),
        s.wide("reason", "What for"),
        s.number("karma", "Karma"),
        s.number("nuyen", "Nuyen"),
        s.number("karma_left", "Karma left"),
        s.number("nuyen_left", "Nuyen left"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("accounts", "Karma and Nuyen", table)
}

/// Kinds that the other sections show in full.
fn shown(s: &Subject, item: &OwnedItem) -> bool {
    let sr6 = s.character.sr6.is_some();
    let files = [
        "armor",
        "cyberware",
        "bioware",
        "gear",
        "lifestyles",
        "weapons",
        "vehicles",
    ];
    let kinds = [
        ART,
        MANEUVER,
        critter::POWER,
        ai::PROGRAM,
        drugs::DRUG,
        magic::SPIRIT,
        resonance::SPRITE,
    ];
    let of_magic = super::classic::LEARNED.contains(&item.kind.as_str());
    files.contains(&item.file())
        || kinds.contains(&item.kind.as_str())
        || of_magic
        || (sr6 && super::sr6::PREPARED.contains(&item.kind.as_str()))
}

/// Whatever has no place of its own.
pub(super) fn other_things(s: &Subject) -> Section {
    let table = things(s, "", |i| !shown(s, i), &|i| custom(s, i));
    let vehicles = s.character.base.vehicles.iter();
    let vehicles = vehicles.map(|v| {
        (
            s.name(&["vehicles/vehicles"], &v.name),
            String::new(),
            place(&v.source, &v.page),
        )
    });
    let weapons = s.character.base.weapons.iter();
    let weapons = weapons.map(|w| {
        (
            s.name(&["weapons/weapons"], &w.name),
            s.codes("damage", &w.damage),
            place(&w.source, &w.page),
        )
    });
    let old = plain(s, "", vehicles.chain(weapons).collect());
    s.section("other", "Other Things", table.into_iter().chain(old))
}

/// A bonus that the player made up says what it does.
fn custom(s: &Subject, item: &OwnedItem) -> String {
    let bonus = &item.data["bonus"]["specificattribute"];
    let value = |field: &str| bonus[field].as_str().unwrap_or("").to_string();
    match bonus {
        Value::Object(_) => format!("{} {}", s.t(&value("name")), value("val"))
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

/// What the game master has to keep in mind, because no number has it.
pub(super) fn reminders(s: &Subject) -> Section {
    let c: &ComputedCharacter = s.character;
    let mut rows = vec![];
    let mut add = |what: &str, says: String| {
        rows.push(Row {
            cells: vec![what.to_string(), says],
            ..Default::default()
        });
    };
    if let Some(sr6) = &c.sr6 {
        for r in &sr6.play.reminders {
            let edge = if r.edge == 0 {
                String::new()
            } else {
                signed(r.edge)
            };
            let from = s.name(&[""], &r.source);
            add(
                &from,
                joined([s.language.said(&r.text), s.named("Edge", edge)]),
            );
        }
        // Those from a page of the rules are open to anyone.
        let now = |id: &str| c.condition.states.get(id).is_some_and(|n| *n > 0);
        let states = sr6.play.states.iter();
        let open = |s: &Sr6State| s.source.starts_with("p. ") || s.status.is_some();
        for state in states.filter(|s| !open(s) || now(&s.id)) {
            let level = match state.most > 1 && now(&state.id) {
                true => format!(" {}", c.condition.states[&state.id]),
                false => String::new(),
            };
            add(
                &s.name(&[""], &state.source),
                joined([s.t(&state.label) + &level, s.language.said(&state.text)]),
            );
        }
        for note in &sr6.arts.notes {
            add(&note.name, note.lines.join("; "));
        }
    }
    for l in &c.pools.look_up {
        let from = s.name(&[""], &l.from);
        match l.choice.as_str() {
            "" => add(&from, l.what.clone()),
            choice => add(&format!("{from} ({choice})"), l.what.clone()),
        }
    }
    let columns = vec![
        s.wide("source", "From"),
        s.wide("text", "What to keep in mind"),
    ];
    let table = Table::block("", columns, rows);
    let unapplied: Vec<String> = c
        .unapplied
        .iter()
        .map(|line| s.language.reminder(line))
        .collect();
    let unapplied = text(&s.t("Not counted in the numbers"), &unapplied.join("\n"));
    s.section(
        "reminders",
        "To Keep in Mind",
        table.into_iter().chain(unapplied),
    )
}

/// Who the character is, for people who shouldn't see any number.
pub(super) fn dossier(s: &Subject) -> Section {
    let base = &s.character.base;
    let mut who = identity(s).blocks;
    if let Some(Block::Stats { stats }) = who.first_mut() {
        stats.retain(|x| !["karma", "nuyen", "career_karma", "income"].contains(&x.id.as_str()));
    }
    let list = |all: Vec<String>| all.join("\n");
    let contacts = base.contacts.iter().map(|c| {
        let mut said = vec![contact_name(s, c)];
        if !c.name.is_empty() {
            said.push(s.name(&["contacts/contacts"], &c.archetype));
        }
        said.extend(about(s, c));
        joined(said)
    });
    let homes = base.items.iter().filter(|i| i.file() == "lifestyles");
    let languages = base
        .knowledge_skills
        .iter()
        .filter(|k| k.category == "Language");
    let more = [
        text(&s.t("Concept"), &s.extras.details.concept),
        text(&s.t("Description"), &s.extras.details.description),
        text(&s.t("Background"), &s.extras.details.background),
        text(
            &s.t("Languages"),
            &list(languages.map(|k| s.skill(&k.name)).collect()),
        ),
        text(&s.t("Contacts"), &list(contacts.collect())),
        text(
            &s.t("Lifestyles"),
            &list(homes.map(|h| s.name(&[&h.kind], &h.name)).collect()),
        ),
        text(&s.t("About the group"), &s.extras.details.group_notes),
        text(&s.t("Notes"), &base.notes),
    ];
    s.section(
        "dossier",
        "Dossier",
        who.into_iter().chain(more.into_iter().flatten()),
    )
}

pub(super) fn or_empty(n: i32) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}
