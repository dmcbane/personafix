use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};
use sqlx::SqlitePool;

use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::CharacterBase,
    condition::Condition,
    details::Extras,
    edition::Edition,
    items::OwnedItem,
    life_modules::LifeModule,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
    qualities::Quality,
    skills::Specialization,
};

use personafix_core::engine::{natural_magic, two_forms};
use personafix_core::rules::{
    martial_arts::ART, sr5::SR5Rules, sr5_karma::special_start, sr5_priority::starting_depth,
    traits::CharacterRules,
};

use super::{
    belongings::{self, Things},
    kept::{self, Exported},
    magic,
    people::{self, Career},
};
use crate::condition;
use crate::error::{ImportError, ImportResult};
use crate::made_up;
use crate::sr5::map::{LIFE_MODULE, MODULE_GAVE};
use crate::stacks::split;

pub async fn export_sr5(base: &CharacterBase, game_data_pool: &SqlitePool) -> ImportResult<String> {
    let nothing = Condition::default();
    let career = Career::default();
    let extras = Extras::default();
    let made = export_played(base, &nothing, &career, &extras, game_data_pool).await?;
    Ok(made.xml)
}

/// With its damage, accounts, reputation, calendar, details and pictures as well.
pub async fn export_played(
    base: &CharacterBase,
    condition: &Condition,
    career: &Career<'_>,
    extras: &Extras,
    game_data_pool: &SqlitePool,
) -> ImportResult<Exported> {
    let suid_by_name = load_skill_suids(game_data_pool, "SR5").await?;
    build_xml(base, condition, career, extras, &suid_by_name)
}

async fn load_skill_suids(
    pool: &SqlitePool,
    edition: &str,
) -> ImportResult<HashMap<String, String>> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT name, id FROM skills_data WHERE edition = ?")
            .bind(edition)
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().collect())
}

fn method_str(method: BuildMethod) -> &'static str {
    match method {
        BuildMethod::BuildPoints => "BP",
        BuildMethod::Priority => "Priority",
        BuildMethod::SumToTen => "SumtoTen",
        BuildMethod::Karma => "Karma",
        BuildMethod::LifeModules => "LifeModule",
        // SR6 only, which Chummer5a doesn't know.
        BuildMethod::PointBuy => "PointBuy",
    }
}

fn magic_flags(
    tradition: Option<MagicTradition>,
) -> (&'static str, &'static str, &'static str, &'static str) {
    // (magenabled, adept, magician, technomancer)
    match tradition {
        Some(MagicTradition::Adept) => ("True", "True", "False", "False"),
        Some(MagicTradition::Magician) => ("True", "False", "True", "False"),
        Some(MagicTradition::MysticAdept | MagicTradition::AlternateMystic) => {
            ("True", "True", "True", "False")
        }
        Some(
            MagicTradition::AspectedSorcery
            | MagicTradition::AspectedConjuring
            | MagicTradition::AspectedEnchanting
            | MagicTradition::Apprentice
            | MagicTradition::Enchanter,
        ) => ("True", "False", "True", "False"),
        Some(MagicTradition::Explorer | MagicTradition::Aware) => {
            ("True", "False", "False", "False")
        }
        Some(MagicTradition::Technomancer) => ("False", "False", "False", "True"),
        None => ("False", "False", "False", "False"),
    }
}

