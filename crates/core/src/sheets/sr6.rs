//! Weapons, magic, Matrix and vehicles in SR6.

use super::classic::{grades, parts};
use super::common::{initiative_shown, or_empty, own_note, specializations, things};
use super::{Block, Row, Section, Stat, Subject, Table, dice, joined, text};
use crate::engine::sr6::Sr6Sheet;
use crate::engine::sr6_gear::{arms::Sr6Weapon, rides::Sr6Vehicle};
use crate::engine::sr6_magic::tradition::PREPARATION;
use crate::engine::sr6_magic::{Points, Sr6Magic};
use crate::engine::sr6_matrix::emerged::Sr6Resonance;
use crate::model::{edition::Edition, items::OwnedItem, said::Said};

/// Kinds that only SR6 shows in a section of their own.
pub(super) const PREPARED: [&str; 1] = [PREPARATION];

/// "10/9/–": attack ratings from close to extreme range.
fn ratings<'a>(all: impl IntoIterator<Item = &'a Option<i32>>) -> String {
    let all = all.into_iter().map(|r| dice(*r));
    all.collect::<Vec<_>>().join("/")
}

/// "Logic + Firewall", or only one of them.
fn sum(s: &Subject, of: &str) -> String {
    let parts = of.split(" + ");
    let parts = parts.map(|part| s.either(&["skills/skills", ""], part));
    parts.collect::<Vec<_>>().join(" + ")
}

fn all_said<'a>(s: &Subject, all: impl IntoIterator<Item = &'a Said>, between: &str) -> String {
    let all = all.into_iter().map(|said| s.language.said(said));
    all.collect::<Vec<_>>().join(between)
}

/// Names of what can be of any kind, and words of our own.
fn any(s: &Subject, all: &[String]) -> String {
    let all = all.iter().map(|one| s.either(&[""], one));
    all.collect::<Vec<_>>().join(", ")
}

fn duration(s: &Subject, short: &str) -> String {
    match short {
        "I" => s.t("instant"),
        "S" => s.t("sustained"),
        "L" => s.t("limited"),
        "P" => s.t("permanent"),
        other => other.to_string(),
    }
}

fn weapon(s: &Subject, w: &Sr6Weapon) -> Row {
    let modes = w.modes.iter().map(|m| {
        let numbers = format!(
            "{} {}",
            s.t_in("attack rating", "AR"),
            ratings(&m.attack_ratings)
        );
        format!(
            "{}: {}, {}",
            s.codes("mode", &m.name),
            numbers,
            s.codes("damage", &m.damage)
        )
    });
    let loaded = w.ammunition.iter().find(|a| a.id == w.loaded);
    Row {
        cells: vec![
            match w.id.is_empty() {
                true => s.t(&w.name),
                false => s.name(&["weapons/weapons"], &w.name),
            },
            dice(w.pool),
            s.codes("damage", &w.damage),
            ratings(&w.attack_ratings),
            w.modes
                .iter()
                .map(|m| s.codes("mode", &m.name))
                .collect::<Vec<_>>()
                .join("/"),
            w.magazines.join(" / "),
        ],
        details: vec![
            s.named(
                "with",
                joined(
                    w.parts
                        .iter()
                        .map(|p| s.name(&["weapons/accessories", "weapons/mods"], p)),
                ),
            ),
            joined([
                s.skill(&w.skill),
                s.name(&["skills/specs"], &w.specialization),
                s.name(&[""], &w.holder),
            ]),
            modes.collect::<Vec<_>>().join("; "),
            joined([
                s.named(
                    "loaded with",
                    loaded.map_or(String::new(), |a| s.name(&["gear/gears"], &a.name)),
                ),
                s.named("rounds left", or_empty(w.rounds)),
                s.named(
                    "metres thrown",
                    w.thrown.map_or(String::new(), |m| m.to_string()),
                ),
            ]),
            all_said(s, &w.notes, "; "),
            own_note(s, &w.id),
        ],
        depth: 0,
    }
}

