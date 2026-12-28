//! Characters as files for the Chummer of the 4th edition (`.chum`).

use personafix_core::engine::{changed, magic::TRADITION, pools::SkillFacts, resonance::STREAM};
use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::CharacterBase,
    condition::Condition,
    contacts::Contact,
    details::Extras,
    edition::Edition,
    items::OwnedItem,
    magic::{AdeptPower, ComplexForm, MagicTradition},
    qualities::Quality,
    skills::{SkillGroup, Specialization},
};
use personafix_core::rules::{martial_arts::ART, sr4::SR4Rules, traits::CharacterRules};
use personafix_data::skills;
use serde_json::{Map, Value, json};
use sqlx::SqlitePool;

use super::{
    belongings::{self, Things},
    kept::{self, Exported},
    magic::{self, element, leaf, list},
    people::{self, Career, uuid_of},
    sr4_things::complete,
    sr5::{self, flag},
};
use crate::error::{ImportError, ImportResult};
use crate::items::{each, text};
use crate::made_up;
use crate::sr4::map::raised_minimums;
use crate::stacks::split;

const MANEUVER: &str = "martialarts/maneuvers";

pub async fn export_sr4(
    base: &CharacterBase,
    condition: &Condition,
    career: &Career<'_>,
    extras: &Extras,
    game: &SqlitePool,
) -> ImportResult<Exported> {
    let facts = skills::facts(game, Edition::SR4).await?;
    write(base, condition, career, extras, &facts)
}

/// Lines of a list, each from what `one` makes of an entry.
fn entries<'a, T: 'a>(
    tag: &str,
    element_tag: &str,
    all: impl IntoIterator<Item = &'a T>,
    one: impl Fn(&T) -> Value,
) -> ImportResult<String> {
    let all = all.into_iter();
    list(
        tag,
        all.map(|t| element(element_tag, &complete(element_tag, one(t))?)),
    )
}

/// Game data with the player's choices on top.
fn over(data: Option<&Value>, choices: Value) -> Value {
    let mut out = data
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_else(Map::new);
    if let Value::Object(choices) = choices {
        out.extend(choices);
    }
    Value::Object(out)
}

fn quality(q: &Quality, extras: &Extras) -> Value {
    let named = q.data.as_ref().map_or("", |d| text(d, "name"));
    let with_choice = format!(" ({})", q.choice);
    let name = match named {
        "" => q.name.strip_suffix(&with_choice).unwrap_or(&q.name),
        name => name,
    };
    let mut out = sr5::quality(q, extras);
    out["name"] = json!(name);
    if text(&out, "print").is_empty() {
        out["print"] = json!("True");
    }
    out
}

fn power(p: &AdeptPower, extras: &Extras) -> Value {
    let cost = f64::from(p.cost) / 100.0;
    let highest = p.field("maxlevel");
    over(
        p.data.as_ref(),
        json!({
            "guid": people::power_id(p), "name": p.name, "extra": p.choice,
            "pointsperlevel": cost.to_string(), "rating": p.rating.to_string(),
            "levels": flag(p.levels), "maxlevel": if highest.is_empty() { "0" } else { highest },
            "discounted": flag(p.way), "discountedgeas": flag(p.geas),
            "source": p.source, "page": p.page, "notes": extras.power_note(p),
        }),
    )
}

fn form(f: &ComplexForm, extras: &Extras) -> Value {
    let options = f.options.iter().map(|o| {
        json!({
            "guid": uuid_of(&format!("{}:{}", f.id, o.name)), "name": o.name,
            "rating": o.rating.to_string(), "maxrating": o.most.to_string(), "extra": "",
            "source": o.source, "page": o.page, "notes": "",
        })
    });
    let options: Vec<Value> = options.collect();
    over(
        f.data.as_ref(),
        json!({
            "guid": uuid_of(&f.id), "name": f.name, "category": f.category, "extra": f.choice,
            "rating": f.rating.to_string(), "source": f.source, "page": f.page,
            "notes": extras.note(&f.id, &f.id),
            "programoptions": {"programoption": options},
        }),
    )
}