fn build_xml(
    base: &CharacterBase,
    condition: &Condition,
    career: &Career,
    extras: &Extras,
    suid_by_name: &HashMap<String, String>,
) -> ImportResult<Exported> {
    let limits = base
        .racial_limits
        .clone()
        .or_else(|| SR5Rules.racial_limits(&base.metatype))
        .ok_or_else(|| {
            ImportError::Invalid(format!("no attribute limits known for {}", base.metatype))
        })?;
    let filled = natural_magic::filled(base);
    let attrs = &filled.attributes;
    let (magenabled, adept, magician, technomancer) = magic_flags(base.magic_tradition);
    // Explorers and the like have Magic without a talent of these.
    let magenabled = if attrs.magic.is_some() {
        "True"
    } else {
        magenabled
    };

    let priority = |pick: fn(&PrioritySelection) -> PriorityLevel| {
        base.priority_selection
            .as_ref()
            .map(|p| format!("{:?},{}", pick(p), pick(p).value()))
            .unwrap_or_default()
    };
    let build = base
        .build
        .clone()
        .unwrap_or_else(|| BuildSettings::standard(Edition::SR5));

    // Chummer counts points above the racial minimum, so both are needed to read a value back.
    let attribute_of = |form: &str, code: &str, name: &str, value: u8, (min, max): (u8, u8)| {
        let recorded = |map: &BTreeMap<String, u8>| i32::from(map.get(name).copied().unwrap_or(0));
        let karma = recorded(&base.purchases.attribute_karma);
        let free = recorded(&base.purchases.attribute_free);
        let points = i32::from(value) - i32::from(min) - karma - free;
        format!(
            "    <attribute><name>{code}</name><metatypemin>{min}</metatypemin>\
             <metatypemax>{max}</metatypemax><base>{points}</base><karma>{karma}</karma>\
             <metatypecategory>{form}</metatypecategory></attribute>\n"
        )
    };
    let attribute = |code: &str, name: &str, value: u8, range: (u8, u8)| {
        attribute_of("Standard", code, name, value, range)
    };
    // In play a shapeshifter has a set of attributes for each form; before that there is only the
    // animal's.
    let animal = two_forms::as_animal(base);
    let animal = animal.and_then(|a| Some((a.attributes, a.racial_limits?)));
    let in_play = limits
        .animal
        .as_ref()
        .is_some_and(|a| a.attributes.is_some());
    let mut attribute_xml = String::new();
    let sets = match &animal {
        Some((a, l)) if in_play => vec![("Standard", attrs, &limits), ("Shapeshifter", a, l)],
        Some((a, l)) => vec![("Standard", a, l)],
        None => vec![("Standard", attrs, &limits)],
    };
    for (form, values, ranges) in sets {
        let all = two_forms::eight(values)
            .into_iter()
            .zip(two_forms::ranges(ranges));
        for (i, (value, range)) in all.enumerate() {
            let (code, name) = (two_forms::CODES[i], two_forms::NAMES[i]);
            attribute_xml += &attribute_of(form, code, name, value, range);
        }
    }
    attribute_xml += &attribute("EDG", "edge", attrs.edge, limits.edge);
    let start = special_start(base, &build);
    let special = |code: &str, name: &str, value: Option<u8>| {
        let min = start.filter(|_| value.is_some()).unwrap_or(0);
        let range = limits.critter.as_ref().and_then(|c| match code {
            "MAG" => c.magic,
            _ => c.resonance,
        });
        attribute(
            code,
            name,
            value.unwrap_or(0),
            range.unwrap_or((min, min.max(6))),
        )
    };
    let magic_xml = special("MAG", "magic", attrs.magic);
    let resonance_xml = special("RES", "resonance", attrs.resonance);

    let (least, most) = limits.depth.unwrap_or((0, 0));
    let given = base
        .priority_selection
        .as_ref()
        .filter(|_| attrs.depth.is_some());
    let least = given.map_or(least, |p| starting_depth(p.magic_or_resonance));
    let depth = attrs.depth.unwrap_or(0);
    let depth_xml = attribute("DEP", "depth", depth, (least, most));

    let p = &base.purchases;
    let number = |value: Option<i32>| value.map(|v| v.to_string()).unwrap_or_default();
    let purchases = [
        ("nuyenbp", number(p.nuyen_points)),
        ("spelllimit", number(p.free_spells)),
        ("cfplimit", number(p.free_forms)),
        ("magsplitadept", number(p.power_points.map(i32::from))),
    ]
    .map(|(tag, value)| format!("  <{tag}>{value}</{tag}>\n"))
    .concat();

    let is_critter = flag(limits.critter.is_some());
    let essence = attrs.essence / 100;
    let essence = match limits.critter {
        Some(_) => format!("<metatypemin>0</metatypemin><metatypemax>{essence}</metatypemax>"),
        None => String::new(),
    };
    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<character>
  <name>{}</name>
  <metatype>{}</metatype>
  <metavariant>{}</metavariant>
  <metatypecategory>{}</metatypecategory>
  <metatypebp>{}</metatypebp>
  <iscritter>{is_critter}</iscritter>
  <buildmethod>{}</buildmethod>
  <sumtoten>{}</sumtoten>
  <buildkarma>{}</buildkarma>
  <contactmultiplier>{}</contactmultiplier>
  <maxavail>{}</maxavail>
  <gameplayoption>{}</gameplayoption>
  <prioritymetatype>{}</prioritymetatype>
  <priorityattributes>{}</priorityattributes>
  <priorityspecial>{}</priorityspecial>
  <priorityskills>{}</priorityskills>
  <priorityresources>{}</priorityresources>
  <magenabled>{}</magenabled>
  <adept>{}</adept>
  <magician>{}</magician>
  <technomancer>{}</technomancer>
  <resenabled>{}</resenabled>
  <groupmember>{}</groupmember>
  <depenabled>{}</depenabled>
  <physicalcmfilled>{}</physicalcmfilled>
  <stuncmfilled>{}</stuncmfilled>
  <attributes>
{}    <attribute><name>ESS</name>{essence}<base>6</base><karma>0</karma></attribute>
{}{}{}  </attributes>
{}"#,
        escape_xml(&base.name),
        escape_xml(base.metatype.name()),
        escape_xml(limits.metavariant.as_deref().unwrap_or_default()),
        escape_xml(&limits.category),
        limits.cost,
        method_str(build.method),
        build.sum_to_ten,
        build.points,
        build.contact_multiplier,
        build.max_availability,
        escape_xml(&build.name),
        priority(|p| p.metatype),
        priority(|p| p.attributes),
        priority(|p| p.magic_or_resonance),
        priority(|p| p.skills),
        priority(|p| p.resources),
        magenabled,
        adept,
        magician,
        technomancer,
        flag(attrs.resonance.is_some()),
        flag(base.purchases.group_member),
        flag(attrs.depth.is_some()),
        condition.physical,
        condition.stun,
        attribute_xml,
        magic_xml,
        resonance_xml,
        depth_xml,
        purchases,
    );

    // The skills picked with the talent have the same tag as the priority of the skills.
    let picked = kept::raw(extras, "priorityskills").map(|p| match p {
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    });
    for one in picked.into_iter().flatten().filter(|p| p.is_object()) {
        xml.push_str(&format!("  {}\n", magic::element("priorityskills", one)?));
    }

    // Skills. Free levels are improvements in Chummer, not part of the skill.
    let mut improvements = String::new();
    let mut improve = |kind: &str, name: &str, value: u8| {
        if value > 0 {
            improvements.push_str(&format!(
                "    <improvement><improvedname>{}</improvedname><val>{value}</val>\
                 <improvementttype>{kind}</improvementttype>\
                 <improvementsource>Custom</improvementsource><enabled>True</enabled></improvement>\n",
                escape_xml(name)
            ));
        }
    };
    for (code, name) in crate::sr5::map::ATTRIBUTES {
        let free = base.purchases.attribute_free.get(name).copied();
        improve("Attributelevel", code, free.unwrap_or(0));
    }
    xml.push_str("  <newskills>\n    <skills>\n");
    for skill in &base.skills {
        let suid = suid_by_name
            .get(&skill.name)
            .cloned()
            .unwrap_or_else(|| skill.id.clone());
        improve("SkillBase", &skill.name, skill.free);
        improve("SkillLevel", &skill.name, skill.free_karma);
        let groups = base.skill_groups.iter();
        let group = groups
            .filter(|g| g.skills.contains(&skill.name))
            .map(|g| g.rating)
            .max();
        let own = skill
            .rating
            .saturating_sub(group.unwrap_or(0))
            .saturating_sub(skill.free)
            .saturating_sub(skill.free_karma)
            .saturating_sub(skill.karma);
        let specific = skill.specializations.first().filter(|_| skill.exotic);
        let specs = if skill.exotic {
            &[]
        } else {
            skill.specializations.as_slice()
        };
        xml.push_str(&format!(
            "      <skill><suid>{}</suid><name>{}</name><skillcategory>{}</skillcategory><base>{own}</base><karma>{}</karma><buywithkarma>{}</buywithkarma><specific>{}</specific><specs>{}</specs></skill>\n",
            escape_xml(&suid),
            escape_xml(&skill.name),
            escape_xml(&skill.category),
            skill.karma,
            flag(specs.iter().any(|s| s.karma)),
            escape_xml(specific.map_or("", |s| s.name.as_str())),
            specs_xml(specs),
        ));
    }
    xml.push_str("    </skills>\n    <groups>\n");
    for g in &base.skill_groups {
        improve("SkillGroupBase", &g.name, g.free);
        xml.push_str(&format!(
            "      <group><name>{}</name><base>{}</base><karma>{}</karma></group>\n",
            escape_xml(&g.name),
            g.rating.saturating_sub(g.free).saturating_sub(g.karma),
            g.karma
        ));
    }
    xml.push_str("    </groups>\n    <knoskills>\n");
    for k in &base.knowledge_skills {
        xml.push_str(&format!(
            "      <skill><name>{}</name><base>{}</base><karma>{}</karma><buywithkarma>{}</buywithkarma><type>{}</type><isnativelanguage>{}</isnativelanguage><specs>{}</specs></skill>\n",
            escape_xml(&k.name),
            k.rating.saturating_sub(k.karma),
            k.karma,
            flag(k.specializations.iter().any(|s| s.karma)),
            escape_xml(&k.category),
            flag(k.native),
            specs_xml(&k.specializations),
        ));
    }
    xml.push_str("    </knoskills>\n");
    for field in ["skillptsmax", "skillgrpsmax"] {
        let own = kept::raw(extras, "newskills").map_or("", |n| crate::items::text(n, field));
        if !own.is_empty() {
            xml.push_str(&magic::leaf(field, own));
        }
    }
    xml.push_str("  </newskills>\n");

    xml.push_str("  <martialarts>\n");
    for art in base.items.iter().filter(|i| i.kind == ART) {
        let technique = |t: &OwnedItem| {
            let mut out = magic::leaf("guid", &people::uuid_of(&t.id));
            out += &magic::leaf("sourceid", &t.catalog_id);
            for (tag, text) in [
                ("name", &*t.name),
                ("source", t.field("source")),
                ("page", t.field("page")),
            ] {
                out += &magic::leaf(tag, text);
            }
            out += &magic::element("notes", &kept::note_of(extras, t))?;
            magic::more(&mut out, &t.data)?;
            Ok(format!("<martialarttechnique>{out}</martialarttechnique>"))
        };
        let techniques: String = art
            .children
            .iter()
            .map(technique)
            .collect::<ImportResult<_>>()?;
        let mut out = String::new();
        for (tag, text) in [
            ("guid", people::uuid_of(&art.id).as_str()),
            ("name", &art.name),
            ("sourceid", &art.catalog_id),
            ("rating", &art.rating.to_string()),
            (
                "cost",
                match art.field("cost") {
                    "" => "7",
                    cost => cost,
                },
            ),
            ("isquality", flag(art.field("isquality") == "True")),
            ("source", art.field("source")),
            ("page", art.field("page")),
        ] {
            out += &magic::leaf(tag, text);
        }
        out += &magic::element("notes", &kept::note_of(extras, art))?;
        magic::more(&mut out, &art.data)?;
        xml.push_str(&format!(
            "    <martialart>{out}<martialarttechniques>{techniques}</martialarttechniques></martialart>\n"
        ));
    }
    // Other things karma went on. Chummer works these out from items we don't keep in full.
    let listed = |name: &str| base.items.iter().any(|i| i.kind == ART && i.name == name);
    let arts = p.other.iter().filter(|o| o.kind == "Martial art");
    for o in arts.filter(|o| !listed(&o.name)) {
        xml.push_str(&format!(
            "    <martialart><name>{}</name><cost>{}</cost><isquality>False</isquality></martialart>\n",
            escape_xml(&o.name),
            o.karma
        ));
    }
    xml.push_str("  </martialarts>\n");
    xml.push_str(&magic::xml(base, extras)?);

    // Qualities
    xml.push_str("  <qualities>\n");
    let modules = base.purchases.life_modules.iter().map(life_module);
    // With priorities the talent isn't a quality here, but in the file it says which group it is.
    let aspect = base.magic_tradition.and_then(MagicTradition::aspect);
    let talent = base.qualities.iter().all(|q| q.name != ASPECTED);
    let talent = aspect.filter(|_| talent).map(|group| Quality {
        id: ASPECTED.to_string(),
        name: ASPECTED.to_string(),
        choice: group.to_string(),
        cost: 15,
        source: "SR5".to_string(),
        page: "69".to_string(),
        free: true,
        ..Default::default()
    });
    let all = talent.iter().chain(&base.qualities);
    for entry in modules.chain(all.map(|q| quality(q, extras))) {
        xml.push_str(&format!("    {}\n", magic::element("quality", &entry)?));
    }
    xml.push_str("  </qualities>\n");
    let mut notes = vec![];
    for one in made_up::write(&base.items, Edition::SR5, &mut notes) {
        improvements.push_str(&format!("    {}\n", magic::element("improvement", &one)?));
    }
    let ties = |c| people::ties(c, &base.qualities);
    improvements.extend(base.contacts.iter().map(ties));

    // Complex forms
    xml.push_str("  <complexforms>\n");
    for f in &base.complex_forms {
        let mut out = String::new();
        for (tag, text) in [
            ("guid", people::uuid_of(&f.id).as_str()),
            ("name", &f.name),
            ("useskill", f.field("useskill")),
            ("target", &f.target),
            ("duration", &f.duration),
            ("fv", &f.fading),
            ("extra", &f.choice),
            ("source", &f.source),
            ("page", &f.page),
            ("grade", if f.free { "1" } else { "0" }),
        ] {
            out += &magic::leaf(tag, text);
        }
        out += &magic::element("notes", &json!(extras.note(&f.id, &f.id)))?;
        if let Some(data) = &f.data {
            magic::more(&mut out, data)?;
        }
        xml.push_str(&format!("    <complexform>{out}</complexform>\n"));
    }
    xml.push_str("  </complexforms>\n");

    // Contacts
    xml.push_str("  <contacts>\n");
    for c in &base.contacts {
        let pictures = kept::mugshots(extras, &c.id);
        xml.push_str(&people::contact(c, &pictures));
    }
    xml.push_str("  </contacts>\n");
    xml.push_str(&people::career(career, extras));

    let old = old_belongings(base);
    let things = Things {
        edition: Edition::SR5,
        damage: condition,
        extras,
    };
    let (belongings, stacks) = split(base, |foci| belongings::gears(foci, &things))?;
    xml.push_str(&belongings::xml(&belongings, &things, &old)?);
    xml.push_str(&stacks);
    xml.push_str(&super::drugs::xml(&base.items)?);
    let kept = kept::improvements(extras, &xml);
    improvements.push_str(&kept::power_ties(base, &kept)?);
    for one in kept {
        improvements.push_str(&format!("    {}\n", magic::element("improvement", one)?));
    }
    xml.push_str(&format!(
        "  <improvements>\n{improvements}  </improvements>\n"
    ));
    let mut kept_up = condition::sustained(base, condition, &mut notes);
    // Powers of critters that are kept up aren't shown in play, but they aren't lost.
    let imported = kept::raw(extras, "sustainedobjects");
    let imported = imported.map(|s| match &s["sustainedobject"] {
        Value::Array(all) => all.iter().collect(),
        one => vec![one],
    });
    kept_up.extend(imported.into_iter().flatten().filter_map(|one| {
        let id = one["linkedobject"].as_str().filter(|id| !id.is_empty())?;
        (one["linkedobjecttype"] == "CritterPower" && xml.contains(id)).then(|| one.clone())
    }));
    xml.push_str("  <sustainedobjects>\n");
    for one in &kept_up {
        xml.push_str(&format!(
            "    {}\n",
            magic::element("sustainedobject", one)?
        ));
    }
    xml.push_str("  </sustainedobjects>\n");
    kept::finish(xml, base, extras, notes)
}

