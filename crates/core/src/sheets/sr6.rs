//! Weapons, magic, Matrix and vehicles in SR6.

use super::classic::{grades, parts};
use super::common::{initiative, or_empty, own_note, section, specializations, things};
use super::words::t;
use super::{
    Block, Row, Section, Stat, Subject, Table, dice, joined, named, number, stat, text, wide,
};
use crate::engine::sr6::Sr6Sheet;
use crate::engine::sr6_gear::{arms::Sr6Weapon, rides::Sr6Vehicle};
use crate::engine::sr6_magic::tradition::PREPARATION;
use crate::engine::sr6_magic::{Points, Sr6Magic};
use crate::engine::sr6_matrix::emerged::Sr6Resonance;
use crate::model::{edition::Edition, items::OwnedItem};

/// Kinds that only SR6 shows in a section of their own.
pub(super) const PREPARED: [&str; 1] = [PREPARATION];

/// "10/9/–": attack ratings from close to extreme range.
fn ratings<'a>(all: impl IntoIterator<Item = &'a Option<i32>>) -> String {
    let all = all.into_iter().map(|r| dice(*r));
    all.collect::<Vec<_>>().join("/")
}

fn duration(short: &str) -> String {
    match short {
        "I" => t("instant"),
        "S" => t("sustained"),
        "L" => t("limited"),
        "P" => t("permanent"),
        other => other.to_string(),
    }
}

fn weapon(s: &Subject, w: &Sr6Weapon) -> Row {
    let modes = w.modes.iter().map(|m| {
        let numbers = format!("{} {}", t("AR"), ratings(&m.attack_ratings));
        format!("{}: {}, {}", m.name, numbers, m.damage)
    });
    let loaded = w.ammunition.iter().find(|a| a.id == w.loaded);
    Row {
        cells: vec![
            w.name.clone(),
            dice(w.pool),
            w.damage.clone(),
            ratings(&w.attack_ratings),
            w.modes
                .iter()
                .map(|m| m.name.clone())
                .collect::<Vec<_>>()
                .join("/"),
            w.magazines.join(" / "),
        ],
        details: vec![
            named("with", w.parts.join(", ")),
            joined([w.skill.clone(), w.specialization.clone(), w.holder.clone()]),
            modes.collect::<Vec<_>>().join("; "),
            joined([
                named("loaded with", loaded.map_or("", |a| &a.name)),
                named("rounds left", or_empty(w.rounds)),
                named(
                    "metres thrown",
                    w.thrown.map_or(String::new(), |m| m.to_string()),
                ),
            ]),
            w.notes.join("; "),
            own_note(s, &w.id),
        ],
        depth: 0,
    }
}

fn weapon_table(s: &Subject, all: &[Sr6Weapon]) -> Option<Block> {
    let columns = vec![
        wide("weapon", "Weapon"),
        number("dice", "Dice"),
        number("damage", "Damage"),
        number("attack_rating", "Attack Ratings"),
        number("mode", "Mode"),
        number("ammo", "Ammo"),
    ];
    Table::block("", columns, all.iter().map(|w| weapon(s, w)).collect())
}

pub(super) fn weapons(s: &Subject, sr6: &Sr6Sheet) -> Section {
    let listed = |i: &OwnedItem| sr6.weapons.iter().any(|w| w.id == i.id);
    let deep = |i: &OwnedItem| i.children.iter().any(|p| !p.children.is_empty());
    let rest = |i: &OwnedItem| i.file() == "weapons" && (!listed(i) || deep(i));
    let blocks = [
        weapon_table(s, &sr6.weapons),
        things(s, &t("In full"), rest, &|_| String::new()),
    ];
    section("weapons", "Weapons", blocks.into_iter().flatten())
}

fn used(points: &Option<Points>, hundredths: bool) -> String {
    let shown = |n: i32| match hundredths {
        true => format!("{:.2}", f64::from(n) / 100.0),
        false => n.to_string(),
    };
    points.as_ref().map_or(String::new(), |p| {
        format!("{} / {}", shown(p.used), shown(p.available))
    })
}

