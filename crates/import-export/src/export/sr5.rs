use std::collections::HashMap;

use sqlx::SqlitePool;

use personafix_core::model::{
    build::{BuildMethod, BuildSettings},
    character::CharacterBase,
    edition::Edition,
    magic::MagicTradition,
    priority::{PriorityLevel, PrioritySelection},
};

use personafix_core::rules::{sr5::SR5Rules, traits::CharacterRules};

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
    let attribute_xml: String = [
        ("BOD", attrs.body, limits.body),
        ("AGI", attrs.agility, limits.agility),
        ("REA", attrs.reaction, limits.reaction),
        ("STR", attrs.strength, limits.strength),
        ("WIL", attrs.willpower, limits.willpower),
        ("LOG", attrs.logic, limits.logic),
        ("INT", attrs.intuition, limits.intuition),
        ("CHA", attrs.charisma, limits.charisma),
        ("EDG", attrs.edge, limits.edge),
    ]
    .into_iter()
    .map(|(name, value, (min, max))| {
        let base = i32::from(value) - i32::from(min);
        format!(
            "    <attribute><name>{name}</name><metatypemin>{min}</metatypemin>\
             <metatypemax>{max}</metatypemax><base>{base}</base><karma>0</karma></attribute>\n"
        )
    })
    .collect();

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
  <nuyen>0</nuyen>
  <karma>0</karma>
  <totalkarma>0</totalkarma>
  <attributes>
{}    <attribute><name>ESS</name><base>6</base><karma>0</karma></attribute>
    <attribute><name>MAG</name><base>{}</base><karma>0</karma></attribute>
    <attribute><name>RES</name><base>{}</base><karma>0</karma></attribute>
  </attributes>