fn contact(c: &Contact) -> String {
    let mut reach = c.reach;
    if reach.total() == 0 {
        // Made before a group's reach was told apart.
        reach.members = c.group_rating;
    }
    let more = [
        ("membership", reach.members),
        ("areaofinfluence", reach.area),
        ("magicalresources", reach.magic),
        ("matrixresources", reach.matrix),
    ];
    let more = more.map(|(tag, value)| leaf(tag, &value.to_string()));
    people::contact(c, &more.concat())
}

struct SkillLine<'a> {
    name: &'a str,
    group: &'a str,
    category: &'a str,
    attribute: &'a str,
    grouped: bool,
    defaults: bool,
    rating: u8,
    knowledge: bool,
    exotic: bool,
    specializations: &'a [Specialization],
}

impl SkillLine<'_> {
    fn xml(&self) -> String {
        let spec: Vec<&str> = self.specializations.iter().map(|s| &*s.name).collect();
        let fields = [
            ("name", self.name),
            ("skillgroup", self.group),
            ("skillcategory", self.category),
            ("grouped", flag(self.grouped)),
            ("default", flag(self.defaults)),
            ("rating", &self.rating.to_string()),
            ("ratingmax", &self.rating.max(6).to_string()),
            ("knowledge", flag(self.knowledge)),
            ("exotic", flag(self.exotic)),
            ("spec", &spec.join(", ")),
            ("allowdelete", flag(self.knowledge)),
            ("attribute", self.attribute),
        ];
        let fields = fields.map(|(tag, value)| leaf(tag, value)).concat();
        format!("    <skill>{fields}</skill>\n")
    }
}

/// Every active skill of the game with its rating, then those the character has beside them.
fn skill_lines(base: &CharacterBase, facts: &[SkillFacts]) -> String {
    let group_of = |name: &str| -> Option<&SkillGroup> {
        let mut groups = base.skill_groups.iter();
        groups.find(|g| g.skills.iter().any(|s| s == name))
    };
    let mut out = String::new();
    for f in facts.iter().filter(|f| !f.knowledge) {
        let own = base.skills.iter().find(|s| s.name == f.name && !s.exotic);
        let group = group_of(&f.name).filter(|_| own.is_none());
        out += &SkillLine {
            name: &f.name,
            group: &f.group,
            category: &f.category,
            attribute: &f.attribute,
            grouped: group.is_some(),
            defaults: f.defaults,
            rating: own.map_or(group.map_or(0, |g| g.rating), |s| s.rating),
            knowledge: false,
            exotic: false,
            specializations: own.map_or(&[], |s| &s.specializations),
        }
        .xml();
    }
    let known = |name: &str| facts.iter().find(|f| f.name == name && !f.knowledge);
    for s in &base.skills {
        let known = known(&s.name);
        if known.is_some() && !s.exotic {
            continue;
        }
        out += &SkillLine {
            name: &s.name,
            group: s.group.as_deref().unwrap_or(""),
            category: &s.category,
            attribute: &s.linked_attribute,
            grouped: false,
            defaults: known.is_some_and(|f| f.defaults),
            rating: s.rating,
            knowledge: false,
            exotic: s.exotic,
            specializations: &s.specializations,
        }
        .xml();
    }
    for k in &base.knowledge_skills {
        let attribute = match k.category.as_str() {
            "Academic" | "Professional" => "LOG",
            _ => "INT",
        };
        out += &SkillLine {
            name: &k.name,
            group: "",
            category: &k.category,
            attribute,
            grouped: false,
            defaults: false,
            rating: if k.native { 0 } else { k.rating },
            knowledge: true,
            exotic: false,
            specializations: &k.specializations,
        }
        .xml();
    }
    out
}

