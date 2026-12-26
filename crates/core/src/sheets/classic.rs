//! Weapons, magic, Matrix and vehicles in SR4 and SR5.

use super::common::{grouped, initiative, own_note, section, things, tree};
use super::words::t;
use super::{
    Block, Row, Section, Stat, Subject, Table, dice, joined, named, number, place, signed, stat,
    wide,
};
use crate::engine::{
    arms::WeaponStats,
    magic::{FETTER, MENTOR, SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE, STREAM},
    vehicles::{VehiclePool, VehicleSheet},
};
use crate::model::{
    items::OwnedItem,
    magic::{CHOICE, SpellType},
};

/// Kinds of things that aren't things, but learned or followed.
pub(super) const LEARNED: [&str; 9] = [
    TRADITION,
    MENTOR,
    CHOICE,
    STREAM,
    PARAGON,
    ECHO,
    "metamagic/metamagics",
    "metamagic/arts",
    "powers/enhancements",
];

fn weapon(s: &Subject, w: &WeaponStats) -> Row {
    let c = s.character;
    let recoil = w.recoil.as_ref().map(|r| match r.deployed {
        deployed if deployed == r.normal => r.normal.to_string(),
        deployed => format!("{} ({deployed})", r.normal),
    });
    let loaded = w.loadable.iter().find(|a| a.id == w.loaded);
    let ranges = w.ranges.iter().map(|r| {
        let named = c.arms.range_bands.iter().zip(&r.bands);
        let bands = named.map(|(name, band)| format!("{name} {band}"));
        joined([r.name.clone(), bands.collect::<Vec<_>>().join(", ")])
    });
    let mut details = vec![
        named("with", w.parts.join(", ")),
        joined([w.skill.clone(), w.specialization.clone(), w.holder.clone()]),
        named("loaded with", loaded.map_or("", |a| &a.label)),
    ];
    details.extend(ranges);
    details.extend(w.problems.iter().cloned());
    details.push(own_note(s, &w.id));
    Row {
        cells: vec![
            w.name.clone(),
            dice(w.pool),
            w.damage.clone(),
            w.ap.clone(),
            w.accuracy.clone(),
            w.reach.map_or(String::new(), |r| r.to_string()),
            w.modes.clone(),
            recoil.unwrap_or_default(),
            w.ammo.clone(),
            if w.conceal == 0 {
                String::new()
            } else {
                signed(w.conceal)
            },
        ],
        details,
        depth: 0,
    }
}

fn weapon_table<'a>(s: &Subject, all: impl Iterator<Item = &'a WeaponStats>) -> Option<Block> {
    let columns = vec![
        wide("weapon", "Weapon"),
        number("dice", "Dice"),
        number("damage", "Damage"),
        number("ap", "AP"),
        number("accuracy", "Accuracy"),
        number("reach", "Reach"),
        number("mode", "Mode"),
        number("recoil", "Recoil"),
        number("ammo", "Ammo"),
        number("conceal", "Conceal"),
    ];
    Table::block("", columns, all.map(|w| weapon(s, w)).collect())
}

pub(super) fn weapons(s: &Subject) -> Section {
    let c = s.character;
    let listed = |i: &OwnedItem| c.arms.weapons.iter().any(|w| w.id == i.id);
    // Those with parts of parts, and those that aren't at hand.
    let deep = |i: &OwnedItem| i.children.iter().any(|p| !p.children.is_empty());
    let rest = |i: &OwnedItem| i.file() == "weapons" && (!listed(i) || deep(i));
    let blocks = [
        weapon_table(s, c.arms.weapons.iter()),
        things(s, &t("In full"), rest, &|_| String::new()),
    ];
    section("weapons", "Weapons", blocks.into_iter().flatten())
}

fn plural_dice(all: &[i32]) -> String {
    let all: Vec<String> = all.iter().map(i32::to_string).collect();
    all.join(", ")
}

fn learned_name(i: &OwnedItem) -> String {
    match i.choice.as_str() {
        "" => i.name.clone(),
        choice => format!("{} ({choice})", i.name),
    }
}

