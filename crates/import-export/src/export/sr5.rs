use std::collections::{BTreeMap, HashMap};

use sqlx::SqlitePool;

use personafix_core::model::{
    belongings::Belongings,
    build::{BuildMethod, BuildSettings},
    character::CharacterBase,
    edition::Edition,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
    skills::Specialization,
};

use personafix_core::rules::{
    martial_arts::ART, sr5::SR5Rules, sr5_karma::special_start, traits::CharacterRules,
};

use super::magic;
use crate::error::{ImportError, ImportResult};

pub async fn export_sr5(base: &CharacterBase, game_data_pool: &SqlitePool) -> ImportResult<String> {
    let suid_by_name = load_skill_suids(game_data_pool, "SR5").await?;
    build_xml(base, &suid_by_name)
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
    }
}

fn magic_flags(
    tradition: Option<MagicTradition>,
) -> (&'static str, &'static str, &'static str, &'static str) {
    // (magenabled, adept, magician, technomancer)
    match tradition {
        Some(MagicTradition::Adept) => ("true", "true", "false", "false"),
        Some(MagicTradition::Magician) => ("true", "false", "true", "false"),
        Some(MagicTradition::MysticAdept) => ("true", "true", "true", "false"),
        Some(
            MagicTradition::AspectedSorcery
            | MagicTradition::AspectedConjuring
            | MagicTradition::AspectedEnchanting,
        ) => ("true", "false", "true", "false"),
        Some(MagicTradition::Technomancer) => ("false", "false", "false", "true"),
        None => ("false", "false", "false", "false"),
    }
}