fn group_lines(base: &CharacterBase, facts: &[SkillFacts], extras: &Extras) -> String {
    let fields = extras.chummer.as_ref().map(|c| &c["fields"]);
    let imported = fields.map(|f| each(f, "skillgroups", "skillgroup"));
    let imported = imported.unwrap_or_default();
    let mut names: Vec<&str> = facts.iter().map(|f| &*f.group).collect();
    names.extend(base.skill_groups.iter().map(|g| &*g.name));
    names.sort_unstable();
    names.dedup();
    let mut out = String::new();
    for name in names.into_iter().filter(|n| !n.is_empty()) {
        let before = imported.iter().find(|g| text(g, "name") == name);
        let own = base.skill_groups.iter().find(|g| g.name == name);
        let rating = own.map_or(0, |g| g.rating);
        let learned = |s: &personafix_core::model::skills::Skill| {
            s.rating > 0 && s.group.as_deref() == Some(name)
        };
        let split = rating == 0 && base.skills.iter().any(learned);
        let broken = match before {
            // Chummer doesn't mark all of them.
            Some(before) => split && text(before, "broken") == "True",
            None => split,
        };
        let highest = before.map_or("", |g| text(g, "ratingmax"));
        let highest = highest.parse().unwrap_or(4).max(rating);
        let fields = [
            ("name", name),
            ("rating", &rating.to_string()),
            ("ratingmax", &highest.to_string()),
            ("broken", flag(broken)),
        ];
        let fields = fields.map(|(tag, value)| leaf(tag, value)).concat();
        out += &format!("    <skillgroup>{fields}</skillgroup>\n");
    }
    out
}

