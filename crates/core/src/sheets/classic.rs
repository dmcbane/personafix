//! Weapons, magic, Matrix and vehicles in SR4 and SR5.

use super::common::{initiative_shown, own_note, things, tree};
use super::{Block, Row, Section, Stat, Subject, Table, dice, joined, place, signed};
use crate::engine::{
    arms::WeaponStats,
    magic::{FETTER, MENTOR, SPIRIT, TRADITION},
    resonance::{ECHO, PARAGON, SPRITE, STREAM},
    vehicles::{VehiclePool, VehicleSheet},
};
use crate::language::key;
use crate::model::{
    edition::Edition,
    items::OwnedItem,
    magic::{CHOICE, SpellType},
    said::Said,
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

/// "Brute Force (1 Mark)" in SR5, "Hacking + Exploit" in SR4.
fn rolled(s: &Subject, name: &str) -> String {
    if s.language.has(&key("matrix", name)) {
        return s.t_in("matrix", name);
    }
    let kinds = ["actions/actions", "skills/skills", "programs/programs"];
    let parts = name.split(" + ").map(|part| s.name(&kinds, part));
    parts.collect::<Vec<_>>().join(" + ")
}

fn problems(s: &Subject, all: &[Said]) -> String {
    let all = all.iter().map(|p| s.language.said(p));
    all.collect::<Vec<_>>().join("\n")
}

/// "Short", or "Medium (-1)" with what it does to the dice.
fn band(s: &Subject, name: &str) -> String {
    match name.split_once(' ') {
        Some((name, dice)) => format!("{} {dice}", s.t(name)),
        None => s.t(name),
    }
}

fn weapon(s: &Subject, w: &WeaponStats) -> Row {
    let c = s.character;
    let recoil = w.recoil.as_ref().map(|r| match r.deployed {
        deployed if deployed == r.normal => r.normal.to_string(),
        deployed => format!("{} ({deployed})", r.normal),
    });
    let loaded = w.loadable.iter().find(|a| a.id == w.loaded);
    let ranges = w.ranges.iter().map(|r| {
        let named = c.arms.range_bands.iter().zip(&r.bands);
        let bands = named.map(|(name, range)| format!("{} {range}", band(s, name)));
        joined([
            s.name(&["weapons/categories", "ranges/ranges"], &r.name),
            bands.collect::<Vec<_>>().join(", "),
        ])
    });
    let mut details = vec![
        s.named("with", s.names("", &w.parts)),
        joined([
            s.skill(&w.skill),
            s.name(&["skills/specs"], &w.specialization),
            s.name(&[""], &w.holder),
        ]),
        s.named(
            "loaded with",
            loaded.map_or(String::new(), |a| s.name(&["gear/gears"], &a.label)),
        ),
    ];
    details.extend(ranges);
    details.extend(w.problems.iter().map(|p| s.language.said(p)));
    details.push(own_note(s, &w.id));
    Row {
        cells: vec![
            s.name(&["weapons/weapons", ""], &w.name),
            dice(w.pool),
            s.codes("damage", &w.damage),
            s.codes("damage", &w.ap),
            w.accuracy.clone(),
            w.reach.map_or(String::new(), |r| r.to_string()),
            s.codes("mode", &w.modes),
            recoil.unwrap_or_default(),
            s.codes("ammo", &w.ammo),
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
        s.wide("weapon", "Weapon"),
        s.number("dice", "Dice"),
        s.number("damage", "Damage"),
        s.number("ap", "AP"),
        s.number("accuracy", "Accuracy"),
        s.number("reach", "Reach"),
        s.number("mode", "Mode"),
        s.number("recoil", "Recoil"),
        s.number("ammo", "Ammo"),
        s.number("conceal", "Conceal"),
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
        things(s, &s.t("In full"), rest, &|_| String::new()),
    ];
    s.section("weapons", "Weapons", blocks.into_iter().flatten())
}

/// Where programs are in the game data.
const PROGRAMS: [&str; 2] = ["gear/gears", "programs/programs"];

/// "Willpower + Logic"
fn attributes(s: &Subject, all: &[String]) -> String {
    let all = all.iter().map(|a| s.t(a));
    all.collect::<Vec<_>>().join(" + ")
}

fn plural_dice(all: &[i32]) -> String {
    let all: Vec<String> = all.iter().map(i32::to_string).collect();
    all.join(", ")
}

fn learned_name(s: &Subject, i: &OwnedItem) -> String {
    s.chosen(&i.kind, &i.name, &i.choice)
}

fn tradition(s: &Subject) -> Section {
    let c = s.character;
    let base = &c.base;
    let mut all = vec![];
    if let Some(name) = &base.tradition_name {
        all.push(s.stat(
            "tradition",
            "Tradition",
            s.name(&["traditions/traditions"], name),
        ));
    }
    let own = |kind: &'static str| base.items.iter().filter(move |i| i.kind == kind);
    if base.tradition_name.is_none() {
        all.extend(own(TRADITION).map(|i| s.stat("tradition", "Tradition", learned_name(s, i))));
    }
    all.extend(own(STREAM).map(|i| s.stat("stream", "Stream", learned_name(s, i))));
    if !c.magic.drain_attributes.is_empty() {
        let drain = attributes(s, &c.magic.drain_attributes);
        all.push(s.stat("drain", "Resists drain with", drain));
    }
    if !c.resonance.fading_attributes.is_empty() {
        let fading = attributes(s, &c.resonance.fading_attributes);
        all.push(s.stat("fading", "Resists fading with", fading));
    }
    if let Some(p) = &c.magic.power_points {
        let points = |n: i32| s.hundredths(n);
        let used = format!("{} / {}", points(p.used), points(p.available));
        all.push(s.stat("power_points", "Power points used", used));
    }
    let spirits = c.magic.spirits.iter();
    let spirits: Vec<String> = spirits
        .map(|x| {
            let name = s.name(&["critters/metatypes", "traditions/spirits"], &x.name);
            format!("{}: {name}", s.name(&["spells/categories"], &x.category))
        })
        .collect();
    let patrons = own(MENTOR).chain(own(PARAGON)).map(|m| {
        let gifts = m.children.iter().map(|i| learned_name(s, i));
        Row {
            cells: vec![
                learned_name(s, m),
                if m.kind == MENTOR {
                    s.t("mentor spirit")
                } else {
                    s.t("paragon")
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
        s.wide("name", "Name"),
        s.wide("kind", "Kind"),
        s.number("place", "Rules"),
    ];
    let blocks = [
        (!all.is_empty()).then_some(Block::Stats { stats: all }),
        super::text(&s.t("Spirits of the tradition"), &spirits.join("\n")),
        Table::block("", columns, patrons.collect()),
    ];
    s.section("tradition", "Tradition", blocks.into_iter().flatten())
}

fn spells(s: &Subject) -> Section {
    let c = s.character;
    let rows = c.base.spells.iter().map(|spell| {
        let casting = c.magic.spells.iter().find(|m| m.id == spell.id);
        let marks = joined([
            s.terms(&spell.descriptors),
            if spell.limited {
                s.t("limited")
            } else {
                String::new()
            },
            if spell.extended {
                s.t("extended")
            } else {
                String::new()
            },
            if spell.alchemical {
                s.t("alchemical")
            } else {
                String::new()
            },
            if spell.barehanded {
                s.t("barehanded")
            } else {
                String::new()
            },
        ]);
        let by_force = casting.map_or(String::new(), |m| plural_dice(&m.drain_by_force));
        let more = casting.map_or(0, |m| m.damage_bonus);
        let kind = match spell.spell_type {
            SpellType::Mana => s.t("mana"),
            SpellType::Physical => s.t("physical"),
        };
        Row {
            cells: vec![
                s.chosen("spells/spells", &spell.name, &spell.choice),
                s.name(&["spells/categories"], spell.category.name()),
                kind,
                s.codes("range", &spell.range),
                s.codes("duration", &spell.duration),
                s.codes("damage", spell.damage.trim_start_matches('0')),
                casting.map_or(String::new(), |m| dice(m.pool)),
                s.codes("formula", casting.map_or(&spell.drain, |m| &m.drain)),
                place(&spell.source, &spell.page),
            ],
            details: vec![
                marks,
                s.named("Drain by Force:", by_force),
                s.named(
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
        s.wide("spell", "Spell"),
        s.wide("category", "Category"),
        s.number("type", "Type"),
        s.number("range", "Range"),
        s.number("duration", "Lasts"),
        s.number("damage", "Damage"),
        s.number("dice", "Dice"),
        s.number("drain", "Drain"),
        s.number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("spells", "Spells and Rituals", table)
}

fn powers(s: &Subject) -> Section {
    let c = s.character;
    let rows = c.base.adept_powers.iter().map(|p| {
        let now = c.magic.powers.iter().find(|m| m.id == p.id);
        let level = now.map_or(i32::from(p.rating), |m| m.level);
        let cost = now.map_or(p.cost, |m| m.cost);
        let free = now.map_or(0, |m| m.free);
        let name = s.chosen("powers/powers", &p.name, &p.choice);
        Row {
            cells: vec![
                name,
                if p.levels || level == 0 {
                    level.to_string()
                } else {
                    String::new()
                },
                s.hundredths(cost),
                place(&p.source, &p.page),
            ],
            details: vec![
                joined([
                    s.terms(p.field("action")),
                    s.named(
                        "free levels",
                        if free > 0 {
                            free.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    if p.way {
                        s.t("cheaper by the way")
                    } else {
                        String::new()
                    },
                    if p.geas {
                        s.t("with a geas")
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
        s.wide("power", "Power"),
        s.number("level", "Level"),
        s.number("points", "Points"),
        s.number("place", "Rules"),
    ];
    s.section(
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
                s.name(&[&i.kind, "critters/metatypes"], &i.name),
                i.choice.clone(),
                i.rating.to_string(),
                i.quantity.to_string(),
                joined([
                    if i.bonded {
                        s.t("bound")
                    } else {
                        String::new()
                    },
                    if fettered {
                        s.t("fettered")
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
        s.wide("name", "Kind"),
        s.wide("called", "Called"),
        s.number("force", "Force or level"),
        s.number("services", "Services"),
        s.wide("facts", "About it"),
    ];
    let mut out = s.section(id, "", Table::block("", columns, rows.collect()));
    out.title = title.to_string();
    out
}

fn foci(s: &Subject) -> Section {
    let rows = s.character.magic.foci.iter().map(|f| Row {
        cells: vec![
            // Those stacked have the names of all.
            f.name
                .split(" + ")
                .map(|one| s.name(&["gear/gears"], one))
                .collect::<Vec<_>>()
                .join(" + "),
            f.force.to_string(),
            if f.bonded {
                s.t("bonded")
            } else {
                s.t("not bonded")
            },
            f.karma.to_string(),
        ],
        ..Default::default()
    });
    let columns = vec![
        s.wide("focus", "Focus"),
        s.number("force", "Force"),
        s.wide("facts", "About it"),
        s.number("karma", "Karma to bond"),
    ];
    s.section("foci", "Foci", Table::block("", columns, rows.collect()))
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
            ECHO => s.t("echo"),
            "metamagic/arts" => s.t("art"),
            "powers/enhancements" => s.t("enhancement"),
            _ => s.t("metamagic"),
        };
        Row {
            cells: vec![
                learned_name(s, i),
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
        s.wide("name", "Name"),
        s.wide("kind", "Kind"),
        s.number("grade", "Grade"),
        s.number("place", "Rules"),
    ];
    let table = Table::block("", columns, rows.collect());
    s.section("initiation", "Initiation and Submersion", table)
}

pub(super) fn magic(s: &Subject) -> Vec<Section> {
    vec![
        tradition(s),
        spells(s),
        powers(s),
        bound(s, "spirits", &s.t("Spirits"), SPIRIT),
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
            .filter_map(|o| o["name"].as_str())
            .map(|o| s.name(&["programs/options"], o));
        Row {
            cells: vec![
                s.chosen(
                    match c.base.edition {
                        Edition::SR4 => "programs/programs",
                        _ => "complexforms/complexforms",
                    },
                    &f.name,
                    &f.choice,
                ),
                s.name(&["programs/categories"], &f.category),
                if f.rating > 0 {
                    f.rating.to_string()
                } else {
                    String::new()
                },
                s.terms(&f.target),
                s.codes("duration", &f.duration),
                now.map_or(String::new(), |d| dice(d.pool)),
                s.codes("formula", now.map_or(&f.fading, |d| &d.fading)),
                place(&f.source, &f.page),
            ],
            details: vec![
                s.named("rolls", now.map_or(String::new(), |d| s.skill(&d.skill))),
                options.collect::<Vec<_>>().join(", "),
                s.named("Fading by level:", by_level),
                own_note(s, &f.id),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("form", "Form"),
        s.wide("category", "Category"),
        s.number("rating", "Rating"),
        s.number("target", "Target"),
        s.number("duration", "Lasts"),
        s.number("dice", "Dice"),
        s.number("fading", "Fading"),
        s.number("place", "Rules"),
    ];
    s.section(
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
            label: s.t(&a.name),
            value: a.value.to_string(),
            note: String::new(),
        });
        let starts = p.initiatives.iter().map(move |i| Stat {
            id: format!("initiative_{}", i.name.to_lowercase().replace(' ', "_")),
            label: format!("{}, {}", s.t("Initiative"), s.t(&i.name)),
            value: initiative_shown(s, edition, i.score, i.dice),
            note: String::new(),
        });
        let monitor = s.stat("monitor", "Boxes", p.monitor);
        values.chain(starts).chain([monitor]).collect::<Vec<_>>()
    });
    let own: Vec<Stat> = own.collect();
    let own = (!own.is_empty()).then_some(Block::Stats { stats: own });
    s.section("persona", "Living Persona", own)
}

fn devices(s: &Subject) -> Section {
    let c = s.character;
    let edition = c.base.edition;
    let rows = c.matrix.devices.iter().map(|d| {
        let attributes = d.attributes.iter();
        let attributes = attributes.map(|a| format!("{} {}", s.t(&a.name), a.value));
        let programs = d.programs.iter().map(|p| match p.running {
            true => s.name(&PROGRAMS, &p.name),
            false => format!("{} ({})", s.name(&PROGRAMS, &p.name), s.t("not running")),
        });
        Row {
            cells: vec![
                s.name(&["", "gear/gears", "cyberware/cyberwares"], &d.name),
                if d.active {
                    s.t("in use")
                } else {
                    String::new()
                },
                if d.device_rating > 0 {
                    d.device_rating.to_string()
                } else {
                    String::new()
                },
                d.boxes.to_string(),
            ],
            details: vec![
                attributes.collect::<Vec<_>>().join(", "),
                s.named("overclocked", d.overclocked.as_deref().unwrap_or("")),
                s.named("Programs:", programs.collect::<Vec<_>>().join(", ")),
            ],
            depth: 0,
        }
    });
    let columns = vec![
        s.wide("device", "Device"),
        s.wide("facts", "About it"),
        s.number("rating", "Device rating"),
        s.number("boxes", "Boxes"),
    ];
    let starts = c.matrix.initiative.iter().map(|i| Stat {
        id: format!("initiative_{}", i.mode.to_lowercase().replace(' ', "_")),
        label: format!("{}, {}", s.t("Initiative"), s.t(&i.mode)),
        value: initiative_shown(s, edition, i.score, i.dice),
        note: String::new(),
    });
    let starts: Vec<Stat> = starts.collect();
    let pools = c.matrix.pools.iter().map(|p| Row {
        cells: vec![
            rolled(s, &p.name),
            p.dice.to_string(),
            joined([s.t(&p.limit_name), super::common::or_empty(p.limit)]),
        ],
        ..Default::default()
    });
    let actions = vec![
        s.wide("action", "Action"),
        s.number("dice", "Dice"),
        s.number("limit", "Limit"),
    ];
    let blocks = [
        Table::block("", columns, rows.collect()),
        (!starts.is_empty()).then_some(Block::Stats { stats: starts }),
        Table::block("", actions, pools.collect()),
        super::text("", &problems(s, &c.matrix.problems)),
    ];
    s.section("matrix", "Matrix", blocks.into_iter().flatten())
}

pub(super) fn matrix(s: &Subject) -> Vec<Section> {
    vec![
        persona(s),
        forms(s),
        bound(s, "sprites", &s.t("Sprites"), SPRITE),
        devices(s),
    ]
}

fn pools(s: &Subject, all: &[VehiclePool]) -> Option<Block> {
    let rows = all.iter().map(|p| Row {
        cells: vec![
            s.language.said(&p.name),
            dice(p.dice),
            s.language.said(&p.limit),
            s.language.said(&p.made_of),
        ],
        ..Default::default()
    });
    let columns = vec![
        s.wide("test", "Test"),
        s.number("dice", "Dice"),
        s.number("limit", "Limit"),
        s.wide("made_of", "Made of"),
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
        s.stat(
            "handling",
            "Handling",
            pair(st.handling, st.offroad_handling),
        ),
        s.stat("speed", "Speed", pair(st.speed, st.offroad_speed)),
        s.stat(
            "acceleration",
            "Acceleration",
            pair(st.accel, st.offroad_accel),
        ),
        Stat {
            label: s.t_in("vehicle", "Body"),
            ..s.stat("body", "", st.body)
        },
        s.stat("armor", "Armor", st.armor),
        s.stat("pilot", "Pilot", st.pilot),
        s.stat("sensor", "Sensor", st.sensor),
    ];
    match &v.matrix {
        Some(m) => all.extend([
            s.stat("response", "Response", m.response),
            s.stat("system", "System", m.system),
            s.stat("firewall", "Firewall", m.firewall),
            s.stat("signal", "Signal", m.signal),
        ]),
        None => all.push(s.stat("seats", "Seats", st.seats)),
    }
    all.push(s.stat("device_rating", "Device rating", st.device_rating));
    all.push(s.stat("boxes", "Boxes", v.condition_monitor));
    let slots = v.slots.iter().filter(|x| x.total > 0 || x.used > 0);
    let slots = slots.map(|x| format!("{} {} / {}", s.of_vehicle(&x.name), x.used, x.total));
    let slots = slots.map(|x| x.trim().to_string()).collect::<Vec<_>>();
    let mut blocks = vec![Block::Stats { stats: all }];
    blocks.extend(super::text("", &s.named("Slots used:", slots.join(", "))));
    blocks.extend(pools(s, &v.pools));
    blocks.extend(weapon_table(s, v.weapons.iter().map(|w| &w.numbers)));
    for w in v.weapons.iter().filter(|w| !w.pools.is_empty()) {
        if let Some(Block::Table(mut table)) = pools(s, &w.pools) {
            table.title = s.name(&["weapons/weapons"], &w.name);
            blocks.push(Block::Table(table));
        }
    }
    blocks.extend(super::text("", &problems(s, &v.problems)));
    let own = s.character.base.items.iter().find(|i| i.id == v.item_id);
    if let Some(own) = own {
        blocks.extend(parts(s, own));
    }
    Block::Group {
        title: joined([
            s.name(&["vehicles/vehicles"], &v.name),
            s.name(&["vehicles/categories"], &v.category),
        ]),
        blocks,
    }
}

/// Where a vehicle is from and what is fitted in it.
pub(super) fn parts(s: &Subject, own: &OwnedItem) -> Vec<Block> {
    let mut rows = vec![];
    let inside: Vec<&OwnedItem> = own.children.iter().collect();
    tree(s, &inside, 0, &|_| String::new(), &mut rows);
    let columns = vec![
        s.wide("name", "Fitted in it"),
        s.number("rating", "Rating"),
        s.number("quantity", "Number"),
        s.wide("facts", "About it"),
        s.number("place", "Rules"),
    ];
    let cost = own.field("cost").parse::<i64>().ok().map(|c| s.grouped(c));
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
    s.section("vehicles", "Vehicles and Drones", blocks.chain(rest))
}
