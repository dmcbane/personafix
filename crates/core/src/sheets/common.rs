//! What sheets of all editions have.

use std::collections::BTreeMap;

use serde_json::Value;

use super::words::t;
use super::{
    Block, Monitor, Options, Row, Section, SkillOrder, Stat, Subject, Table, dice, joined, named,
    number, place, signed, stat, text, wide,
};
use crate::engine::{ai, critter, drugs, magic, pools::Situational, resonance};
use crate::model::{
    character::{CharacterBase, ComputedCharacter},
    contacts::Contact,
    edition::Edition,
    items::OwnedItem,
    magic::MagicTradition,
    people::Standing,
    rule_table::{self, RuleFact, RuleKind},
    skills::Specialization,
};
use crate::rules::martial_arts::{ART, MANEUVER};

pub(super) fn section(id: &str, title: &str, blocks: impl IntoIterator<Item = Block>) -> Section {
    Section {
        id: id.to_string(),
        title: t(title),
        blocks: blocks.into_iter().collect(),
    }
}

fn stats(all: impl IntoIterator<Item = Stat>) -> Option<Block> {
    let all = all.into_iter().filter(|s| !s.value.is_empty());
    let stats: Vec<Stat> = all.collect();
    (!stats.is_empty()).then_some(Block::Stats { stats })
}

pub(super) fn metatype(base: &CharacterBase) -> String {
    let limits = base.racial_limits.as_ref();
    match limits.and_then(|l| l.metavariant.as_ref()) {
        Some(variant) if !variant.is_empty() => format!("{} ({variant})", base.metatype.name()),
        _ => base.metatype.name().to_string(),
    }
}

pub(super) fn tradition_name(tradition: MagicTradition) -> String {
    match tradition {
        MagicTradition::Magician => t("Magician"),
        MagicTradition::Adept => t("Adept"),
        MagicTradition::MysticAdept => t("Mystic Adept"),
        MagicTradition::Technomancer => t("Technomancer"),
        MagicTradition::AspectedSorcery => t("Aspected Magician: Sorcery"),
        MagicTradition::AspectedConjuring => t("Aspected Magician: Conjuring"),
        MagicTradition::AspectedEnchanting => t("Aspected Magician: Enchanting"),
    }
}