fn attribute_lines(
    base: &CharacterBase,
    condition: &Condition,
    extras: &Extras,
    improvements: &[&Value],
) -> ImportResult<String> {
    let limits = base
        .racial_limits
        .clone()
        .or_else(|| SR4Rules.racial_limits(&base.metatype));
    let limits = limits.ok_or_else(|| {
        ImportError::Invalid(format!("no attribute limits known for {}", base.metatype))
    })?;
    let a = &base.attributes;
    let now = SR4Rules.apply_improvements(base, &[]).computed_attributes;
    let left = base.essence();
    let raised = raised_minimums(improvements)?;
    let fields = extras.chummer.as_ref().map(|c| &c["fields"]);
    let imported = fields.map(|f| each(f, "attributes", "attribute"));
    let imported = imported.unwrap_or_default();
    let before = |code: &str, field: &str| -> Option<i32> {
        let mut all = imported.iter();
        let one = all.find(|a| text(a, "name") == code)?;
        text(one, field).parse().ok()
    };
    let mut out = String::new();
    let mut line = |code: &str, (min, max): (i32, i32), value: i32, total: i32| {
        let highest = match code {
            "EDG" | "MAG" | "RES" | "ESS" => max,
            "INI" => limits.most_initiative.map_or(max * 3 / 2, i32::from),
            _ => max * 3 / 2,
        };
        let fields = [
            ("metatypemin", min),
            ("metatypemax", max),
            (
                "metatypeaugmax",
                before(code, "metatypeaugmax").unwrap_or(highest),
            ),
            ("value", value),
            ("augmodifier", 0),
            ("totalvalue", total),
        ];
        let fields = fields.map(|(tag, value)| leaf(tag, &value.to_string()));
        let fields = fields.concat();
        out += &format!(
            "    <attribute>{}{fields}</attribute>\n",
            leaf("name", code)
        );
    };
    for (code, value, (min, max), total) in [
        ("BOD", a.body, limits.body, now.body),
        ("AGI", a.agility, limits.agility, now.agility),
        ("REA", a.reaction, limits.reaction, now.reaction),
        ("STR", a.strength, limits.strength, now.strength),
        ("CHA", a.charisma, limits.charisma, now.charisma),
        ("INT", a.intuition, limits.intuition, now.intuition),
        ("LOG", a.logic, limits.logic, now.logic),
        ("WIL", a.willpower, limits.willpower, now.willpower),
        ("EDG", a.edge, limits.edge, now.edge),
    ] {
        let raised = raised.get(code).copied().unwrap_or(0);
        let range = (min.into(), max.into());
        line(code, range, i32::from(value) + raised, total.into());
    }
    let sum = |a: (u8, u8), b: (u8, u8)| (i32::from(a.0 + b.0), i32::from(a.1 + b.1));
    let (min, max) = sum(limits.reaction, limits.intuition);
    let range = (
        before("INI", "metatypemin").unwrap_or(min),
        before("INI", "metatypemax").unwrap_or(max),
    );
    let initiative = i32::from(now.reaction) + i32::from(now.intuition);
    line(
        "INI",
        range,
        before("INI", "value").unwrap_or(range.0),
        initiative,
    );
    let critter = limits.critter.as_ref();
    // A cyberzombie's Magic doesn't fall with Essence.
    let zombie = changed::is_zombie(base);
    let magic_loss = if zombie { 0 } else { left.magic_loss };
    for (code, value, loss, own) in [
        ("MAG", a.magic, magic_loss, critter.and_then(|c| c.magic)),
        (
            "RES",
            a.resonance,
            left.resonance_loss,
            critter.and_then(|c| c.resonance),
        ),
    ] {
        let usual = if zombie { (1, 1) } else { (1, 6) };
        let own = own.map(|(min, max)| (min.into(), max.into()));
        // Files list both for everyone.
        let range = own.unwrap_or((
            before(code, "metatypemin").unwrap_or(usual.0),
            before(code, "metatypemax").unwrap_or(usual.1),
        ));
        let value = value.map(|v| i32::from(v.saturating_sub(loss)));
        let value = value.unwrap_or_else(|| before(code, "value").unwrap_or(range.0));
        line(code, range, value, value);
    }
    let essence = a.essence / 100;
    let value = before("ESS", "value").unwrap_or(essence);
    line("ESS", (0, essence), value, value);
    // What spirits and A.I.s have beside them.
    for name in ["response", "signal", "maxskillrating"] {
        let own = fields.map_or("", |f| text(&f["attributes"], name));
        if !own.is_empty() {
            out += &format!("    {}\n", leaf(name, own));
        }
    }
    let monitors = [
        ("physicalcmfilled", condition.physical),
        ("stuncmfilled", condition.stun),
    ];
    let monitors = monitors.map(|(tag, boxes)| format!("  {}\n", leaf(tag, &boxes.to_string())));
    Ok(format!(
        "  <attributes>\n{out}  </attributes>\n{}",
        monitors.concat()
    ))
}

/// Foci that are bonded, by the id of the thing.
fn foci(items: &[OwnedItem], out: &mut Vec<String>) {
    for item in items {
        if item.bonded && item.field("category").contains("Foci") {
            let fields = [
                ("guid", uuid_of(&format!("focus:{}", item.id))),
                ("name", format!("{} (Force {})", item.name, item.rating)),
                ("gearid", uuid_of(&item.id)),
                ("rating", item.rating.to_string()),
            ];
            let fields = fields.map(|(tag, value)| leaf(tag, &value));
            out.push(format!("<focus>{}</focus>", fields.concat()));
        }
        foci(&item.children, out);
    }
}