fn some(n: Option<i32>) -> String {
    n.map_or(String::new(), |n| n.to_string())
}

fn tradition(m: &Sr6Magic) -> Section {
    let mut all = vec![
        stat(
            "tradition",
            "Tradition",
            m.tradition.as_deref().unwrap_or(""),
        ),
        stat("drain", "Dice against drain", some(m.drain)),
        stat(
            "power_drain",
            "Dice against drain of powers",
            some(m.power_drain),
        ),
        stat(
            "attack_rating",
            "Attack Rating of spells",
            some(m.attack_rating),
        ),
        stat("adjustments", "Changes to a spell", or_empty(m.adjustments)),
        stat(
            "sustains",
            "Spells sustained for free",
            or_empty(m.sustains),
        ),
        stat(
            "spirit_force",
            "Force of spirits",
            used(&m.spirit_force, false),
        ),
        stat(
            "power_points",
            "Power points used",
            used(&m.power_points, true),
        ),
        stat("lost", "Magic lost", or_empty(m.lost)),
        stat(
            "grade_drain",
            "Dice against drain with a Minor Action",
            or_empty(m.grade_drain),
        ),
        stat(
            "grade_shield",
            "Dice to boost defense",
            or_empty(m.grade_shield),
        ),
    ];
    if let Some(a) = &m.astral {
        all.extend([
            stat("assensing", "Reading auras", a.assensing),
            stat("astral_defense", "Astral defense", a.defense),
            stat(
                "astral_defense_rating",
                "Astral Defense Rating",
                a.defense_rating,
            ),
            stat("astral_resist", "Resisting astral damage", a.resist),
            stat("astral_unarmed", "Astral combat, unarmed", some(a.unarmed)),
            stat(
                "astral_unarmed_damage",
                "Its damage",
                some(a.unarmed_damage),
            ),
            stat(
                "astral_weapon",
                "Astral combat with a weapon focus",
                some(a.weapon),
            ),
        ]);
        if let Some(p) = &a.projection {
            let start = initiative(Edition::SR6, p.initiative, p.initiative_dice);
            all.push(stat("astral_initiative", "Astral initiative", start));
            all.push(stat("astral_hours", "Hours outside the body", p.hours));
        }
    }
    all.retain(|s| !s.value.is_empty());
    let mentor = m.mentor.iter().map(|m| Row {
        cells: vec![m.name.clone(), some(m.resist)],
        details: m.advantages.iter().chain([&m.drawback]).cloned().collect(),
        depth: 0,
    });
    let mentors = vec![
        wide("mentor", "Mentor spirit"),
        number("resist", "Dice against its drawback"),
    ];
    let rolls = m.rolls.iter().map(|r| {
        let kinds = r
            .by_kind
            .iter()
            .map(|(kind, dice)| format!("{kind} {dice}"));
        Row {
            cells: vec![r.name.clone(), r.pool.to_string()],
            details: vec![kinds.collect::<Vec<_>>().join(", "), r.notes.join("; ")],
            depth: 0,
        }
    });
    let tests = vec![wide("test", "Test"), number("dice", "Dice")];
    let blocks = [
        Some(Block::Stats { stats: all }),
        Table::block("", mentors, mentor.collect()),
        Table::block("", tests, rolls.collect()),
        text("", &m.problems.join("\n")),
    ];
    section("tradition", "Magic", blocks.into_iter().flatten())
}