/// Belongings from before items were kept with their game data, by the list they go in.
pub(super) fn old_belongings(base: &CharacterBase) -> BTreeMap<&'static str, String> {
    let mut out: BTreeMap<&str, String> = BTreeMap::new();
    let mut add = |list, entry: String| out.entry(list).or_default().push_str(&entry);
    for a in &base.augmentations {
        let ess = format!("{:.2}", a.essence_cost as f64 / 100.0);
        let grade = match a.ungraded {
            true => "None".to_string(),
            false => format!("{:?}", a.grade),
        };
        add(
            "cyberwares",
            format!(
                "    <cyberware><name>{}</name><improvementsource>{:?}</improvementsource><grade>{}</grade><ess>{}</ess></cyberware>\n",
                escape_xml(&a.name),
                a.augmentation_type,
                grade,
                ess
            ),
        );
    }
    for w in &base.weapons {
        add(
            "weapons",
            format!(
                "    <weapon><name>{}</name><category>{}</category><damage>{}</damage><ap>{}</ap><mode>{}</mode><ammo>{}</ammo></weapon>\n",
                escape_xml(&w.name),
                escape_xml(&w.category),
                escape_xml(&w.damage),
                escape_xml(&w.ap),
                escape_xml(&w.mode),
                escape_xml(&w.ammo)
            ),
        );
    }
    for a in &base.armor {
        add(
            "armors",
            format!(
                "    <armor><name>{}</name><armor>{}</armor></armor>\n",
                escape_xml(&a.name),
                a.armor_value
            ),
        );
    }
    for g in &base.gear {
        let rating = g.rating.map(|r| r.to_string()).unwrap_or_default();
        add(
            "gears",
            format!(
                "    <gear><name>{}</name><category>{}</category><rating>{}</rating></gear>\n",
                escape_xml(&g.name),
                escape_xml(&g.category),
                rating
            ),
        );
    }
    for v in &base.vehicles {
        add(
            "vehicles",
            format!(
                "    <vehicle><name>{}</name><handling>{}</handling><speed>{}</speed><accel>{}</accel><body>{}</body><pilot>{}</pilot><sensor>{}</sensor></vehicle>\n",
                escape_xml(&v.name),
                escape_xml(&v.handling),
                v.speed,
                v.acceleration,
                v.body,
                v.pilot,
                v.sensor
            ),
        );
    }
    out
}