fn write(
    base: &CharacterBase,
    condition: &Condition,
    career: &Career,
    extras: &Extras,
    facts: &[SkillFacts],
) -> ImportResult<Exported> {
    let mut improvements = kept::improvements(extras, &{
        // Whatever is still there names its id.
        let mut ids = serde_json::to_string(&base.items).map_err(invalid)?;
        ids += &serde_json::to_string(&base.qualities).map_err(invalid)?;
        ids += &serde_json::to_string(&base.adept_powers).map_err(invalid)?;
        ids += &serde_json::to_string(&base.complex_forms).map_err(invalid)?;
        ids + &serde_json::to_string(&base.spells).map_err(invalid)?
    });
    improvements.retain(|i| text(i, "improvementsource") != "EssenceLoss");
    let limits = base.racial_limits.as_ref();
    let build = base.build.clone();
    let build = build.unwrap_or_else(|| BuildSettings::standard(Edition::SR4));
    let karma = build.method == BuildMethod::Karma;
    let is = |all: &[MagicTradition]| flag(base.magic_tradition.is_some_and(|t| all.contains(&t)));
    let p = &base.purchases;
    let items = |kind: &'static str| base.items.iter().filter(move |i| i.kind == kind);
    let named = |kind: &'static str| items(kind).next().map_or("", |i| i.name.as_str());
    let kept = |name: &str, default: &str| match kept::field(extras, name) {
        "" => default.to_string(),
        value => value.to_string(),
    };
    let has = |name: &str| {
        base.qualities
            .iter()
            .any(|q| q.id == name || q.name == name)
    };
    let mental = i32::from(base.attributes.intuition) + i32::from(base.attributes.logic);
    let scalars = [
        ("gameedition", "SR4".to_string()),
        ("settings", kept("settings", "default.xml")),
        ("name", base.name.clone()),
        ("metatype", base.metatype.name().to_string()),
        ("metatypebp", limits.map_or(0, |l| l.cost).to_string()),
        (
            "metavariant",
            limits
                .and_then(|l| l.metavariant.clone())
                .unwrap_or_default(),
        ),
        (
            "metatypecategory",
            limits.map(|l| l.category.clone()).unwrap_or_default(),
        ),
        (
            "iscritter",
            flag(limits.is_some_and(|l| l.critter.is_some())).to_string(),
        ),
        ("maxavail", build.max_availability.to_string()),
        (
            "bp",
            if karma {
                kept("bp", "0")
            } else {
                build.points.to_string()
            },
        ),
        (
            "buildkarma",
            if karma {
                build.points.to_string()
            } else {
                kept("buildkarma", "0")
            },
        ),
        (
            "buildmethod",
            if karma { "Karma" } else { "BP" }.to_string(),
        ),
        ("knowpts", kept("knowpts", &(mental * 3).to_string())),
        ("nuyenbp", p.nuyen_points.unwrap_or(0).to_string()),
        (
            "nuyenmaxbp",
            kept("nuyenmaxbp", if karma { "100" } else { "50" }),
        ),
        (
            "adept",
            is(&[MagicTradition::Adept, MagicTradition::MysticAdept]).to_string(),
        ),
        (
            "magician",
            is(&[MagicTradition::Magician, MagicTradition::MysticAdept]).to_string(),
        ),
        (
            "technomancer",
            is(&[MagicTradition::Technomancer]).to_string(),
        ),
        (
            "uneducated",
            flag(has("Uneducated") && kept("uneducated", "True") == "True").to_string(),
        ),
        (
            "uncouth",
            flag(has("Uncouth") && kept("uncouth", "True") == "True").to_string(),
        ),
        (
            "infirm",
            flag(has("Infirm") && kept("infirm", "True") == "True").to_string(),
        ),
        (
            "magenabled",
            flag(base.attributes.magic.is_some()).to_string(),
        ),
        (
            "resenabled",
            flag(base.attributes.resonance.is_some()).to_string(),
        ),
        ("groupmember", flag(p.group_member).to_string()),
        ("initiategrade", p.initiations.len().to_string()),
        ("submersiongrade", p.submersions.len().to_string()),
        ("totaless", base.essence().essence.as_f64().to_string()),
        (
            "tradition",
            base.tradition_name
                .clone()
                .unwrap_or_else(|| named(TRADITION).to_string()),
        ),
        ("stream", named(STREAM).to_string()),
    ];
    let mut xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<character>\n".to_string();
    for (tag, value) in scalars {
        xml += &format!("  {}\n", leaf(tag, &value));
    }
    if let (Some(points), Some(magic)) = (p.power_points, base.attributes.magic) {
        xml += &format!("  {}\n", leaf("magsplitadept", &points.to_string()));
        let rest = magic.saturating_sub(points).to_string();
        xml += &format!("  {}\n", leaf("magsplitmagician", &rest));
    }
    xml += &attribute_lines(base, condition, extras, &improvements)?;
    xml += &format!(
        "  <skillgroups>\n{}  </skillgroups>\n",
        group_lines(base, facts, extras)
    );
    xml += &format!("  <skills>\n{}  </skills>\n", skill_lines(base, facts));
    let contacts: String = base.contacts.iter().map(contact).collect();
    xml += &format!("  <contacts>\n{contacts}  </contacts>\n");
    xml += &magic::shared(base, extras, true)?;
    xml += &entries("powers", "power", &base.adept_powers, |p| power(p, extras))?;
    xml += &entries("techprograms", "techprogram", &base.complex_forms, |f| {
        form(f, extras)
    })?;
    xml += &entries("qualities", "quality", &base.qualities, |q| {
        quality(q, extras)
    })?;
    let mut bonded = vec![];
    foci(&base.items, &mut bonded);
    xml += &list("foci", bonded.into_iter().map(Ok))?;
    let arts = items(ART).map(|art| {
        let learned = art.children.iter();
        let learned = learned.map(
            |t| json!({"guid": uuid_of(&t.id), "name": t.name, "notes": kept::note_of(extras, t)}),
        );
        json!({
            "guid": uuid_of(&art.id), "name": art.name, "rating": art.rating.to_string(),
            "source": art.field("source"), "page": art.field("page"),
            "martialartadvantages": {"martialartadvantage": learned.collect::<Vec<_>>()},
        })
    });
    xml += &list("martialarts", arts.map(|a| element("martialart", &a)))?;
    let maneuvers = items(MANEUVER).map(|m| {
        json!({
            "guid": uuid_of(&m.id), "name": m.name, "source": m.field("source"),
            "page": m.field("page"), "notes": kept::note_of(extras, m),
        })
    });
    xml += &list(
        "martialartmaneuvers",
        maneuvers.map(|m| element("martialartmaneuver", &m)),
    )?;
    xml += &people::career(career, extras);
    let things = Things {
        edition: Edition::SR4,
        damage: condition,
        extras,
    };
    let (belongings, stacks) = split(base, |foci| belongings::gears(foci, &things))?;
    xml += &belongings::xml(&belongings, &things, &sr5::old_belongings(base))?;
    xml += &stacks;
    let ties = kept::power_ties(base, &improvements)?;
    let mut notes = vec![];
    let kept_up = condition.sustained.iter().filter(|s| !s.name.is_empty());
    notes
        .extend(kept_up.map(|s| format!("{} is kept up, which Chummer for SR4 can't say", s.name)));
    let build = base.build.as_ref();
    if build.is_some_and(|b| b.method == BuildMethod::Priority) {
        notes.push(
            "Chummer for SR4 has no priorities: there, the character seems to be made with build \
             points, and too few of them"
                .to_string(),
        );
    }
    let made_up = made_up::write(&base.items, Edition::SR4, &mut notes);
    let improvements = improvements
        .into_iter()
        .chain(&made_up)
        .map(|i| element("improvement", &complete("improvement", i.clone())?));
    let improvements = list("improvements", improvements)?;
    let end = "  </improvements>\n";
    xml += &improvements.replace(end, &format!("{ties}{end}"));
    kept::finish(xml, base, extras, notes)
}

fn invalid(e: serde_json::Error) -> ImportError {
    ImportError::Invalid(e.to_string())
}