fn weapon_table(s: &Subject, all: &[Sr6Weapon]) -> Option<Block> {
    let columns = vec![
        s.wide("weapon", "Weapon"),
        s.number("dice", "Dice"),
        s.number("damage", "Damage"),
        s.number("attack_rating", "Attack Ratings"),
        s.number("mode", "Mode"),
        s.number("ammo", "Ammo"),
    ];
    Table::block("", columns, all.iter().map(|w| weapon(s, w)).collect())
}

pub(super) fn weapons(s: &Subject, sr6: &Sr6Sheet) -> Section {
    let listed = |i: &OwnedItem| sr6.weapons.iter().any(|w| w.id == i.id);
    let deep = |i: &OwnedItem| i.children.iter().any(|p| !p.children.is_empty());
    let rest = |i: &OwnedItem| i.file() == "weapons" && (!listed(i) || deep(i));
    let blocks = [
        weapon_table(s, &sr6.weapons),
        things(s, &s.t("In full"), rest, &|_| String::new()),
    ];
    s.section("weapons", "Weapons", blocks.into_iter().flatten())
}

fn used(s: &Subject, points: &Option<Points>, hundredths: bool) -> String {
    let shown = |n: i32| match hundredths {
        true => s.hundredths(n),
        false => n.to_string(),
    };
    points.as_ref().map_or(String::new(), |p| {
        format!("{} / {}", shown(p.used), shown(p.available))
    })
}

fn some(n: Option<i32>) -> String {
    n.map_or(String::new(), |n| n.to_string())
}

fn tradition(s: &Subject, m: &Sr6Magic) -> Section {
    let mut all = vec![
        s.stat(
            "tradition",
            "Tradition",
            s.name(
                &["traditions/traditions"],
                m.tradition.as_deref().unwrap_or(""),
            ),
        ),
        s.stat("drain", "Dice against drain", some(m.drain)),
        s.stat(
            "power_drain",
            "Dice against drain of powers",
            some(m.power_drain),
        ),
        s.stat(
            "attack_rating",
            "Attack Rating of spells",
            some(m.attack_rating),
        ),
        s.stat("adjustments", "Changes to a spell", or_empty(m.adjustments)),
        s.stat(
            "sustains",
            "Spells sustained for free",
            or_empty(m.sustains),
        ),
        s.stat(
            "spirit_force",
            "Force of spirits",
            used(s, &m.spirit_force, false),
        ),
        s.stat(
            "power_points",
            "Power points used",
            used(s, &m.power_points, true),
        ),
        s.stat("lost", "Magic lost", or_empty(m.lost)),
        s.stat(
            "grade_drain",
            "Dice against drain with a Minor Action",
            or_empty(m.grade_drain),
        ),
        s.stat(
            "grade_shield",
            "Dice to boost defense",
            or_empty(m.grade_shield),
        ),
    ];
    if let Some(a) = &m.astral {
        all.extend([
            s.stat("assensing", "Reading auras", a.assensing),
            s.stat("astral_defense", "Astral defense", a.defense),
            s.stat(
                "astral_defense_rating",
                "Astral Defense Rating",
                a.defense_rating,
            ),
            s.stat("astral_resist", "Resisting astral damage", a.resist),
            s.stat("astral_unarmed", "Astral combat, unarmed", some(a.unarmed)),
            s.stat(
                "astral_unarmed_damage",
                "Its damage",
                some(a.unarmed_damage),
            ),
            s.stat(
                "astral_weapon",
                "Astral combat with a weapon focus",
                some(a.weapon),
            ),
        ]);
        if let Some(p) = &a.projection {
            let start = initiative_shown(s, Edition::SR6, p.initiative, p.initiative_dice);
            all.push(s.stat("astral_initiative", "Astral initiative", start));
            all.push(s.stat("astral_hours", "Hours outside the body", p.hours));
        }
    }
    all.retain(|x| !x.value.is_empty());
    let mentor = m.mentor.iter().map(|m| Row {
        cells: vec![s.name(&["mentors/mentors"], &m.name), some(m.resist)],
        details: {
            let advantages = m.advantages.iter().map(|a| s.language.said(a));
            advantages.chain([m.drawback.clone()]).collect()
        },
        depth: 0,
    });
    let mentors = vec![
        s.wide("mentor", "Mentor spirit"),
        s.number("resist", "Dice against its drawback"),
    ];
    let rolls = m.rolls.iter().map(|r| {
        let kinds = r
            .by_kind
            .iter()
            .map(|(kind, dice)| format!("{} {dice}", s.either(&[""], kind)));
        Row {
            cells: vec![s.t(&r.name), r.pool.to_string()],
            details: vec![
                kinds.collect::<Vec<_>>().join(", "),
                all_said(s, &r.notes, "; "),
            ],
            depth: 0,
        }
    });
    let tests = vec![s.wide("test", "Test"), s.number("dice", "Dice")];
    let blocks = [
        Some(Block::Stats { stats: all }),
        Table::block("", mentors, mentor.collect()),
        Table::block("", tests, rolls.collect()),
        text("", &all_said(s, &m.problems, "\n")),
    ];
    s.section("tradition", "Magic", blocks.into_iter().flatten())
}