pub(super) fn quality(q: &Quality, extras: &Extras) -> Value {
    let mut out = match &q.data {
        Some(Value::Object(data)) => data.clone(),
        _ => Map::new(),
    };
    // Entries of the catalogue have it by another name.
    if !out.contains_key("guid")
        && let Some(id) = out.remove("id")
    {
        out.entry("sourceid").or_insert(id);
    }
    // Imported ones say more exactly where they are from.
    let from = out.get("qualitysource").and_then(Value::as_str);
    let from = from.filter(|f| crate::sr5::map::is_free(f) == q.free || *f == "Improvement");
    let plain = if q.free { "Metatype" } else { "Selected" };
    let source = from.unwrap_or(plain).to_string();
    out.insert("notes".to_string(), json!(extras.quality_note(q)));
    let mut set = |field: &str, value: String| out.insert(field.to_string(), json!(value));
    set("name", q.name.clone());
    set("guid", people::guid(q));
    set("extra", q.choice.clone());
    set("bp", q.cost.to_string());
    set("contributetolimit", flag(!q.outside_limit).to_string());
    set("canbuywithspellpoints", flag(q.spell_points).to_string());
    set("metagenic", flag(q.metagenic).to_string());
    set("metagenetic", flag(q.metagenic).to_string());
    set("qualitytype", format!("{:?}", q.quality_type));
    set("qualitysource", source);
    set("source", q.source.clone());
    set("page", q.page.clone());
    Value::Object(out)
}