fn build_xml(base: &CharacterBase, suid_by_name: &HashMap<String, String>) -> ImportResult<String> {
    let limits = base
        .racial_limits
        .clone()
        .or_else(|| SR5Rules.racial_limits(&base.metatype))
        .ok_or_else(|| {
            ImportError::Invalid(format!("no attribute limits known for {}", base.metatype))
        })?;
    let attrs = &base.attributes;
    let (magenabled, adept, magician, technomancer) = magic_flags(base.magic_tradition);
    // Explorers and the like have Magic without a talent of these.
    let magenabled = if attrs.magic.is_some() {
        "true"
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
    let attribute = |code: &str, name: &str, value: u8, (min, max): (u8, u8)| {
        let recorded = |map: &BTreeMap<String, u8>| i32::from(map.get(name).copied().unwrap_or(0));
        let karma = recorded(&base.purchases.attribute_karma);
        let free = recorded(&base.purchases.attribute_free);
        let points = i32::from(value) - i32::from(min) - karma - free;
        format!(
            "    <attribute><name>{code}</name><metatypemin>{min}</metatypemin>\
             <metatypemax>{max}</metatypemax><base>{points}</base><karma>{karma}</karma></attribute>\n"
        )
    };
    let attribute_xml: String = [
        ("BOD", "body", attrs.body, limits.body),
        ("AGI", "agility", attrs.agility, limits.agility),
        ("REA", "reaction", attrs.reaction, limits.reaction),
        ("STR", "strength", attrs.strength, limits.strength),
        ("WIL", "willpower", attrs.willpower, limits.willpower),
        ("LOG", "logic", attrs.logic, limits.logic),
        ("INT", "intuition", attrs.intuition, limits.intuition),
        ("CHA", "charisma", attrs.charisma, limits.charisma),
        ("EDG", "edge", attrs.edge, limits.edge),
    ]
    .into_iter()
    .map(|(code, name, value, range)| attribute(code, name, value, range))
    .collect();
    let start = special_start(
        base.magic_tradition,
        base.priority_selection.as_ref(),
        base.purchases.special_start,
        &build,
    );
    let special = |code: &str, name: &str, value: Option<u8>| {
        let min = start.filter(|_| value.is_some()).unwrap_or(0);
        attribute(code, name, value.unwrap_or(0), (min, min.max(6)))
    };
    let magic_xml = special("MAG", "magic", attrs.magic);
    let resonance_xml = special("RES", "resonance", attrs.resonance);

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

    let mut xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<character>
  <name>{}</name>
  <metatype>{}</metatype>
  <metavariant>{}</metavariant>
  <metatypecategory>{}</metatypecategory>
  <metatypebp>{}</metatypebp>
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
  <nuyen>0</nuyen>
  <karma>0</karma>
  <totalkarma>0</totalkarma>
  <attributes>
{}    <attribute><name>ESS</name><base>6</base><karma>0</karma></attribute>
{}{}  </attributes>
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
        attribute_xml,
        magic_xml,
        resonance_xml,
        purchases,
    );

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
    xml.push_str("    </knoskills>\n  </newskills>\n");

    xml.push_str("  <martialarts>\n");
    for art in base.items.iter().filter(|i| i.kind == ART) {
        let techniques = art.children.iter().map(|t| {
            format!(
                "<martialarttechnique><sourceid>{}</sourceid><name>{}</name></martialarttechnique>",
                escape_xml(&t.catalog_id),
                escape_xml(&t.name)
            )
        });
        let cost = match art.field("cost") {
            "" => "7",
            cost => cost,
        };
        xml.push_str(&format!(
            "    <martialart><name>{}</name><sourceid>{}</sourceid><cost>{}</cost><isquality>{}</isquality>\
             <martialarttechniques>{}</martialarttechniques></martialart>\n",
            escape_xml(&art.name),
            escape_xml(&art.catalog_id),
            escape_xml(cost),
            flag(art.field("isquality") == "True"),
            techniques.collect::<String>()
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
    xml.push_str(&magic::xml(base)?);

    // Qualities
    xml.push_str("  <qualities>\n");
    for q in &base.qualities {
        xml.push_str(&format!(
            "    <quality><name>{}</name><extra>{}</extra><bp>{}</bp><contributetolimit>{}</contributetolimit><canbuywithspellpoints>{}</canbuywithspellpoints><metagenetic>{}</metagenetic><qualitytype>{:?}</qualitytype><qualitysource>{}</qualitysource><source>{}</source><page>{}</page></quality>\n",
            escape_xml(&q.name),
            escape_xml(&q.choice),
            q.cost,
            flag(!q.outside_limit),
            flag(q.spell_points),
            flag(q.metagenic),
            q.quality_type,
            if q.free { "Metatype" } else { "Selected" },
            escape_xml(&q.source),
            escape_xml(&q.page),
        ));
    }
    xml.push_str("  </qualities>\n");
    xml.push_str(&format!(
        "  <improvements>\n{improvements}  </improvements>\n"
    ));

    // Belongings are written without what is fitted in them.
    let belongings = Belongings::of(base);
    // Cyberwares
    xml.push_str("  <cyberwares>\n");
    for a in &belongings.augmentations {
        let ess = format!("{:.2}", a.essence_cost as f64 / 100.0);
        let grade = match a.ungraded {
            true => "None".to_string(),
            false => format!("{:?}", a.grade),
        };
        xml.push_str(&format!(
            "    <cyberware><name>{}</name><improvementsource>{:?}</improvementsource><grade>{}</grade><ess>{}</ess></cyberware>\n",
            escape_xml(&a.name), a.augmentation_type, grade, ess
        ));
    }
    xml.push_str("  </cyberwares>\n");

    // Complex forms
    xml.push_str("  <complexforms>\n");
    for f in &base.complex_forms {
        xml.push_str(&format!(
            "    <complexform><guid>{}</guid><name>{}</name><useskill>{}</useskill><target>{}</target><duration>{}</duration><fv>{}</fv><extra>{}</extra><source>{}</source><page>{}</page><grade>{}</grade></complexform>\n",
            escape_xml(&f.id), escape_xml(&f.name), escape_xml(f.field("useskill")), escape_xml(&f.target),
            escape_xml(&f.duration), escape_xml(&f.fading), escape_xml(&f.choice), escape_xml(&f.source),
            escape_xml(&f.page), i32::from(f.free)
        ));
    }
    xml.push_str("  </complexforms>\n");

    // Contacts
    xml.push_str("  <contacts>\n");
    for c in &base.contacts {
        xml.push_str(&format!(
            "    <contact><name>{}</name><role>{}</role><connection>{}</connection><loyalty>{}</loyalty><free>{}</free><family>{}</family><blackmail>{}</blackmail><group>{}</group></contact>\n",
            escape_xml(&c.name), escape_xml(&c.archetype), c.connection, c.loyalty, flag(c.free), flag(c.family), flag(c.blackmail), flag(c.group)
        ));
    }
    xml.push_str("  </contacts>\n");

    // Weapons
    xml.push_str("  <weapons>\n");
    for w in &belongings.weapons {
        xml.push_str(&format!(
            "    <weapon><name>{}</name><category>{}</category><damage>{}</damage><ap>{}</ap><mode>{}</mode><ammo>{}</ammo></weapon>\n",
            escape_xml(&w.name), escape_xml(&w.category), escape_xml(&w.damage), escape_xml(&w.ap), escape_xml(&w.mode), escape_xml(&w.ammo)
        ));
    }
    xml.push_str("  </weapons>\n");

    // Armors
    xml.push_str("  <armors>\n");
    for a in &belongings.armor {
        xml.push_str(&format!(
            "    <armor><name>{}</name><armor>{}</armor></armor>\n",
            escape_xml(&a.name),
            a.armor_value
        ));
    }
    xml.push_str("  </armors>\n");

    // Gears
    xml.push_str("  <gears>\n");
    for g in &belongings.gear {
        let rating = g.rating.map(|r| r.to_string()).unwrap_or_default();
        let item = base.items.iter().find(|i| i.id == g.id);
        let focus = item.map_or(String::new(), |i| {
            let choice = escape_xml(&i.choice);
            format!("<extra>{choice}</extra><bonded>{}</bonded>", flag(i.bonded))
        });
        xml.push_str(&format!(
            "    <gear><name>{}</name><category>{}</category><rating>{}</rating>{focus}</gear>\n",
            escape_xml(&g.name),
            escape_xml(&g.category),
            rating
        ));
    }
    xml.push_str("  </gears>\n");
    xml.push_str(&super::drugs::xml(&base.items)?);

    // Vehicles
    xml.push_str("  <vehicles>\n");
    for v in &belongings.vehicles {
        xml.push_str(&format!(
            "    <vehicle><name>{}</name><handling>{}</handling><speed>{}</speed><accel>{}</accel><body>{}</body><pilot>{}</pilot><sensor>{}</sensor></vehicle>\n",
            escape_xml(&v.name), escape_xml(&v.handling), v.speed, v.acceleration, v.body, v.pilot, v.sensor
        ));
    }
    xml.push_str("  </vehicles>\n");

    xml.push_str("</character>\n");
    Ok(xml)
}

pub(super) fn flag(value: bool) -> &'static str {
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
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