fn spells(s: &Subject, m: &Sr6Magic) -> Section {
    let own = |id: &str| s.character.base.spells.iter().find(|x| x.id == id);
    let page = |id: &str| own(id).map_or(String::new(), |x| super::place(&x.source, &x.page));
    let rows = m.spells.iter().map(|p| Row {
        cells: vec![
            s.name(&["spells/spells"], &p.name),
            s.either(&[""], &p.category),
            s.terms(&p.range),
            duration(s, &p.duration),
            s.codes("damage", &p.damage),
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
                s.terms(&p.keywords),
                s.named("metres around", or_empty(p.radius)),
                s.named("drain for each further hit", or_empty(p.drain_per_hit)),
            ]),
            own_note(s, &p.id),
        ],
        depth: 0,
    });
    let columns = vec![
        s.wide("spell", "Spell"),
        s.wide("category", "Category"),
        s.number("range", "Range"),
        s.number("duration", "Lasts"),
        s.number("damage", "Damage"),
        s.number("attack_rating", "Attack Ratings"),
        s.number("dice", "Dice"),
        s.number("drain", "Drain"),
        s.number("place", "Rules"),
    ];
    let rituals = m.rituals.iter().map(|r| Row {
        cells: vec![
            s.name(&["spells/spells"], &r.name),
            dice(r.pool),
            r.threshold.to_string(),
            r.reagents.to_string(),
            r.drain_dice.to_string(),
            page(&r.id),
        ],
        details: vec![s.terms(&r.keywords)],
        depth: 0,
    });
    let of_rituals = vec![
        s.wide("ritual", "Ritual"),
        s.number("dice", "Dice"),
        s.number("threshold", "Threshold"),
        s.number("reagents", "Reagents"),
        s.number("drain", "Dice of drain"),
        s.number("place", "Rules"),
    ];
    let prepared = m.preparations.iter().map(|p| Row {
        cells: vec![
            s.name(&["spells/spells"], &p.name),
            s.t(&p.trigger),
            p.potency.to_string(),
            p.pool.to_string(),
            s.codes("damage", &p.damage),
            or_empty(p.hours),
        ],
        ..Default::default()
    });
    let preparations = vec![
        s.wide("preparation", "Preparation"),
        s.wide("trigger", "Trigger"),
        s.number("potency", "Potency"),
        s.number("dice", "Dice"),
        s.number("damage", "Damage"),
        s.number("hours", "Hours left"),
    ];
    let blocks = [
        Table::block("", columns, rows.collect()),
        Table::block("", of_rituals, rituals.collect()),
        Table::block("", preparations, prepared.collect()),
    ];
    s.section("spells", "Spells and Rituals", blocks.into_iter().flatten())
}