/// "12,500"
pub(super) fn grouped(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// "+2 climbing (Gloves)"
pub(super) fn situational(all: &[Situational]) -> String {
    let one = |s: &Situational| format!("{} {} ({})", signed(s.value), s.when, s.source);
    all.iter().map(one).collect::<Vec<_>>().join("; ")
}

pub(super) fn specializations(all: &[Specialization]) -> String {
    let one = |s: &Specialization| match s.bonus {
        0 => s.name.clone(),
        bonus => format!("{} +{bonus}", s.name),
    };
    all.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// What a thing's player wrote about it in Chummer.
pub(super) fn own_note(s: &Subject, id: &str) -> String {
    let kept = s.extras.chummer.as_ref();
    let note = kept.and_then(|c| c["notes"][id].as_str());
    note.unwrap_or("").to_string()
}

pub(super) fn portrait(s: &Subject) -> Section {
    let mut all = s.extras.portraits.iter().enumerate();
    let own = all.find(|(_, p)| p.contact_id.is_empty());
    let picture = own.map(|(portrait, _)| Block::Picture {
        portrait,
        caption: String::new(),
    });
    section("portrait", "Portrait", picture)
}

pub(super) fn identity(s: &Subject) -> Section {
    let base = &s.character.base;
    let d = &s.extras.details;
    let limits = base.racial_limits.as_ref();
    let karma = s.character.total_karma_earned - s.character.total_karma_spent;
    let own = [
        stat("alias", "Alias", &d.alias),
        stat("player", "Player", &d.player),
        stat("metatype", "Metatype", metatype(base)),
        stat("category", "Kind", limits.map_or("", |l| &l.category)),
        stat("sex", "Sex", &d.sex),
        stat("age", "Age", &d.age),
        stat("height", "Height", &d.height),
        stat("weight", "Weight", &d.weight),
        stat("eyes", "Eyes", &d.eyes),
        stat("hair", "Hair", &d.hair),
        stat("skin", "Skin", &d.skin),
        stat("group", "Group", &d.group_name),
        stat("karma", "Karma", karma),
        stat("nuyen", "Nuyen", grouped(s.character.nuyen)),
        stat(
            "career_karma",
            "Career karma",
            s.character.people.career_karma,
        ),
    ];
    section("identity", "Personal Data", stats(own))
}

pub(super) fn attributes(s: &Subject) -> Section {
    let (now, own) = (
        &s.character.computed_attributes,
        &s.character.base.attributes,
    );
    let one = |mut stat: Stat, now: u8, own: u8| {
        stat.value = now.to_string();
        if now != own {
            stat.note = named("natural", own);
        }
        stat
    };
    let mut all = vec![
        one(stat("body", "Body", ""), now.body, own.body),
        one(stat("agility", "Agility", ""), now.agility, own.agility),
        one(stat("reaction", "Reaction", ""), now.reaction, own.reaction),
        one(stat("strength", "Strength", ""), now.strength, own.strength),
        one(
            stat("willpower", "Willpower", ""),
            now.willpower,
            own.willpower,
        ),
        one(stat("logic", "Logic", ""), now.logic, own.logic),
        one(
            stat("intuition", "Intuition", ""),
            now.intuition,
            own.intuition,
        ),
        one(stat("charisma", "Charisma", ""), now.charisma, own.charisma),
        one(stat("edge", "Edge", ""), now.edge, own.edge),
    ];
    let essence = format!("{:.2}", f64::from(now.essence) / 100.0);
    all.push(stat("essence", "Essence", essence));
    let special = |stat: Stat, now: Option<u8>, own: Option<u8>| {
        now.map(|now| one(stat, now, own.unwrap_or(now)))
    };
    all.extend(special(stat("magic", "Magic", ""), now.magic, own.magic));
    all.extend(special(
        stat("resonance", "Resonance", ""),
        now.resonance,
        own.resonance,
    ));
    all.extend(special(stat("depth", "Depth", ""), now.depth, own.depth));
    let limbs = s.character.sr6.iter().flat_map(|s| &s.limbs);
    let limbs: Vec<Row> = limbs
        .map(|l| Row {
            cells: vec![
                l.name.clone(),
                l.agility.to_string(),
                l.strength.to_string(),
            ],
            ..Default::default()
        })
        .collect();
    let columns = vec![
        wide("limb", "Limb"),
        number("agility", "Agility"),
        number("strength", "Strength"),
    ];
    let limbs = Table::block("", columns, limbs);
    section(
        "attributes",
        "Attributes",
        stats(all).into_iter().chain(limbs),
    )
}

/// SR4 acts several times; the others add dice.
pub(super) fn initiative(edition: Edition, score: i32, dice: i32) -> String {
    match edition {
        Edition::SR4 => format!("{score} / {dice}"),
        _ => format!("{score} + {dice}d6"),
    }
}

pub(super) fn values(s: &Subject) -> Section {
    let c = s.character;
    let edition = c.base.edition;
    let start = initiative(edition, c.initiative, c.initiative_dice.into());
    let mut all = vec![match edition {
        Edition::SR4 => stat("initiative", "Initiative / passes", start),
        _ => stat("initiative", "Initiative", start),
    }];
    all.push(match c.impact_armor {
        Some(impact) => stat(
            "armor",
            "Armor, ballistic / impact",
            format!("{} / {impact}", c.effective_armor),
        ),
        None => stat("armor", "Armor", c.effective_armor),
    });
    if let Some(sr6) = &c.sr6 {
        // Armor only counts for the Defense Rating.
        all.pop();
        let actions = format!("{} / {}", sr6.major_actions, sr6.minor_actions);
        let lift = format!("{} / {} kg", sr6.lift_kg, sr6.lift_overhead_kg);
        all.extend([
            stat("defense_rating", "Defense Rating", sr6.defense_rating),
            stat(
                "unarmed",
                "Unarmed Attack Rating",
                sr6.unarmed_attack_rating,
            ),
            stat("actions", "Major / Minor Actions", actions),
            stat("lift", "Lift / overhead", lift),
        ]);
    }
    for special in &c.arms.special_armor {
        all.push(Stat {
            id: format!("armor_{}", special.against.to_lowercase().replace(' ', "_")),
            label: format!("{} {}", t("Armor against"), special.against),
            value: special.rating.to_string(),
            note: String::new(),
        });
    }
    if c.initiation_grade > 0 {
        all.push(stat("initiation", "Initiate grade", c.initiation_grade));
    }
    if c.submersion_grade > 0 {
        all.push(stat("submersion", "Submersion grade", c.submersion_grade));
    }
    let limit = |l: &crate::engine::pools::Pool| Stat {
        id: format!("limit_{}", l.name.to_lowercase().replace(' ', "_")),
        label: format!("{} {}", l.name, t("limit")),
        value: l.value.to_string(),
        note: String::new(),
    };
    all.extend(c.pools.limits.iter().map(limit));
    let test = |p: &crate::engine::pools::Pool| Row {
        cells: vec![
            p.name.clone(),
            if p.immune {
                t("immune")
            } else {
                p.value.to_string()
            },
        ],
        details: vec![situational(&p.situational)],
        depth: 0,
    };
    let columns = vec![wide("test", "Test"), number("dice", "Dice")];
    let tests = c.pools.tests.iter().map(test).collect();
    let limits = c.pools.limits.iter().filter(|l| !l.situational.is_empty());
    let limits: Vec<String> = limits
        .map(|l| format!("{} {}: {}", l.name, t("limit"), situational(&l.situational)))
        .collect();
    let blocks = [
        stats(all),
        text("", &limits.join("\n")),
        Table::block("", columns, tests),
    ];
    section(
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
        (Some(_), _) => (t("Core"), t("Matrix")),
        (_, 0) => (t("Condition Monitor"), String::new()),
        _ => (t("Physical"), t("Stun")),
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
        all.push(Monitor::new(t("Overflow"), sr6.play.overflow.into(), 0));
    }
    let edge = c.computed_attributes.edge;
    all.push(own(t("Edge"), edge, c.condition.edge_spent));
    let filled = |map: &BTreeMap<String, u32>, id: &str| map.get(id).copied().unwrap_or(0);
    let matrix = |name: &str| format!("{name}, {}", t("Matrix"));
    for d in &c.matrix.devices {
        let filled = filled(&c.condition.matrix, &d.item_id);
        all.push(Monitor::new(matrix(&d.name), d.boxes.into(), filled));
    }
    for v in &c.vehicles {
        let damage = filled(&c.condition.vehicles, &v.item_id);
        all.push(Monitor::new(
            v.name.clone(),
            v.condition_monitor.into(),
            damage,
        ));
        if let Some(boxes) = v.matrix_monitor {
            let damage = filled(&c.condition.matrix, &v.item_id);
            all.push(Monitor::new(matrix(&v.name), boxes.into(), damage));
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
    section(
        "monitors",
        "Condition Monitors",
        all.into_iter().map(Block::Monitor),
    )
}

pub(super) fn movement(s: &Subject) -> Section {
    let rows = s.character.movement.iter().map(|m| {
        let way = match m.way.as_str() {
            "Ground" => t("On foot"),
            "Swim" => t("Swimming"),
            "Fly" => t("Flying"),
            other => other.to_string(),
        };
        let metres = |n: f64| {
            if n > 0.0 {
                format!("{n} m")
            } else {
                String::new()
            }
        };
        let sprint = metres(m.sprint);
        let name = joined([way, m.form.clone()]);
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
        wide("way", "Way"),
        number("walk", "Walking"),
        number("run", "Running"),
        number("sprint", "Each hit sprinting"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("movement", "Movement in a Combat Turn", table)
}

pub(super) fn skills(s: &Subject, options: &Options) -> Section {
    let c = s.character;
    let learned = |name: &str| c.base.skills.iter().find(|s| s.name == name);
    let mut all: Vec<_> = c.pools.skills.iter().filter(|p| !p.knowledge).collect();
    all.retain(|p| p.rating > 0 || options.untrained || learned(&p.name).is_some());
    let category = |name: &str| learned(name).map_or("", |s| &s.category);
    match options.skills {
        SkillOrder::Name => all.sort_by(|a, b| a.name.cmp(&b.name)),
        SkillOrder::Rating => {
            all.sort_by(|a, b| (b.rating, &a.name).cmp(&(a.rating, &b.name)));
        }
        SkillOrder::Category => {
            all.sort_by(|a, b| (category(&a.name), &a.name).cmp(&(category(&b.name), &b.name)));
        }
    }
    let rows = all.into_iter().map(|p| Row {
        cells: vec![
            p.name.clone(),
            p.attribute.clone(),
            p.rating.to_string(),
            dice(p.pool),
            match options.skills {
                SkillOrder::Category => category(&p.name).to_string(),
                _ => String::new(),
            },
        ],
        details: vec![
            specializations(&p.specializations),
            situational(&p.situational),
        ],
        depth: 0,
    });
    let columns = vec![
        wide("skill", "Skill"),
        number("attribute", "Attribute"),
        number("rating", "Rating"),
        number("dice", "Dice"),
        wide("category", "Category"),
    ];
    section(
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
        cells: vec![g.name.clone(), g.rating.to_string()],
        details: vec![g.skills.join(", ")],
        depth: 0,
    });
    let columns = vec![wide("group", "Group"), number("rating", "Rating")];
    let table = Table::block("", columns, rows.collect());
    section("groups", "Skill Groups", table)
}

pub(super) fn knowledge(s: &Subject) -> Section {
    let c = s.character;
    let pool = |name: &str| {
        let mut all = c.pools.skills.iter();
        all.find(|p| p.knowledge && p.name == name)
    };
    let own = c.base.knowledge_skills.iter().map(|k| {
        let rating = match (k.native, c.base.edition) {
            (true, _) => t("native"),
            // Knowledge has no ratings there, and languages have named levels.
            (_, Edition::SR6) if k.category != "Language" => String::new(),
            (_, Edition::SR6) => match k.rating {
                0 | 1 => t("basic"),
                2 => t("specialist"),
                _ => t("expert"),
            },
            _ => k.rating.to_string(),
        };
        let pool = pool(&k.name).filter(|_| !k.native);
        Row {
            cells: vec![
                k.name.clone(),
                k.category.clone(),
                rating,
                pool.and_then(|p| p.pool)
                    .map_or(String::new(), |p| p.to_string()),
            ],
            details: vec![
                specializations(&k.specializations),
                pool.map_or(String::new(), |p| situational(&p.situational)),
            ],
            depth: 0,
        }
    });
    let known = |name: &str| c.base.knowledge_skills.iter().any(|k| k.name == name);
    let software = c.pools.skills.iter();
    let software = software.filter(|p| p.knowledge && p.rating > 0 && !known(&p.name));
    let software = software.map(|p| Row {
        cells: vec![
            p.name.clone(),
            t("software"),
            p.rating.to_string(),
            dice(p.pool),
        ],
        ..Default::default()
    });
    let columns = vec![
        wide("skill", "Skill"),
        wide("category", "Category"),
        number("rating", "Rating"),
        number("dice", "Dice"),
    ];
    let table = Table::block("", columns, own.chain(software).collect());
    section("knowledge", "Knowledge and Languages", table)
}

/// A quality with what was picked for it. SR4 imports have that in the name already.
fn quality_name(q: &crate::model::qualities::Quality) -> String {
    let mut out = q.name.clone();
    if q.level > 0 {
        out += &format!(" {}", q.level);
    }
    if !q.choice.is_empty() && !q.name.ends_with(&format!("({})", q.choice)) {
        out += &format!(" ({})", q.choice);
    }
    out
}

pub(super) fn qualities(s: &Subject) -> Section {
    let base = &s.character.base;
    let mut all: Vec<_> = base.qualities.iter().collect();
    all.sort_by_key(|q| q.quality_type != crate::model::qualities::QualityType::Positive);
    let rows = all.into_iter().map(|q| {
        let guid = q.data.as_ref().and_then(|d| d["guid"].as_str());
        Row {
            cells: vec![
                quality_name(q),
                match q.free {
                    true => t("free"),
                    false => q.cost.to_string(),
                },
                place(&q.source, &q.page),
            ],
            details: vec![q.option.clone(), own_note(s, guid.unwrap_or(&q.id))],
            depth: 0,
        }
    });
    let cost = match base.edition {
        Edition::SR4 => number("cost", "Points"),
        _ => number("cost", "Karma"),
    };
    let columns = vec![wide("quality", "Quality"), cost, number("place", "Rules")];
    let table = Table::block("", columns, rows.collect());
    section("qualities", "Qualities", table)
}

pub(super) fn critter_powers(s: &Subject) -> Section {
    let rows = s.character.critter.powers.iter().map(|p| {
        let rating = if p.rating > 0 {
            p.rating.to_string()
        } else {
            String::new()
        };
        let choice = match p.choice.as_str() {
            "" => String::new(),
            choice => format!("({choice})"),
        };
        let name = [p.name.clone(), choice].join(" ").trim().to_string();
        Row {
            cells: vec![name, rating, place(&p.source, &p.page)],
            details: vec![p.details.clone(), own_note(s, &p.item_id)],
            depth: 0,
        }
    });
    let columns = vec![
        wide("power", "Power"),
        number("rating", "Rating"),
        number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("critter", "Powers of Critters", table)
}

pub(super) fn martial_arts(s: &Subject) -> Section {
    let items = &s.character.base.items;
    let mine = items.iter().filter(|i| i.kind == ART || i.kind == MANEUVER);
    let rows = mine.map(|i| {
        let learned = i.children.iter().map(|c| c.name.clone());
        Row {
            cells: vec![
                i.name.clone(),
                if i.kind == ART {
                    t("style")
                } else {
                    t("maneuver")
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
        wide("art", "Name"),
        wide("kind", "Kind"),
        number("rating", "Rating"),
        number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("martial", "Martial Arts", table)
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
        let mut name = item.name.clone();
        if !item.choice.is_empty() {
            name += &format!(" ({})", item.choice);
        }
        let loaded = |rounds: i32| match rounds {
            0 => String::new(),
            n => format!("{n} {}", t("rounds")),
        };
        let facts = joined([
            more(item),
            item.grade
                .as_ref()
                .map_or(String::new(), |g| g.name.clone()),
            if item.equipped || item.included {
                String::new()
            } else {
                t("not in use")
            },
            if item.bonded {
                t("bonded")
            } else {
                String::new()
            },
            if item.active {
                t("active")
            } else {
                String::new()
            },
            loaded(item.rounds),
            named("at", &item.stored),
            named("overclocked", &item.overclocked),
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
        wide("name", "Name"),
        number("rating", "Rating"),
        number("quantity", "Number"),
        wide("facts", "About it"),
        number("place", "Rules"),
    ];
    Table::block(title, columns, rows)
}

/// Rows for belongings from before things had parts: a name, a number and its place in the rules.
fn plain(title: &str, rows: Vec<(String, String, String)>) -> Option<Block> {
    let rows = rows.into_iter().map(|(name, facts, place)| Row {
        cells: vec![name, facts, place],
        ..Default::default()
    });
    let columns = vec![
        wide("name", "Name"),
        wide("facts", "About it"),
        number("place", "Rules"),
    ];
    Table::block(title, columns, rows.collect())
}

pub(super) fn armor(s: &Subject) -> Section {
    let c = s.character;
    let value = |item: &OwnedItem| {
        let mut worn = c.belongings.armor.iter();
        let value = worn.find(|a| a.id == item.id).map(|a| a.armor_value);
        match (item.field("b"), item.field("i")) {
            ("", _) => value.map_or(String::new(), |v| named("armor", v)),
            (b, i) => format!("{} {b}/{i}", t("armor")),
        }
    };
    let old = c.base.armor.iter();
    let old = old.map(|a| {
        let armor = named("armor", a.armor_value);
        (a.name.clone(), armor, place(&a.source, &a.page))
    });
    let blocks = [
        things(s, "", |i| i.file() == "armor", &value),
        plain("", old.collect()),
    ];
    section("armor", "Armor", blocks.into_iter().flatten())
}

pub(super) fn augmentations(s: &Subject) -> Section {
    let c = s.character;
    let essence = |item: &OwnedItem| {
        let mut all = c.belongings.augmentations.iter();
        let own = all.find(|a| a.id == item.id);
        own.map_or(String::new(), |a| {
            let percent = f64::from(a.grade_percent.unwrap_or(100));
            named(
                "Essence",
                format!("{:.2}", f64::from(a.essence_cost) * percent / 10_000.0),
            )
        })
    };
    let old = c.base.augmentations.iter();
    let old = old.map(|a| {
        let essence = format!("{:.2}", f64::from(a.essence_cost) / 100.0);
        (
            a.name.clone(),
            named("Essence", essence),
            place(&a.source, &a.page),
        )
    });
    let blocks = [
        things(s, "", OwnedItem::is_ware, &essence),
        plain("", old.collect()),
    ];
    section(
        "augmentations",
        "Augmentations",
        blocks.into_iter().flatten(),
    )
}

pub(super) fn gear(s: &Subject) -> Section {
    let old = s.character.base.gear.iter();
    let old = old.map(|g| {
        let rating = g.rating.map_or(String::new(), |r| named("rating", r));
        (g.name.clone(), rating, place(&g.source, &g.page))
    });
    let blocks = [
        things(s, "", |i| i.file() == "gear", &|_| String::new()),
        plain("", old.collect()),
    ];
    section("gear", "Gear", blocks.into_iter().flatten())
}

pub(super) fn drugs(s: &Subject) -> Section {
    let rows = s.character.drugs.iter().map(|d| Row {
        cells: vec![
            d.name.clone(),
            d.quantity.to_string(),
            if d.taken { t("taken") } else { String::new() },
        ],
        details: vec![d.facts.join("; "), own_note(s, &d.item_id)],
        depth: 0,
    });
    let columns = vec![
        wide("name", "Name"),
        number("quantity", "Number"),
        wide("facts", "About it"),
    ];
    let listed = |i: &OwnedItem| s.character.drugs.iter().any(|d| d.item_id == i.id);
    let parts = |i: &OwnedItem| i.kind == drugs::DRUG && (!listed(i) || !i.children.is_empty());
    let blocks = [
        Table::block("", columns, rows.collect()),
        things(s, "", parts, &|_| String::new()),
    ];
    section("drugs", "Drugs", blocks.into_iter().flatten())
}

pub(super) fn lifestyles(s: &Subject) -> Section {
    let level = |i: &OwnedItem| match i.field("baselifestyle") {
        base if base == i.name => String::new(),
        base => base.to_string(),
    };
    let table = things(s, "", |i| i.file() == "lifestyles", &level);
    section("lifestyles", "Lifestyles", table)
}

/// What there is to say about a contact without any number.
fn about(c: &Contact) -> Vec<String> {
    let told = |label: String, value: &str| match value.trim() {
        "" => String::new(),
        value => format!("{label}: {value}"),
    };
    let short = joined([
        if c.enemy { t("enemy") } else { String::new() },
        if c.group { t("group") } else { String::new() },
        if c.family { t("family") } else { String::new() },
        if c.blackmail {
            t("blackmailed")
        } else {
            String::new()
        },
        if c.pet { t("pet") } else { String::new() },
        c.metatype.clone(),
        c.gender.clone(),
        c.age.clone(),
        c.location.clone(),
        c.group_name.clone(),
    ]);
    vec![
        short,
        told(t("How they know each other"), &c.relation),
        told(t("Paid with"), &c.payment),
        told(t("Hobby or vice"), &c.hobby),
        told(t("Personal life"), &c.personal_life),
        c.notes.clone(),
    ]
}

fn contact_name(c: &Contact) -> String {
    let known = [&c.name, &c.archetype].into_iter().find(|n| !n.is_empty());
    known.cloned().unwrap_or_else(|| t("Unnamed contact"))
}

fn pictures(s: &Subject) -> Vec<Block> {
    let contacts = &s.character.base.contacts;
    let all = s.extras.portraits.iter().enumerate();
    let picture = |(portrait, p): (usize, &crate::model::details::Portrait)| {
        let of = contacts.iter().find(|c| c.id == p.contact_id)?;
        Some(Block::Picture {
            portrait,
            caption: contact_name(of),
        })
    };
    all.filter_map(picture).collect()
}

pub(super) fn contacts(s: &Subject) -> Section {
    let rows = s.character.base.contacts.iter().map(|c| {
        let reach = &c.reach;
        let reach = joined([
            named("members", some(reach.members)),
            named("area", some(reach.area)),
            named("resources", some(reach.resources)),
            named("magic", some(reach.magic)),
            named("Matrix", some(reach.matrix)),
        ]);
        let mut details = about(c);
        details.push(reach);
        details.push(named(
            "favors",
            if c.favors == 0 {
                String::new()
            } else {
                signed(c.favors)
            },
        ));
        Row {
            cells: vec![
                contact_name(c),
                if c.name.is_empty() {
                    String::new()
                } else {
                    c.archetype.clone()
                },
                c.connection.to_string(),
                c.loyalty.to_string(),
            ],
            details,
            depth: 0,
        }
    });
    let columns = vec![
        wide("name", "Name"),
        wide("archetype", "What they do"),
        number("connection", "Connection"),
        number("loyalty", "Loyalty"),
    ];
    let table = Table::block("", columns, rows.collect());
    let blocks = table.into_iter().chain(pictures(s));
    section("contacts", "Contacts", blocks)
}

fn some(n: u8) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}

pub(super) fn reputation(s: &Subject) -> Section {
    let rows = s.character.people.scores.iter();
    let rows = rows.filter(|r| r.total != 0 || !r.parts.is_empty());
    let rows = rows.map(|r| {
        let what = match r.what {
            Standing::StreetCred => t("Street cred"),
            Standing::Notoriety => t("Notoriety"),
            Standing::PublicAwareness => t("Public awareness"),
            Standing::Astral => t("Astral reputation"),
            Standing::Wild => t("Wild reputation"),
            Standing::Reputation => t("Reputation"),
            Standing::Heat => t("Heat"),
        };
        let parts = r.parts.iter();
        let parts = parts.map(|p| format!("{} {}", p.label, signed(p.value)));
        Row {
            cells: vec![what, r.faction.clone(), r.total.to_string()],
            details: vec![parts.collect::<Vec<_>>().join(", ")],
            depth: 0,
        }
    });
    let columns = vec![
        wide("what", "What"),
        wide("faction", "With"),
        number("total", "Total"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("reputation", "Reputation", table)
}

pub(super) fn background(s: &Subject) -> Section {
    let d = &s.extras.details;
    let blocks = [
        text(&t("Concept"), &d.concept),
        text(&t("Description"), &d.description),
        text(&t("Background"), &d.background),
        text(&t("About the group"), &d.group_notes),
    ];
    section("background", "Background", blocks.into_iter().flatten())
}

pub(super) fn notes(s: &Subject) -> Section {
    let blocks = [
        text("", &s.character.base.notes),
        text(&t("From play"), &s.extras.details.game_notes),
    ];
    section("notes", "Notes", blocks.into_iter().flatten())
}

/// What the table plays in another way than the rulebook.
pub(super) fn house_rules(s: &Subject) -> Section {
    let base = &s.character.base;
    let Some(build) = &base.build else {
        return section("house_rules", "House Rules", []);
    };
    let house = &build.house;
    let shown = |fact: &RuleFact, value: i32| match fact.kind {
        RuleKind::Number => value.to_string(),
        RuleKind::Percent => format!("{value} %"),
        RuleKind::Nuyen => format!("{} ¥", grouped(value.into())),
        RuleKind::Switch if value == 0 => t("no"),
        RuleKind::Switch => t("yes"),
    };
    let facts = rule_table::list(base.edition).into_iter();
    let rows = facts.filter_map(|fact| {
        let changed = house.rules.get(&fact.rule).or(build.rules.get(&fact.rule));
        let value = *changed.filter(|v| fact.usual != Some(**v))?;
        let usual = fact.usual.map(|u| shown(&fact, u));
        Some(Row {
            cells: vec![
                fact.label.clone(),
                shown(&fact, value),
                usual.unwrap_or_default(),
            ],
            ..Default::default()
        })
    });
    let columns = vec![
        wide("name", "Rule"),
        number("value", "Here"),
        number("usual", "Usually"),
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
        text(&t("Only these books"), &books.unwrap_or_default()),
        text(&t("Custom data"), &data),
    ];
    section("house_rules", "House Rules", blocks.into_iter().flatten())
}

pub(super) fn calendar(s: &Subject) -> Section {
    let rows = s.character.people.calendar.iter().map(|w| Row {
        cells: vec![w.year.to_string(), w.week.to_string(), w.notes.clone()],
        ..Default::default()
    });
    let columns = vec![
        number("year", "Year"),
        number("week", "Week"),
        wide("notes", "What happened"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("calendar", "Calendar", table)
}

pub(super) fn accounts(s: &Subject) -> Section {
    let change = |n: i64| match n {
        0 => String::new(),
        n if n > 0 => format!("+{}", grouped(n)),
        n => grouped(n),
    };
    let rows = s.accounts.lines.iter().map(|l| Row {
        cells: vec![
            l.date.get(..10).unwrap_or(&l.date).to_string(),
            l.reason.clone(),
            change(l.karma.into()),
            change(l.nuyen),
            l.karma_left.to_string(),
            grouped(l.nuyen_left),
        ],
        ..Default::default()
    });
    let columns = vec![
        number("date", "Date"),
        wide("reason", "What for"),
        number("karma", "Karma"),
        number("nuyen", "Nuyen"),
        number("karma_left", "Karma left"),
        number("nuyen_left", "Nuyen left"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("accounts", "Karma and Nuyen", table)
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
    let table = things(s, "", |i| !shown(s, i), &custom);
    let vehicles = s.character.base.vehicles.iter();
    let vehicles = vehicles.map(|v| (v.name.clone(), String::new(), place(&v.source, &v.page)));
    let weapons = s.character.base.weapons.iter();
    let weapons = weapons.map(|w| (w.name.clone(), w.damage.clone(), place(&w.source, &w.page)));
    let old = plain("", vehicles.chain(weapons).collect());
    section("other", "Other Things", table.into_iter().chain(old))
}

/// A bonus that the player made up says what it does.
fn custom(item: &OwnedItem) -> String {
    let bonus = &item.data["bonus"]["specificattribute"];
    let value = |field: &str| bonus[field].as_str().unwrap_or("").to_string();
    match bonus {
        Value::Object(_) => format!("{} {}", value("name"), value("val"))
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
            add(&r.source, joined([r.text.clone(), named("Edge", edge)]));
        }
        // Those from a page of the rules are open to anyone.
        let now = |id: &str| c.condition.states.get(id).is_some_and(|n| *n > 0);
        let states = sr6.play.states.iter();
        for state in states.filter(|s| !s.source.starts_with("p. ") || now(&s.id)) {
            add(
                &state.source,
                joined([state.label.clone(), state.text.clone()]),
            );
        }
        for note in &sr6.arts.notes {
            add(&note.name, note.lines.join("; "));
        }
    }
    let columns = vec![wide("source", "From"), wide("text", "What to keep in mind")];
    let table = Table::block("", columns, rows);
    // "Thing: tag: problem" is for those who look after the game data.
    let tag = |part: &&str| part.is_empty() || part.contains(|c: char| !c.is_ascii_lowercase());
    let plain = |line: &String| line.split(": ").filter(tag).collect::<Vec<_>>().join(": ");
    let unapplied: Vec<String> = c.unapplied.iter().map(plain).collect();
    let unapplied = text(&t("Not counted in the numbers"), &unapplied.join("\n"));
    section(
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
        stats.retain(|s| !["karma", "nuyen", "career_karma"].contains(&s.id.as_str()));
    }
    let list = |all: Vec<String>| all.join("\n");
    let contacts = base.contacts.iter().map(|c| {
        let mut said = vec![contact_name(c)];
        if !c.name.is_empty() {
            said.push(c.archetype.clone());
        }
        said.extend(about(c));
        joined(said)
    });
    let homes = base.items.iter().filter(|i| i.file() == "lifestyles");
    let languages = base
        .knowledge_skills
        .iter()
        .filter(|k| k.category == "Language");
    let more = [
        text(&t("Concept"), &s.extras.details.concept),
        text(&t("Description"), &s.extras.details.description),
        text(&t("Background"), &s.extras.details.background),
        text(
            &t("Languages"),
            &list(languages.map(|k| k.name.clone()).collect()),
        ),
        text(&t("Contacts"), &list(contacts.collect())),
        text(
            &t("Lifestyles"),
            &list(homes.map(|h| h.name.clone()).collect()),
        ),
        text(&t("About the group"), &s.extras.details.group_notes),
        text(&t("Notes"), &base.notes),
    ];
    section(
        "dossier",
        "Dossier",
        who.into_iter().chain(more.into_iter().flatten()),
    )
}

pub(super) fn or_empty(n: i32) -> String {
    if n == 0 { String::new() } else { n.to_string() }
}