fn spells(s: &Subject, m: &Sr6Magic) -> Section {
    let own = |id: &str| s.character.base.spells.iter().find(|s| s.id == id);
    let page = |id: &str| own(id).map_or(String::new(), |s| super::place(&s.source, &s.page));
    let rows = m.spells.iter().map(|p| Row {
        cells: vec![
            p.name.clone(),
            p.category.clone(),
            p.range.clone(),
            duration(&p.duration),
            p.damage.clone(),
            match p.attack_ratings.as_slice() {
                [] => some(p.attack_rating),
                all => ratings(all),
            },
            dice(p.pool),
            p.drain.to_string(),
            page(&p.id),
        ],
        details: vec![
            joined([
                p.keywords.clone(),
                named("metres around", or_empty(p.radius)),
                named("drain for each further hit", or_empty(p.drain_per_hit)),
            ]),
            own_note(s, &p.id),
        ],
        depth: 0,
    });
    let columns = vec![
        wide("spell", "Spell"),
        wide("category", "Category"),
        number("range", "Range"),
        number("duration", "Lasts"),
        number("damage", "Damage"),
        number("attack_rating", "Attack Ratings"),
        number("dice", "Dice"),
        number("drain", "Drain"),
        number("place", "Rules"),
    ];
    let rituals = m.rituals.iter().map(|r| Row {
        cells: vec![
            r.name.clone(),
            dice(r.pool),
            r.threshold.to_string(),
            r.reagents.to_string(),
            r.drain_dice.to_string(),
            page(&r.id),
        ],
        details: vec![r.keywords.clone()],
        depth: 0,
    });
    let of_rituals = vec![
        wide("ritual", "Ritual"),
        number("dice", "Dice"),
        number("threshold", "Threshold"),
        number("reagents", "Reagents"),
        number("drain", "Dice of drain"),
        number("place", "Rules"),
    ];
    let prepared = m.preparations.iter().map(|p| Row {
        cells: vec![
            p.name.clone(),
            p.trigger.clone(),
            p.potency.to_string(),
            p.pool.to_string(),
            p.damage.clone(),
            or_empty(p.hours),
        ],
        ..Default::default()
    });
    let preparations = vec![
        wide("preparation", "Preparation"),
        wide("trigger", "Trigger"),
        number("potency", "Potency"),
        number("dice", "Dice"),
        number("damage", "Damage"),
        number("hours", "Hours left"),
    ];
    let blocks = [
        Table::block("", columns, rows.collect()),
        Table::block("", of_rituals, rituals.collect()),
        Table::block("", preparations, prepared.collect()),
    ];
    section("spells", "Spells and Rituals", blocks.into_iter().flatten())
}

fn powers(m: &Sr6Magic) -> Section {
    let rows = m.powers.iter().map(|p| Row {
        cells: vec![
            p.name.clone(),
            if p.levels {
                p.level.to_string()
            } else {
                String::new()
            },
            p.activation.clone(),
            some(p.roll),
            or_empty(p.drain),
            or_empty(p.initiative),
            format!("{:.2}", f64::from(p.cost) / 100.0),
        ],
        ..Default::default()
    });
    let columns = vec![
        wide("power", "Power"),
        number("level", "Level"),
        wide("activation", "Activation"),
        number("dice", "Dice"),
        number("drain", "Drain"),
        number("initiative", "Initiative"),
        number("points", "Points"),
    ];
    section(
        "powers",
        "Adept Powers",
        Table::block("", columns, rows.collect()),
    )
}