fn powers(s: &Subject, m: &Sr6Magic) -> Section {
    let rows = m.powers.iter().map(|p| Row {
        cells: vec![
            s.name(&["powers/powers"], &p.name),
            if p.levels {
                p.level.to_string()
            } else {
                String::new()
            },
            s.terms(&p.activation),
            some(p.roll),
            or_empty(p.drain),
            or_empty(p.initiative),
            s.hundredths(p.cost),
        ],
        details: vec![s.extras.note(&p.id, &p.id).to_string()],
        depth: 0,
    });
    let columns = vec![
        s.wide("power", "Power"),
        s.number("level", "Level"),
        s.wide("activation", "Activation"),
        s.number("dice", "Dice"),
        s.number("drain", "Drain"),
        s.number("initiative", "Initiative"),
        s.number("points", "Points"),
    ];
    s.section(
        "powers",
        "Adept Powers",
        Table::block("", columns, rows.collect()),
    )
}

fn spirits(s: &Subject, m: &Sr6Magic) -> Section {
    let pairs = |all: &[(String, i32)]| {
        let all = all
            .iter()
            .map(|(name, value)| format!("{} {value}", s.either(&["skills/skills", ""], name)));
        all.collect::<Vec<_>>().join(", ")
    };
    let rows = m.spirits.iter().map(|p| {
        let attacks = p.attacks.iter().map(|a| {
            format!(
                "{}: {}, {} {}",
                s.name(&[""], &a.name),
                s.codes("damage", &a.damage),
                s.t_in("attack rating", "AR"),
                ratings(&a.attack_ratings)
            )
        });
        let astral = initiative_shown(
            s,
            Edition::SR6,
            p.astral_initiative,
            p.astral_initiative_dice,
        );
        Row {
            cells: vec![
                s.name(&["traditions/spirits"], &p.name),
                p.force.to_string(),
                p.services.to_string(),
                initiative_shown(s, Edition::SR6, p.initiative, p.initiative_dice),
                p.defense_rating.to_string(),
                p.monitor.to_string(),
            ],
            details: vec![
                pairs(&p.attributes),
                s.named("Astral initiative", astral),
                pairs(&p.skills),
                s.named("Powers:", any(s, &p.powers)),
                s.named("Weaknesses:", any(s, &p.weaknesses)),
                attacks.collect::<Vec<_>>().join("; "),
                own_note(s, &p.id),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("spirit", "Spirit"),
        s.number("force", "Force"),
        s.number("services", "Services"),
        s.number("initiative", "Initiative"),
        s.number("defense_rating", "Defense Rating"),
        s.number("boxes", "Boxes"),
    ];
    s.section(
        "spirits",
        "Spirits",
        Table::block("", columns, rows.collect()),
    )
}

fn foci(s: &Subject, m: &Sr6Magic) -> Section {
    let rows = m.foci.iter().map(|f| Row {
        cells: vec![
            s.name(&["gear/gears"], &f.name),
            f.force.to_string(),
            joined([
                if f.bonded {
                    s.t("bonded")
                } else {
                    s.t("not bonded")
                },
                if f.bonded && !f.active {
                    s.t("off")
                } else {
                    String::new()
                },
            ]),
        ],
        ..Default::default()
    });
    let columns = vec![
        s.wide("focus", "Focus"),
        s.number("force", "Force"),
        s.wide("facts", "About it"),
    ];
    let reagents = m
        .reagents
        .iter()
        .map(|r| format!("{}: {}", s.name(&["gear/gears"], &r.name), r.drams));
    let reagents = reagents.collect::<Vec<_>>().join("\n");
    let blocks = [
        Table::block("", columns, rows.collect()),
        text(&s.t("Reagents, in drams"), &reagents),
    ];
    s.section("foci", "Foci", blocks.into_iter().flatten())
}

/// Dice of what qualities and powers let the character do.
pub(super) fn power_tests(s: &Subject, sr6: &Sr6Sheet) -> Section {
    let rows = sr6.arts.tests.iter().map(|test| Row {
        cells: vec![
            s.name(&[""], &test.name),
            test.dice.to_string(),
            sum(s, &test.against),
        ],
        details: vec![test.text.clone()],
        depth: 0,
    });
    let columns = vec![
        s.wide("name", "Name"),
        s.number("dice", "Dice"),
        s.wide("against", "Against"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("power_tests", "Powers in Play", table)
}

pub(super) fn magic(s: &Subject, sr6: &Sr6Sheet) -> Vec<Section> {
    let mut out = vec![];
    if let Some(m) = &sr6.magic {
        out.extend([
            tradition(s, m),
            spells(s, m),
            powers(s, m),
            spirits(s, m),
            foci(s, m),
        ]);
    }
    out.push(grades(s));
    out
}

fn resonance(s: &Subject, r: &Sr6Resonance) -> [Section; 3] {
    let mut living: Vec<Stat> = r
        .attributes
        .iter()
        .map(|a| Stat {
            id: a.name.to_lowercase().replace(' ', "_"),
            label: s.t(&a.name),
            value: (a.base + a.bonus).to_string(),
            note: s.t(&a.from),
        })
        .collect();
    living.extend([
        s.stat("attack_rating", "Attack Rating", r.attack_rating),
        s.stat("form_fading", "Dice against fading of forms", r.form_fading),
        s.stat(
            "sprite_fading",
            "Dice against fading of sprites",
            r.sprite_fading,
        ),
        s.stat("tasking", "Tasking", some(r.tasking)),
        s.stat(
            "autosofts",
            "Autosofts",
            s.names("programs/programs", &r.autosofts),
        ),
    ]);
    living.retain(|x| !x.value.is_empty());
    let forms = r.forms.iter().map(|f| Row {
        cells: vec![
            s.name(&["complexforms/complexforms"], &f.name),
            sum(s, &f.test),
            if f.test.is_empty() {
                String::new()
            } else {
                dice(f.pool)
            },
            some(f.threshold),
            sum(s, &f.against),
            match f.duration.as_str() {
                "I" => s.t("at once"),
                other => duration(s, other),
            },
            some(f.fade),
            f.page.clone(),
        ],
        details: vec![f.summary.clone(), specializations(s, &f.specializations)],
        depth: 0,
    });
    let columns = vec![
        s.wide("form", "Form"),
        s.wide("test", "Test"),
        s.number("dice", "Dice"),
        s.number("threshold", "Threshold"),
        s.wide("against", "Against"),
        s.number("duration", "Lasts"),
        s.number("fading", "Fading"),
        s.number("place", "Page"),
    ];
    let sprites = r.sprites.iter().map(|p| {
        let powers = p.powers.iter();
        let powers = powers.map(|p| joined([p.name.clone(), sum(s, &p.test), p.summary.clone()]));
        let attributes = p.attributes.iter().map(i32::to_string);
        Row {
            cells: vec![
                s.name(&["streams/spirits"], &p.name),
                p.level.to_string(),
                p.tasks.to_string(),
                attributes.collect::<Vec<_>>().join("/"),
                initiative_shown(s, Edition::SR6, p.initiative, p.initiative_dice),
                p.condition_monitor.to_string(),
                if p.registered {
                    s.t("registered")
                } else {
                    String::new()
                },
            ],
            details: [s.named(
                "Skills:",
                format!("{} ({})", s.names("skills/skills", &p.skills), p.pool),
            )]
            .into_iter()
            .chain(powers)
            .collect(),
            depth: 0,
        }
    });
    let of_sprites = vec![
        s.wide("sprite", "Sprite"),
        s.number("level", "Level"),
        s.number("tasks", "Tasks"),
        s.number("attributes", "A/S/D/F"),
        s.number("initiative", "Initiative"),
        s.number("boxes", "Boxes"),
        s.wide("facts", "About it"),
    ];
    [
        s.section(
            "persona",
            "Living Persona",
            Some(Block::Stats { stats: living }),
        ),
        s.section(
            "forms",
            "Complex Forms",
            Table::block("", columns, forms.collect()),
        ),
        s.section(
            "sprites",
            "Sprites",
            Table::block("", of_sprites, sprites.collect()),
        ),
    ]
}

pub(super) fn matrix(s: &Subject, sr6: &Sr6Sheet) -> Vec<Section> {
    let m = &sr6.matrix;
    let mut stats = vec![];
    if let Some(p) = &m.persona {
        stats.extend(p.attributes.iter().map(|a| Stat {
            id: a.name.to_lowercase().replace(' ', "_"),
            label: s.t(&a.name),
            value: a.value.to_string(),
            note: String::new(),
        }));
        stats.extend([
            s.stat("attack_rating", "Attack Rating", p.attack_rating),
            s.stat("defense_rating", "Defense Rating", p.defense_rating),
            s.stat("noise", "Noise reduction", or_empty(p.noise_reduction)),
        ]);
    }
    for mode in m.modes.iter().filter(|m| m.needs.is_empty()) {
        stats.push(Stat {
            id: format!("initiative_{}", mode.name.to_lowercase().replace(' ', "_")),
            label: format!("{}, {}", s.t("Initiative"), s.t(&mode.name)),
            value: initiative_shown(s, Edition::SR6, mode.initiative, mode.dice),
            note: String::new(),
        });
    }
    stats.retain(|x| !x.value.is_empty());
    let devices = m.devices.iter().map(|d| {
        let programs = d.programs.iter().map(|p| match p.running {
            true => s.name(&["programs/programs"], &p.name),
            false => format!(
                "{} ({})",
                s.name(&["programs/programs"], &p.name),
                s.t("not running")
            ),
        });
        let attributes = d.attributes.iter().map(i32::to_string);
        Row {
            cells: vec![
                s.name(&["gear/gears"], &d.name),
                if d.used { s.t("in use") } else { String::new() },
                d.device_rating.to_string(),
                attributes.collect::<Vec<_>>().join("/"),
                d.condition_monitor.to_string(),
                some(d.slots),
            ],
            details: vec![s.named("Programs:", programs.collect::<Vec<_>>().join(", "))],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("device", "Device"),
        s.wide("facts", "About it"),
        s.number("rating", "Device rating"),
        s.number("attributes", "A/S/D/F"),
        s.number("boxes", "Boxes"),
        s.number("slots", "Programs at once"),
    ];
    let actions = m.actions.iter().map(|a| Row {
        cells: vec![
            s.name(&[""], &a.name),
            sum(s, &a.test),
            if a.test.is_empty() {
                String::new()
            } else {
                dice(a.pool)
            },
            some(a.threshold),
            [&a.defense, &a.other_defense]
                .into_iter()
                .filter(|d| !d.is_empty())
                .map(|d| sum(s, d))
                .collect::<Vec<_>>()
                .join(" / "),
            a.page.clone(),
        ],
        ..Default::default()
    });
    let of_actions = vec![
        s.wide("action", "Action"),
        s.wide("test", "Test"),
        s.number("dice", "Dice"),
        s.number("threshold", "Threshold"),
        s.wide("against", "Against"),
        s.number("place", "Page"),
    ];
    let defenses = m.defenses.iter().map(|d| Row {
        cells: vec![sum(s, &d.name), d.value.to_string()],
        details: vec![joined([s.names("", &d.against), s.language.said(&d.note)])],
        depth: 0,
    });
    let of_defenses = vec![s.wide("defense", "Defense"), s.number("dice", "Dice")];
    let blocks = [
        (!stats.is_empty()).then_some(Block::Stats { stats }),
        Table::block("", columns, devices.collect()),
        Table::block("", of_actions, actions.collect()),
        Table::block("", of_defenses, defenses.collect()),
    ];
    let mut out: Vec<Section> = m.resonance.iter().flat_map(|r| resonance(s, r)).collect();
    // Everyone has the numbers of the actions; without a persona they say nothing.
    let there = m.persona.is_some() || !m.devices.is_empty();
    let blocks = blocks.into_iter().flatten().filter(|_| there);
    out.push(s.section("matrix", "Matrix", blocks));
    out
}

fn vehicle(s: &Subject, v: &Sr6Vehicle) -> Block {
    let mut stats: Vec<Stat> = v
        .stats
        .iter()
        .map(|x| Stat {
            id: x.name.to_lowercase().replace(' ', "_"),
            label: s.of_vehicle(&x.name),
            value: x.value.clone(),
            note: String::new(),
        })
        .collect();
    stats.push(s.stat("boxes", "Boxes", v.condition_monitor));
    stats.push(s.stat("ram", "Ramming", s.codes("damage", &v.ram)));
    if let Some(m) = &v.matrix {
        stats.extend([
            s.stat("matrix_rating", "Device rating", m.device_rating),
            s.stat("matrix_boxes", "Matrix boxes", m.condition_monitor),
            s.stat("matrix_defense", "Matrix defense", m.defense),
            s.stat(
                "matrix_defense_rating",
                "Matrix Defense Rating",
                m.defense_rating,
            ),
        ]);
    }
    let drivers = v.drivers.iter().map(|d| {
        let way = match (d.itself, d.vr.as_str()) {
            (true, _) => s.t("By itself"),
            (_, "") => s.t("Driven"),
            (_, "remote") => s.t("By remote, in VR"),
            (_, "jumped in") => s.t("Jumped in"),
            (_, other) => other.to_string(),
        };
        let start = d
            .initiative
            .map(|i| initiative_shown(s, Edition::SR6, i, d.initiative_dice));
        let tests = d
            .tests
            .iter()
            .map(|x| format!("{} {}", s.language.said(&x.name), x.dice));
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
                s.named("needs", any(s, &d.needs)),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("way", "Way"),
        s.number("attack_rating", "Attack Rating"),
        s.number("defense_rating", "Defense Rating"),
        s.number("handling", "Handling dice"),
        s.number("shooting", "Shooting dice"),
        s.number("initiative", "Initiative"),
    ];
    let programs = v.programs.iter();
    let programs = programs.map(|p| s.name(&["programs/programs"], &p.name));
    let programs = programs.collect::<Vec<_>>().join(", ");
    let own = s.character.base.items.iter().find(|i| i.id == v.id);
    let blocks = [
        Some(Block::Stats { stats }),
        Table::block("", columns, drivers.collect()),
        weapon_table(s, &v.weapons),
        text("", &s.named("Programs:", programs)),
    ];
    let parts = own.map(|own| parts(s, own)).unwrap_or_default();
    Block::Group {
        title: joined([
            s.name(&["vehicles/vehicles"], &v.name),
            s.either(&["vehicles/categories", ""], &v.category),
        ]),
        blocks: blocks.into_iter().flatten().chain(parts).collect(),
    }
}

pub(super) fn vehicles(s: &Subject, sr6: &Sr6Sheet) -> Section {
    let listed = |i: &OwnedItem| sr6.vehicles.iter().any(|v| v.id == i.id);
    let rest = |i: &OwnedItem| i.file() == "vehicles" && !listed(i);
    let blocks = sr6.vehicles.iter().map(|v| vehicle(s, v));
    let rest = things(s, "", rest, &|_| String::new());
    s.section("vehicles", "Vehicles and Drones", blocks.chain(rest))
}