/// The talent of those who have one magical skill group only.
const ASPECTED: &str = "Aspected Magician";

/// What a module gave is written where it is.
fn life_module(m: &LifeModule) -> Value {
    // Chummer skips what it doesn't know.
    let gave = match (m.grants.is_empty(), m.notes.is_empty()) {
        (true, true) => String::new(),
        _ => json!({"grants": m.grants, "notes": m.notes}).to_string(),
    };
    json!({
        "sourceid": m.module_id, "guid": m.id, "name": m.name, "extra": m.version,
        "bp": m.karma.to_string(), "contributetobp": "True", "contributetolimit": "False",
        "qualitytype": LIFE_MODULE, "qualitysource": LIFE_MODULE, "stage": m.stage,
        "source": m.source, "page": m.page, MODULE_GAVE: gave,
    })
}

pub(crate) fn flag(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

fn specs_xml(specs: &[Specialization]) -> String {
    let one = |s: &Specialization| {
        let name = escape_xml(&s.name);
        format!(
            "<spec><name>{name}</name><free>{}</free><expertise>{}</expertise></spec>",
            flag(s.free),
            flag(s.bonus > 2)
        )
    };
    specs.iter().map(one).collect()
}

pub(super) fn escape_xml(s: &str) -> String {
    // XML has no way to write other control characters.
    let allowed = |c: &char| !c.is_control() || matches!(c, '\t' | '\n' | '\r');
    let s: String = s.chars().filter(allowed).collect();
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