fn spirits(s: &Subject, m: &Sr6Magic) -> Section {
    let pairs = |all: &[(String, i32)]| {
        let all = all.iter().map(|(name, value)| format!("{name} {value}"));
        all.collect::<Vec<_>>().join(", ")
    };
    let rows = m.spirits.iter().map(|p| {
        let attacks = p.attacks.iter().map(|a| {
            format!(
                "{}: {}, {} {}",
                a.name,
                a.damage,
                t("AR"),
                ratings(&a.attack_ratings)
            )
        });
        let astral = initiative(Edition::SR6, p.astral_initiative, p.astral_initiative_dice);
        Row {
            cells: vec![
                p.name.clone(),
                p.force.to_string(),
                p.services.to_string(),
                initiative(Edition::SR6, p.initiative, p.initiative_dice),
                p.defense_rating.to_string(),
                p.monitor.to_string(),
            ],
            details: vec![
                pairs(&p.attributes),
                named("Astral initiative", astral),
                pairs(&p.skills),
                named("Powers:", p.powers.join(", ")),
                named("Weaknesses:", p.weaknesses.join(", ")),
                attacks.collect::<Vec<_>>().join("; "),
                own_note(s, &p.id),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("spirit", "Spirit"),
        number("force", "Force"),
        number("services", "Services"),
        number("initiative", "Initiative"),
        number("defense_rating", "Defense Rating"),
        number("boxes", "Boxes"),
    ];
    section(
        "spirits",
        "Spirits",
        Table::block("", columns, rows.collect()),
    )
}

fn foci(m: &Sr6Magic) -> Section {
    let rows = m.foci.iter().map(|f| Row {
        cells: vec![
            f.name.clone(),
            f.force.to_string(),
            joined([
                if f.bonded {
                    t("bonded")
                } else {
                    t("not bonded")
                },
                if f.bonded && !f.active {
                    t("off")
                } else {
                    String::new()
                },
            ]),
        ],
        ..Default::default()
    });
    let columns = vec![
        wide("focus", "Focus"),
        number("force", "Force"),
        wide("facts", "About it"),
    ];
    let reagents = m
        .reagents
        .iter()
        .map(|r| format!("{}: {}", r.name, r.drams));
    let reagents = reagents.collect::<Vec<_>>().join("\n");
    let blocks = [
        Table::block("", columns, rows.collect()),
        text(&t("Reagents, in drams"), &reagents),
    ];
    section("foci", "Foci", blocks.into_iter().flatten())
}

/// Dice of what qualities and powers let the character do.
pub(super) fn power_tests(sr6: &Sr6Sheet) -> Section {
    let rows = sr6.arts.tests.iter().map(|test| Row {
        cells: vec![
            test.name.clone(),
            test.dice.to_string(),
            test.against.clone(),
        ],
        details: vec![test.text.clone()],
        depth: 0,
    });
    let columns = vec![
        wide("name", "Name"),
        number("dice", "Dice"),
        wide("against", "Against"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("power_tests", "Powers in Play", table)
}

pub(super) fn magic(s: &Subject, sr6: &Sr6Sheet) -> Vec<Section> {
    let mut out = vec![];
    if let Some(m) = &sr6.magic {
        out.extend([
            tradition(m),
            spells(s, m),
            powers(m),
            spirits(s, m),
            foci(m),
        ]);
    }
    out.push(grades(s));
    out
}

fn resonance(r: &Sr6Resonance) -> [Section; 3] {
    let mut living: Vec<Stat> = r
        .attributes
        .iter()
        .map(|a| Stat {
            id: a.name.to_lowercase().replace(' ', "_"),
            label: a.name.clone(),
            value: (a.base + a.bonus).to_string(),
            note: a.from.clone(),
        })
        .collect();
    living.extend([
        stat("attack_rating", "Attack Rating", r.attack_rating),
        stat("form_fading", "Dice against fading of forms", r.form_fading),
        stat(
            "sprite_fading",
            "Dice against fading of sprites",
            r.sprite_fading,
        ),
        stat("tasking", "Tasking", some(r.tasking)),
        stat("autosofts", "Autosofts", r.autosofts.join(", ")),
    ]);
    living.retain(|s| !s.value.is_empty());
    let forms = r.forms.iter().map(|f| Row {
        cells: vec![
            f.name.clone(),
            f.test.clone(),
            if f.test.is_empty() {
                String::new()
            } else {
                dice(f.pool)
            },
            some(f.threshold),
            f.against.clone(),
            match f.duration.as_str() {
                "I" => t("at once"),
                other => duration(other),
            },
            some(f.fade),
            f.page.clone(),
        ],
        details: vec![f.summary.clone(), specializations(&f.specializations)],
        depth: 0,
    });
    let columns = vec![
        wide("form", "Form"),
        wide("test", "Test"),
        number("dice", "Dice"),
        number("threshold", "Threshold"),
        wide("against", "Against"),
        number("duration", "Lasts"),
        number("fading", "Fading"),
        number("place", "Page"),
    ];
    let sprites = r.sprites.iter().map(|p| {
        let powers = p.powers.iter();
        let powers = powers.map(|p| joined([p.name.clone(), p.test.clone(), p.summary.clone()]));
        let attributes = p.attributes.iter().map(i32::to_string);
        Row {
            cells: vec![
                p.name.clone(),
                p.level.to_string(),
                p.tasks.to_string(),
                attributes.collect::<Vec<_>>().join("/"),
                initiative(Edition::SR6, p.initiative, p.initiative_dice),
                p.condition_monitor.to_string(),
                if p.registered {
                    t("registered")
                } else {
                    String::new()
                },
            ],
            details: [named(
                "Skills:",
                format!("{} ({})", p.skills.join(", "), p.pool),
            )]
            .into_iter()
            .chain(powers)
            .collect(),
            depth: 0,
        }
    });
    let of_sprites = vec![
        wide("sprite", "Sprite"),
        number("level", "Level"),
        number("tasks", "Tasks"),
        number("attributes", "A/S/D/F"),
        number("initiative", "Initiative"),
        number("boxes", "Boxes"),
        wide("facts", "About it"),
    ];
    [
        section(
            "persona",
            "Living Persona",
            Some(Block::Stats { stats: living }),
        ),
        section(
            "forms",
            "Complex Forms",
            Table::block("", columns, forms.collect()),
        ),
        section(
            "sprites",
            "Sprites",
            Table::block("", of_sprites, sprites.collect()),
        ),
    ]
}

pub(super) fn matrix(sr6: &Sr6Sheet) -> Vec<Section> {
    let m = &sr6.matrix;
    let mut stats = vec![];
    if let Some(p) = &m.persona {
        stats.extend(p.attributes.iter().map(|a| Stat {
            id: a.name.to_lowercase().replace(' ', "_"),
            label: a.name.clone(),
            value: a.value.to_string(),
            note: String::new(),
        }));
        stats.extend([
            stat("attack_rating", "Attack Rating", p.attack_rating),
            stat("defense_rating", "Defense Rating", p.defense_rating),
            stat("noise", "Noise reduction", or_empty(p.noise_reduction)),
        ]);
    }
    for mode in m.modes.iter().filter(|m| m.needs.is_empty()) {
        stats.push(Stat {
            id: format!("initiative_{}", mode.name.to_lowercase().replace(' ', "_")),
            label: format!("{}, {}", t("Initiative"), mode.name),
            value: initiative(Edition::SR6, mode.initiative, mode.dice),
            note: String::new(),
        });
    }
    stats.retain(|s| !s.value.is_empty());
    let devices = m.devices.iter().map(|d| {
        let programs = d.programs.iter().map(|p| match p.running {
            true => p.name.clone(),
            false => format!("{} ({})", p.name, t("not running")),
        });
        let attributes = d.attributes.iter().map(i32::to_string);
        Row {
            cells: vec![
                d.name.clone(),
                if d.used { t("in use") } else { String::new() },
                d.device_rating.to_string(),
                attributes.collect::<Vec<_>>().join("/"),
                d.condition_monitor.to_string(),
                some(d.slots),
            ],
            details: vec![named("Programs:", programs.collect::<Vec<_>>().join(", "))],
            depth: 0,
        }
    });
    let columns = vec![
        wide("device", "Device"),
        wide("facts", "About it"),
        number("rating", "Device rating"),
        number("attributes", "A/S/D/F"),
        number("boxes", "Boxes"),
        number("slots", "Programs at once"),
    ];
    let actions = m.actions.iter().map(|a| Row {
        cells: vec![
            a.name.clone(),
            a.test.clone(),
            if a.test.is_empty() {
                String::new()
            } else {
                dice(a.pool)
            },
            some(a.threshold),
            [&a.defense, &a.other_defense]
                .into_iter()
                .filter(|d| !d.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" / "),
            a.page.clone(),
        ],
        ..Default::default()
    });
    let of_actions = vec![
        wide("action", "Action"),
        wide("test", "Test"),
        number("dice", "Dice"),
        number("threshold", "Threshold"),
        wide("against", "Against"),
        number("place", "Page"),
    ];
    let defenses = m.defenses.iter().map(|d| Row {
        cells: vec![d.name.clone(), d.value.to_string()],
        details: vec![joined([d.against.join(", "), d.note.clone()])],
        depth: 0,
    });
    let of_defenses = vec![wide("defense", "Defense"), number("dice", "Dice")];
    let blocks = [
        (!stats.is_empty()).then_some(Block::Stats { stats }),
        Table::block("", columns, devices.collect()),
        Table::block("", of_actions, actions.collect()),
        Table::block("", of_defenses, defenses.collect()),
    ];
    let mut out: Vec<Section> = m.resonance.iter().flat_map(resonance).collect();
    // Everyone has the numbers of the actions; without a persona they say nothing.
    let there = m.persona.is_some() || !m.devices.is_empty();
    let blocks = blocks.into_iter().flatten().filter(|_| there);
    out.push(section("matrix", "Matrix", blocks));
    out
}

fn vehicle(s: &Subject, v: &Sr6Vehicle) -> Block {
    let mut stats: Vec<Stat> = v
        .stats
        .iter()
        .map(|x| Stat {
            id: x.name.to_lowercase().replace(' ', "_"),
            label: x.name.clone(),
            value: x.value.clone(),
            note: String::new(),
        })
        .collect();
    stats.push(stat("boxes", "Boxes", v.condition_monitor));
    stats.push(stat("ram", "Ramming", &v.ram));
    if let Some(m) = &v.matrix {
        stats.extend([
            stat("matrix_rating", "Device rating", m.device_rating),
            stat("matrix_boxes", "Matrix boxes", m.condition_monitor),
            stat("matrix_defense", "Matrix defense", m.defense),
            stat(
                "matrix_defense_rating",
                "Matrix Defense Rating",
                m.defense_rating,
            ),
        ]);
    }
    let drivers = v.drivers.iter().map(|d| {
        let way = match (d.itself, d.vr.as_str()) {
            (true, _) => t("By itself"),
            (_, "") => t("Driven"),
            (_, "remote") => t("By remote, in VR"),
            (_, "jumped in") => t("Jumped in"),
            (_, other) => other.to_string(),
        };
        let start = d
            .initiative
            .map(|i| initiative(Edition::SR6, i, d.initiative_dice));
        let tests = d.tests.iter().map(|t| format!("{} {}", t.name, t.dice));
        Row {
            cells: vec![
                way,
                d.attack_rating.to_string(),
                d.defense_rating.to_string(),
                some(d.handling),
                some(d.shooting),
                start.unwrap_or_default(),
            ],
            details: vec![
                tests.collect::<Vec<_>>().join(", "),
                named("needs", d.needs.join(", ")),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("way", "Way"),
        number("attack_rating", "Attack Rating"),
        number("defense_rating", "Defense Rating"),
        number("handling", "Handling dice"),
        number("shooting", "Shooting dice"),
        number("initiative", "Initiative"),
    ];
    let programs = v.programs.iter().map(|p| p.name.clone());
    let programs = programs.collect::<Vec<_>>().join(", ");
    let own = s.character.base.items.iter().find(|i| i.id == v.id);
    let blocks = [
        Some(Block::Stats { stats }),
        Table::block("", columns, drivers.collect()),
        weapon_table(s, &v.weapons),
        text("", &named("Programs:", programs)),
    ];
    let parts = own.map(|own| parts(s, own)).unwrap_or_default();
    Block::Group {
        title: joined([v.name.clone(), v.category.clone()]),
        blocks: blocks.into_iter().flatten().chain(parts).collect(),
    }
}

pub(super) fn vehicles(s: &Subject, sr6: &Sr6Sheet) -> Section {
    let listed = |i: &OwnedItem| sr6.vehicles.iter().any(|v| v.id == i.id);
    let rest = |i: &OwnedItem| i.file() == "vehicles" && !listed(i);
    let blocks = sr6.vehicles.iter().map(|v| vehicle(s, v));
    let rest = things(s, "", rest, &|_| String::new());
    section("vehicles", "Vehicles and Drones", blocks.chain(rest))
}