"#,
        escape_xml(&base.name),
        escape_xml(base.metatype.name()),
        escape_xml(limits.metavariant.as_deref().unwrap_or_default()),
        escape_xml(&limits.category),
        limits.cost,
        method_str(build.method),
        build.sum_to_ten,
        build.points,
        build.contact_multiplier,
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
        attribute_xml,
        attrs.magic.unwrap_or(0),
        attrs.resonance.unwrap_or(0),
    );

    // Skills
    xml.push_str("  <newskills>\n    <skills>\n");
    for skill in &base.skills {
        let suid = suid_by_name
            .get(&skill.name)
            .cloned()
            .unwrap_or_else(|| skill.id.clone());
        let spec = skill
            .specializations
            .first()
            .map(|s| s.name.as_str())
            .unwrap_or("");
        xml.push_str(&format!(
            "      <skill><suid>{}</suid><name>{}</name><base>{}</base><karma>0</karma><spec>{}</spec><specs></specs></skill>\n",
            escape_xml(&suid), escape_xml(&skill.name), skill.rating, escape_xml(spec)
        ));
    }
    xml.push_str("    </skills>\n    <knoskills>\n");
    for k in &base.knowledge_skills {
        xml.push_str(&format!(
            "      <skill><name>{}</name><base>{}</base><karma>0</karma><category>{}</category></skill>\n",
            escape_xml(&k.name), k.rating, escape_xml(&k.category)
        ));
    }
    xml.push_str("    </knoskills>\n  </newskills>\n");

    // Qualities
    xml.push_str("  <qualities>\n");
    for q in &base.qualities {
        let qtype = format!("{:?}", q.quality_type);
        xml.push_str(&format!(
            "    <quality><name>{}</name><type>{}</type><bp>{}</bp></quality>\n",
            escape_xml(&q.name),
            qtype,
            q.cost
        ));
    }
    xml.push_str("  </qualities>\n");

    // Cyberwares
    xml.push_str("  <cyberwares>\n");
    for a in &base.augmentations {
        let ess = format!("{:.2}", a.essence_cost as f64 / 100.0);
        xml.push_str(&format!(
            "    <cyberware><name>{}</name><category>{:?}</category><grade>{:?}</grade><ess>{}</ess></cyberware>\n",
            escape_xml(&a.name), a.augmentation_type, a.grade, ess
        ));
    }
    xml.push_str("  </cyberwares>\n");

    // Spells
    xml.push_str("  <spells>\n");
    for s in &base.spells {
        let t = if format!("{:?}", s.spell_type) == "Mana" {
            "M"
        } else {
            "P"
        };
        xml.push_str(&format!(
            "    <spell><name>{}</name><category>{:?}</category><type>{}</type><drain>{}</drain></spell>\n",
            escape_xml(&s.name), s.category, t, escape_xml(&s.drain)
        ));
    }
    xml.push_str("  </spells>\n");

    // Adept powers
    xml.push_str("  <powers>\n");
    for p in &base.adept_powers {
        let cost = format!("{:.2}", p.cost as f64 / 100.0);
        xml.push_str(&format!(
            "    <power><name>{}</name><pointsperlevel>{}</pointsperlevel><rating>{}</rating></power>\n",
            escape_xml(&p.name),
            cost,
            p.rating.max(1)
        ));
    }
    xml.push_str("  </powers>\n");

    // Complex forms
    xml.push_str("  <complexforms>\n");
    for f in &base.complex_forms {
        xml.push_str(&format!(
            "    <complexform><name>{}</name><target>{}</target><duration>{}</duration><fv>{}</fv></complexform>\n",
            escape_xml(&f.name), escape_xml(&f.target), escape_xml(&f.duration), escape_xml(&f.fading)
        ));
    }
    xml.push_str("  </complexforms>\n");

    // Contacts
    xml.push_str("  <contacts>\n");
    for c in &base.contacts {
        xml.push_str(&format!(
            "    <contact><name>{}</name><role>{}</role><connection>{}</connection><loyalty>{}</loyalty></contact>\n",
            escape_xml(&c.name), escape_xml(&c.archetype), c.connection, c.loyalty
        ));
    }
    xml.push_str("  </contacts>\n");

    // Weapons
    xml.push_str("  <weapons>\n");
    for w in &base.weapons {
        xml.push_str(&format!(
            "    <weapon><name>{}</name><category>{}</category><damage>{}</damage><ap>{}</ap><mode>{}</mode><ammo>{}</ammo></weapon>\n",
            escape_xml(&w.name), escape_xml(&w.category), escape_xml(&w.damage), escape_xml(&w.ap), escape_xml(&w.mode), escape_xml(&w.ammo)
        ));
    }
    xml.push_str("  </weapons>\n");

    // Armors
    xml.push_str("  <armors>\n");
    for a in &base.armor {
        xml.push_str(&format!(
            "    <armor><name>{}</name><armor>{}</armor></armor>\n",
            escape_xml(&a.name),
            a.armor_value
        ));
    }
    xml.push_str("  </armors>\n");

    // Gears
    xml.push_str("  <gears>\n");
    for g in &base.gear {
        let rating = g.rating.map(|r| r.to_string()).unwrap_or_default();
        xml.push_str(&format!(
            "    <gear><name>{}</name><category>{}</category><rating>{}</rating></gear>\n",
            escape_xml(&g.name),
            escape_xml(&g.category),
            rating
        ));
    }
    xml.push_str("  </gears>\n");

    // Vehicles
    xml.push_str("  <vehicles>\n");
    for v in &base.vehicles {
        xml.push_str(&format!(
            "    <vehicle><name>{}</name><handling>{}</handling><speed>{}</speed><acceleration>{}</acceleration><body>{}</body><pilot>{}</pilot><sensor>{}</sensor></vehicle>\n",
            escape_xml(&v.name), escape_xml(&v.handling), v.speed, v.acceleration, v.body, v.pilot, v.sensor
        ));
    }
    xml.push_str("  </vehicles>\n");

    xml.push_str("</character>\n");
    Ok(xml)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