fn tradition(s: &Subject) -> Section {
    let c = s.character;
    let base = &c.base;
    let mut all = vec![];
    if let Some(name) = &base.tradition_name {
        all.push(stat("tradition", "Tradition", name));
    }
    let own = |kind: &'static str| base.items.iter().filter(move |i| i.kind == kind);
    if base.tradition_name.is_none() {
        all.extend(own(TRADITION).map(|i| stat("tradition", "Tradition", learned_name(i))));
    }
    all.extend(own(STREAM).map(|i| stat("stream", "Stream", learned_name(i))));
    if !c.magic.drain_attributes.is_empty() {
        let drain = c.magic.drain_attributes.join(" + ");
        all.push(stat("drain", "Resists drain with", drain));
    }
    if !c.resonance.fading_attributes.is_empty() {
        let fading = c.resonance.fading_attributes.join(" + ");
        all.push(stat("fading", "Resists fading with", fading));
    }
    if let Some(p) = &c.magic.power_points {
        let points = |n: i32| format!("{:.2}", f64::from(n) / 100.0);
        let used = format!("{} / {}", points(p.used), points(p.available));
        all.push(stat("power_points", "Power points used", used));
    }
    let spirits = c.magic.spirits.iter();
    let spirits: Vec<String> = spirits
        .map(|s| format!("{}: {}", s.category, s.name))
        .collect();
    let patrons = own(MENTOR).chain(own(PARAGON)).map(|m| {
        let gifts = m.children.iter().map(learned_name);
        Row {
            cells: vec![
                learned_name(m),
                if m.kind == MENTOR {
                    t("mentor spirit")
                } else {
                    t("paragon")
                },
                place(m.field("source"), m.field("page")),
            ],
            details: vec![
                gifts.collect::<Vec<_>>().join(", "),
                m.field("advantage").to_string(),
                m.field("disadvantage").to_string(),
                own_note(s, &m.id),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("name", "Name"),
        wide("kind", "Kind"),
        number("place", "Rules"),
    ];
    let blocks = [
        (!all.is_empty()).then_some(Block::Stats { stats: all }),
        super::text(&t("Spirits of the tradition"), &spirits.join("\n")),
        Table::block("", columns, patrons.collect()),
    ];
    section("tradition", "Tradition", blocks.into_iter().flatten())
}

fn spells(s: &Subject) -> Section {
    let c = s.character;
    let rows = c.base.spells.iter().map(|spell| {
        let casting = c.magic.spells.iter().find(|m| m.id == spell.id);
        let marks = joined([
            spell.descriptors.clone(),
            if spell.limited {
                t("limited")
            } else {
                String::new()
            },
            if spell.extended {
                t("extended")
            } else {
                String::new()
            },
            if spell.alchemical {
                t("alchemical")
            } else {
                String::new()
            },
            if spell.barehanded {
                t("barehanded")
            } else {
                String::new()
            },
        ]);
        let by_force = casting.map_or(String::new(), |m| plural_dice(&m.drain_by_force));
        let more = casting.map_or(0, |m| m.damage_bonus);
        let kind = match spell.spell_type {
            SpellType::Mana => t("mana"),
            SpellType::Physical => t("physical"),
        };
        Row {
            cells: vec![
                match spell.choice.as_str() {
                    "" => spell.name.clone(),
                    choice => format!("{} ({choice})", spell.name),
                },
                spell.category.name().to_string(),
                kind,
                spell.range.clone(),
                spell.duration.clone(),
                spell.damage.trim_start_matches('0').to_string(),
                casting.map_or(String::new(), |m| dice(m.pool)),
                casting.map_or(&spell.drain, |m| &m.drain).clone(),
                place(&spell.source, &spell.page),
            ],
            details: vec![
                marks,
                named("Drain by Force:", by_force),
                named(
                    "more damage",
                    if more == 0 {
                        String::new()
                    } else {
                        signed(more)
                    },
                ),
                own_note(s, &spell.id),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("spell", "Spell"),
        wide("category", "Category"),
        number("type", "Type"),
        number("range", "Range"),
        number("duration", "Lasts"),
        number("damage", "Damage"),
        number("dice", "Dice"),
        number("drain", "Drain"),
        number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("spells", "Spells and Rituals", table)
}

fn powers(s: &Subject) -> Section {
    let c = s.character;
    let rows = c.base.adept_powers.iter().map(|p| {
        let now = c.magic.powers.iter().find(|m| m.id == p.id);
        let level = now.map_or(i32::from(p.rating), |m| m.level);
        let cost = now.map_or(p.cost, |m| m.cost);
        let free = now.map_or(0, |m| m.free);
        let name = match p.choice.as_str() {
            "" => p.name.clone(),
            choice => format!("{} ({choice})", p.name),
        };
        Row {
            cells: vec![
                name,
                if p.levels || level == 0 {
                    level.to_string()
                } else {
                    String::new()
                },
                format!("{:.2}", f64::from(cost) / 100.0),
                place(&p.source, &p.page),
            ],
            details: vec![
                joined([
                    p.field("action").to_string(),
                    named(
                        "free levels",
                        if free > 0 {
                            free.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    if p.way {
                        t("cheaper by the way")
                    } else {
                        String::new()
                    },
                    if p.geas {
                        t("with a geas")
                    } else {
                        String::new()
                    },
                ]),
                own_note(
                    s,
                    p.data
                        .as_ref()
                        .and_then(|d| d["guid"].as_str())
                        .unwrap_or(&p.id),
                ),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("power", "Power"),
        number("level", "Level"),
        number("points", "Points"),
        number("place", "Rules"),
    ];
    section(
        "powers",
        "Adept Powers",
        Table::block("", columns, rows.collect()),
    )
}

/// Spirits or sprites that owe something.
fn bound(s: &Subject, id: &str, title: &str, kind: &str) -> Section {
    let all = s.character.base.items.iter().filter(|i| i.kind == kind);
    let rows = all.map(|i| {
        let fettered = i.children.iter().any(|c| c.kind == FETTER);
        Row {
            cells: vec![
                i.name.clone(),
                i.choice.clone(),
                i.rating.to_string(),
                i.quantity.to_string(),
                joined([
                    if i.bonded { t("bound") } else { String::new() },
                    if fettered {
                        t("fettered")
                    } else {
                        String::new()
                    },
                ]),
            ],
            details: vec![own_note(s, &i.id)],
            depth: 0,
        }
    });
    let columns = vec![
        wide("name", "Kind"),
        wide("called", "Called"),
        number("force", "Force or level"),
        number("services", "Services"),
        wide("facts", "About it"),
    ];
    let mut out = section(id, "", Table::block("", columns, rows.collect()));
    out.title = title.to_string();
    out
}

fn foci(s: &Subject) -> Section {
    let rows = s.character.magic.foci.iter().map(|f| Row {
        cells: vec![
            f.name.clone(),
            f.force.to_string(),
            if f.bonded {
                t("bonded")
            } else {
                t("not bonded")
            },
            f.karma.to_string(),
        ],
        ..Default::default()
    });
    let columns = vec![
        wide("focus", "Focus"),
        number("force", "Force"),
        wide("facts", "About it"),
        number("karma", "Karma to bond"),
    ];
    section("foci", "Foci", Table::block("", columns, rows.collect()))
}

/// What was learned at the grades of initiation or submersion.
pub(super) fn grades(s: &Subject) -> Section {
    let base = &s.character.base;
    let kinds = [
        "metamagic/metamagics",
        "metamagic/arts",
        "powers/enhancements",
        ECHO,
    ];
    let learned = base
        .items
        .iter()
        .filter(|i| kinds.contains(&i.kind.as_str()));
    let rows = learned.map(|i| {
        let kind = match i.kind.as_str() {
            ECHO => t("echo"),
            "metamagic/arts" => t("art"),
            "powers/enhancements" => t("enhancement"),
            _ => t("metamagic"),
        };
        Row {
            cells: vec![
                learned_name(i),
                kind,
                if i.rating > 0 {
                    i.rating.to_string()
                } else {
                    String::new()
                },
                place(i.field("source"), i.field("page")),
            ],
            details: vec![own_note(s, &i.id)],
            depth: 0,
        }
    });
    let columns = vec![
        wide("name", "Name"),
        wide("kind", "Kind"),
        number("grade", "Grade"),
        number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    section("initiation", "Initiation and Submersion", table)
}

pub(super) fn magic(s: &Subject) -> Vec<Section> {
    vec![
        tradition(s),
        spells(s),
        powers(s),
        bound(s, "spirits", &t("Spirits"), SPIRIT),
        foci(s),
        grades(s),
    ]
}

fn forms(s: &Subject) -> Section {
    let c = s.character;
    let rows = c.base.complex_forms.iter().map(|f| {
        let now = c.resonance.forms.iter().find(|d| d.id == f.id);
        let by_level = now.map_or(String::new(), |d| plural_dice(&d.fading_by_level));
        let options = f
            .data
            .as_ref()
            .and_then(|d| d["programoptions"]["programoption"].as_array());
        let options = options
            .into_iter()
            .flatten()
            .filter_map(|o| o["name"].as_str());
        Row {
            cells: vec![
                match f.choice.as_str() {
                    "" => f.name.clone(),
                    choice => format!("{} ({choice})", f.name),
                },
                f.category.clone(),
                if f.rating > 0 {
                    f.rating.to_string()
                } else {
                    String::new()
                },
                f.target.clone(),
                f.duration.clone(),
                now.map_or(String::new(), |d| dice(d.pool)),
                now.map_or(&f.fading, |d| &d.fading).clone(),
                place(&f.source, &f.page),
            ],
            details: vec![
                named("rolls", now.map_or("", |d| &d.skill)),
                options.collect::<Vec<_>>().join(", "),
                named("Fading by level:", by_level),
                own_note(s, &f.id),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("form", "Form"),
        wide("category", "Category"),
        number("rating", "Rating"),
        number("target", "Target"),
        number("duration", "Lasts"),
        number("dice", "Dice"),
        number("fading", "Fading"),
        number("place", "Rules"),
    ];
    section(
        "forms",
        "Complex Forms",
        Table::block("", columns, rows.collect()),
    )
}

fn persona(s: &Subject) -> Section {
    let c = s.character;
    let edition = c.base.edition;
    let own = c.resonance.persona.iter().flat_map(|p| {
        let values = p.attributes.iter().map(|a| Stat {
            id: a.name.to_lowercase().replace(' ', "_"),
            label: a.name.clone(),
            value: a.value.to_string(),
            note: String::new(),
        });
        let starts = p.initiatives.iter().map(move |i| Stat {
            id: format!("initiative_{}", i.name.to_lowercase().replace(' ', "_")),
            label: format!("{}, {}", t("Initiative"), i.name),
            value: initiative(edition, i.score, i.dice),
            note: String::new(),
        });
        let monitor = stat("monitor", "Boxes", p.monitor);
        values.chain(starts).chain([monitor]).collect::<Vec<_>>()
    });
    let own: Vec<Stat> = own.collect();
    let own = (!own.is_empty()).then_some(Block::Stats { stats: own });
    section("persona", "Living Persona", own)
}

fn devices(s: &Subject) -> Section {
    let c = s.character;
    let edition = c.base.edition;
    let rows = c.matrix.devices.iter().map(|d| {
        let attributes = d.attributes.iter();
        let attributes = attributes.map(|a| format!("{} {}", a.name, a.value));
        let programs = d.programs.iter().map(|p| match p.running {
            true => p.name.clone(),
            false => format!("{} ({})", p.name, t("not running")),
        });
        Row {
            cells: vec![
                d.name.clone(),
                if d.active { t("in use") } else { String::new() },
                if d.device_rating > 0 {
                    d.device_rating.to_string()
                } else {
                    String::new()
                },
                d.boxes.to_string(),
            ],
            details: vec![
                attributes.collect::<Vec<_>>().join(", "),
                named("overclocked", d.overclocked.as_deref().unwrap_or("")),
                named("Programs:", programs.collect::<Vec<_>>().join(", ")),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        wide("device", "Device"),
        wide("facts", "About it"),
        number("rating", "Device rating"),
        number("boxes", "Boxes"),
    ];
    let starts = c.matrix.initiative.iter().map(|i| Stat {
        id: format!("initiative_{}", i.mode.to_lowercase().replace(' ', "_")),
        label: format!("{}, {}", t("Initiative"), i.mode),
        value: initiative(edition, i.score, i.dice),
        note: String::new(),
    });
    let starts: Vec<Stat> = starts.collect();
    let pools = c.matrix.pools.iter().map(|p| Row {
        cells: vec![
            p.name.clone(),
            p.dice.to_string(),
            joined([p.limit_name.clone(), super::common::or_empty(p.limit)]),
        ],
        ..Default::default()
    });
    let actions = vec![
        wide("action", "Action"),
        number("dice", "Dice"),
        number("limit", "Limit"),
    ];
    let blocks = [
        Table::block("", columns, rows.collect()),
        (!starts.is_empty()).then_some(Block::Stats { stats: starts }),
        Table::block("", actions, pools.collect()),
        super::text("", &c.matrix.problems.join("\n")),
    ];
    section("matrix", "Matrix", blocks.into_iter().flatten())
}

pub(super) fn matrix(s: &Subject) -> Vec<Section> {
    vec![
        persona(s),
        forms(s),
        bound(s, "sprites", &t("Sprites"), SPRITE),
        devices(s),
    ]
}

fn pools(all: &[VehiclePool]) -> Option<Block> {
    let rows = all.iter().map(|p| Row {
        cells: vec![
            p.name.clone(),
            dice(p.dice),
            p.limit.clone(),
            p.made_of.clone(),
        ],
        ..Default::default()
    });
    let columns = vec![
        wide("test", "Test"),
        number("dice", "Dice"),
        number("limit", "Limit"),
        wide("made_of", "Made of"),
    ];
    Table::block("", columns, rows.collect())
}

fn vehicle(s: &Subject, v: &VehicleSheet) -> Block {
    let pair = |first: i32, second: i32| match first == second {
        true => first.to_string(),
        false => format!("{first} / {second}"),
    };
    let st = &v.stats;
    let mut all = vec![
        stat(
            "handling",
            "Handling",
            pair(st.handling, st.offroad_handling),
        ),
        stat("speed", "Speed", pair(st.speed, st.offroad_speed)),
        stat(
            "acceleration",
            "Acceleration",
            pair(st.accel, st.offroad_accel),
        ),
        stat("body", "Body", st.body),
        stat("armor", "Armor", st.armor),
        stat("pilot", "Pilot", st.pilot),
        stat("sensor", "Sensor", st.sensor),
    ];
    match &v.matrix {
        Some(m) => all.extend([
            stat("response", "Response", m.response),
            stat("system", "System", m.system),
            stat("firewall", "Firewall", m.firewall),
            stat("signal", "Signal", m.signal),
        ]),
        None => all.push(stat("seats", "Seats", st.seats)),
    }
    all.push(stat("device_rating", "Device rating", st.device_rating));
    all.push(stat("boxes", "Boxes", v.condition_monitor));
    let slots = v.slots.iter().filter(|s| s.total > 0 || s.used > 0);
    let slots = slots.map(|s| format!("{} {} / {}", s.name, s.used, s.total));
    let slots = slots.map(|s| s.trim().to_string()).collect::<Vec<_>>();
    let mut blocks = vec![Block::Stats { stats: all }];
    blocks.extend(super::text("", &named("Slots used:", slots.join(", "))));
    blocks.extend(pools(&v.pools));
    blocks.extend(weapon_table(s, v.weapons.iter().map(|w| &w.numbers)));
    for w in v.weapons.iter().filter(|w| !w.pools.is_empty()) {
        if let Some(Block::Table(mut table)) = pools(&w.pools) {
            table.title = w.name.clone();
            blocks.push(Block::Table(table));
        }
    }
    blocks.extend(super::text("", &v.problems.join("\n")));
    let own = s.character.base.items.iter().find(|i| i.id == v.item_id);
    if let Some(own) = own {
        blocks.extend(parts(s, own));
    }
    Block::Group {
        title: joined([v.name.clone(), v.category.clone()]),
        blocks,
    }
}

/// Where a vehicle is from and what is fitted in it.
pub(super) fn parts(s: &Subject, own: &OwnedItem) -> Vec<Block> {
    let mut rows = vec![];
    let inside: Vec<&OwnedItem> = own.children.iter().collect();
    tree(s, &inside, 0, &|_| String::new(), &mut rows);
    let columns = vec![
        wide("name", "Fitted in it"),
        number("rating", "Rating"),
        number("quantity", "Number"),
        wide("facts", "About it"),
        number("place", "Rules"),
    ];
    let cost = own.field("cost").parse::<i64>().ok().map(grouped);
    let about = joined([
        place(own.field("source"), own.field("page")),
        cost.map_or(String::new(), |c| format!("{c} ¥")),
        own_note(s, &own.id),
    ]);
    let about = super::text("", &about).into_iter();
    about.chain(Table::block("", columns, rows)).collect()
}

pub(super) fn vehicles(s: &Subject) -> Section {
    let c = s.character;
    let listed = |i: &OwnedItem| c.vehicles.iter().any(|v| v.item_id == i.id);
    let rest = |i: &OwnedItem| i.file() == "vehicles" && !listed(i);
    let blocks = c.vehicles.iter().map(|v| vehicle(s, v));
    let rest = things(s, "", rest, &|_| String::new());
    section("vehicles", "Vehicles and Drones", blocks.chain(rest))
}
