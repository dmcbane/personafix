//! Compares skills, their limits and martial arts with every character that comes with Chummer.
//!
//! `cargo test -p personafix-import-export --test skills_oracle -- --ignored`

mod common;

use personafix_core::engine::learning;
use personafix_core::model::{
    character::CharacterBase,
    edition::Edition,
    items::OwnedItem,
    skills::{Skill, Specialization},
};
use personafix_core::rules::{martial_arts, sr4::SR4Rules, sr4_bp, traits::CharacterRules};
use serde_json::Value;

fn text<'a>(node: &'a Value, field: &str) -> &'a str {
    node[field].as_str().unwrap_or_default()
}

fn each<'a>(root: &'a Value, list: &str, item: &str) -> Vec<&'a Value> {
    match root.get(list).and_then(|l| l.get(item)) {
        None => vec![],
        Some(Value::Array(all)) => all.iter().collect(),
        Some(one) => vec![one],
    }
}

fn names(all: &[Specialization]) -> Vec<&str> {
    all.iter().map(|s| s.name.as_str()).collect()
}

/// Every save records the highest rating of every skill, learned or not.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn sr4_highest_ratings_match_the_saves() {
    let facts = personafix_data::skills::facts(&common::pool().await, Edition::SR4).await;
    let facts = facts.unwrap();
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr4_saves("").await {
        let sheet = SR4Rules.apply_improvements(&base, &[]);
        let ours = learning::of(&sheet, &facts);
        for s in each(&raw, "skills", "skill") {
            let knowledge = text(s, "knowledge") == "True";
            let list = if knowledge {
                &ours.knowledge
            } else {
                &ours.skills
            };
            // Native languages have no rating.
            let Some(r) = list.iter().find(|r| r.name == text(s, "name")) else {
                continue;
            };
            checked += 1;
            if r.most.to_string() != text(s, "ratingmax") {
                let (skill, theirs) = (text(s, "name"), text(s, "ratingmax"));
                wrong.push(format!("{name} {skill}: ours {}, saved {theirs}", r.most));
            }
        }
    }
    let known = [
        // A dragon with these at 10, below the 12 its kind had when it was made.
        ("Rainwalker", 3),
        // Aptitude or Incompetent was taken, as their improvements show, but the skill was saved
        // with the limit from before.
        ("Christy Daee.chum Artisan", 1),
        ("Ork Street Samurai.chum Pistols", 1),
        ("Troll Samurai.chum Hacking", 1),
        ("Covert Ops Specialist.chum First Aid", 1),
        ("Drone Rigger.chum Pilot Aircraft", 1),
        ("examples/Street Samurai.chum Hacking", 1),
    ];
    for (name, count) in known {
        let before = wrong.len();
        wrong.retain(|w: &String| !w.contains(name));
        assert_eq!(before - wrong.len(), count, "{name}");
    }
    assert_eq!(checked, 31407);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[tokio::test]
#[ignore = "needs vendor/"]
async fn sr4_skills_are_as_saved() {
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr4_saves("").await {
        for s in each(&raw, "skills", "skill") {
            let (skill, spec) = (text(s, "name"), text(s, "spec"));
            let rating: u8 = text(s, "rating").parse().unwrap();
            if skill.is_empty() {
                continue;
            }
            let found = if text(s, "knowledge") == "True" {
                let mut all = base.knowledge_skills.iter();
                all.find(|k| k.name == skill && names(&k.specializations).concat() == spec)
                    .map(|k| {
                        (
                            k.rating,
                            names(&k.specializations).concat(),
                            k.category.clone(),
                        )
                    })
            } else if rating == 0 {
                continue;
            } else {
                let mut all = base.skills.iter();
                let own = all.find(|k| k.name == skill && (!k.exotic || k.subject() == spec));
                let own = own.map(|k| {
                    let specs = names(&k.specializations).concat();
                    (k.rating, specs, k.category.clone())
                });
                own.or_else(|| {
                    let learned = learning::learned(&base, skill);
                    let category = text(s, "skillcategory").to_string();
                    (learned > 0).then_some((learned, String::new(), category))
                })
            };
            checked += 1;
            let saved = (
                rating,
                spec.to_string(),
                text(s, "skillcategory").to_string(),
            );
            if found.as_ref() != Some(&saved) {
                wrong.push(format!("{name} {skill}: ours {found:?}, saved {saved:?}"));
            }
        }
        let native = |s: &&Value| {
            let language = text(s, "skillcategory") == "Language";
            language && text(s, "knowledge") == "True" && text(s, "rating") == "0"
        };
        let native = each(&raw, "skills", "skill")
            .into_iter()
            .filter(native)
            .count();
        let ours = base.knowledge_skills.iter().filter(|k| k.native).count();
        if ours != native {
            wrong.push(format!("{name}: {ours} native languages, saved {native}"));
        }
        for g in each(&raw, "skillgroups", "skillgroup") {
            let rating: u8 = text(g, "rating").parse().unwrap();
            if rating > 0 && text(g, "broken") != "True" {
                checked += 1;
                let mut all = base.skill_groups.iter();
                if !all.any(|o| o.name == text(g, "name") && o.rating == rating) {
                    wrong.push(format!("{name}: group {} {rating}", text(g, "name")));
                }
            }
        }
    }
    assert_eq!(checked, 7003);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Files made with build points record how many free knowledge points there were.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn sr4_knowledge_points_match_the_saves() {
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr4_saves("").await {
        if text(&raw, "buildmethod") != "BP" || text(&raw, "created") == "True" {
            continue;
        }
        let ours = sr4_bp::knowledge_pool(&common::as_draft(&base));
        checked += 1;
        if ours.to_string() != text(&raw, "knowpts") {
            wrong.push(format!("{name}: {ours}, saved {}", text(&raw, "knowpts")));
        }
    }
    assert_eq!(checked, 256);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[tokio::test]
#[ignore = "needs vendor/"]
async fn martial_arts_are_imported() {
    let pool = common::pool().await;
    let mut found = vec![];
    let sr4 = common::sr4_saves("").await.into_iter();
    for (name, raw, base) in sr4.chain(common::sr5_saves().await) {
        let arts = each(&raw, "martialarts", "martialart");
        let ours: Vec<_> = base
            .items
            .iter()
            .filter(|i| i.kind == martial_arts::ART)
            .collect();
        assert_eq!(arts.len(), ours.len(), "{name}");
        for (art, own) in arts.into_iter().zip(ours) {
            assert_eq!(own.name, text(art, "name"), "{name}");
            let mut known = each(art, "martialartadvantages", "martialartadvantage");
            known.extend(each(art, "martialarttechniques", "martialarttechnique"));
            let theirs: Vec<&str> = known.iter().map(|k| text(k, "name")).collect();
            let children: Vec<&str> = own.children.iter().map(|c| c.name.as_str()).collect();
            assert_eq!(children, theirs, "{name}");
            let karma = base.edition == Edition::SR5;
            let cost = martial_arts::cost(std::slice::from_ref(own), &[], base.edition, karma);
            found.push((own.name.clone(), theirs.len(), cost));
        }
        if base.edition == Edition::SR5 {
            let xml = personafix_import_export::export::sr5::export_sr5(&base, &pool).await;
            let again = personafix_import_export::sr5::parse_str(&xml.unwrap()).unwrap();
            let again = personafix_import_export::sr5::map::import_sr5(&again, &pool, "c", "id");
            let again = again.await.unwrap();
            let arts = |b: &CharacterBase| -> Vec<(String, Vec<String>)> {
                let all = b.items.iter().filter(|i| i.kind == martial_arts::ART);
                let teaches = |i: &OwnedItem| i.children.iter().map(|c| c.name.clone()).collect();
                all.map(|i| (i.name.clone(), teaches(i))).collect()
            };
            assert_eq!(arts(&again), arts(&base), "{name} after export");
        }
        let maneuvers = each(&raw, "martialartmaneuvers", "martialartmaneuver").len();
        let ours = base
            .items
            .iter()
            .filter(|i| i.kind == martial_arts::MANEUVER);
        assert_eq!(ours.count(), maneuvers, "{name}");
        let missing = base
            .notes
            .lines()
            .filter(|l| l.contains("not in the game data"));
        println!("{name}: {:?}", missing.collect::<Vec<_>>());
    }
    let found: Vec<_> = found.iter().map(|(n, k, c)| (n.as_str(), *k, *c)).collect();
    // By rating in SR4, in build points; by technique in SR5, in karma.
    let expected = [
        ("Savate", 2, 10),
        ("Karate", 3, 15),
        ("Boxing", 2, 5),
        ("Turkish Archery", 1, 7),
        ("The Cowboy Way", 2, 12),
        ("Parkour", 2, 12),
        ("Carromeleg", 1, 7),
        ("Tae Kwon Do", 3, 17),
    ];
    assert_eq!(found, expected);
}

/// SR5 files leave out names of skills, so these are compared by what they come to.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn sr5_skills_are_as_saved() {
    let number = |node: &Value, field: &str| text(node, field).parse::<i32>().unwrap_or(0);
    let specs = |node: &Value| -> Vec<String> {
        let all = each(node, "specs", "spec").into_iter();
        all.map(|s| text(s, "name").to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let (mut checked, mut wrong) = (0, vec![]);
    for (name, raw, base) in common::sr5_saves().await {
        let new = &raw["newskills"];
        for k in each(new, "knoskills", "skill") {
            let saved = number(k, "base") + number(k, "karma");
            if text(k, "name").is_empty() {
                continue;
            }
            checked += 1;
            let mut all = base.knowledge_skills.iter();
            let own = all.find(|o| o.name == text(k, "name"));
            let ours = own.map(|o| {
                (
                    i32::from(o.rating),
                    names(&o.specializations).join(","),
                    o.category.as_str(),
                )
            });
            let category = ["type", "skillcategory", "category"].map(|f| text(k, f));
            let category = category
                .into_iter()
                .find(|c| !c.is_empty())
                .unwrap_or("Knowledge");
            let saved = (saved, specs(k).join(","), category);
            if ours.as_ref() != Some(&saved) {
                wrong.push(format!(
                    "{name} {}: ours {ours:?}, saved {saved:?}",
                    text(k, "name")
                ));
            }
        }
        let improved = |kind: &str, name: &str| -> i32 {
            let all = each(&raw, "improvements", "improvement").into_iter();
            all.filter(|i| text(i, "improvementttype") == kind && text(i, "improvedname") == name)
                .map(|i| number(i, "val") * number(i, "rating").max(1))
                .sum()
        };
        let mut groups = vec![];
        for g in each(new, "groups", "group") {
            let group = text(g, "name");
            let own = number(g, "base") + number(g, "karma");
            let given = improved("SkillGroupBase", group) + improved("SkillGroupLevel", group);
            if own + given > 0 {
                groups.push((group, own + given));
            }
        }
        groups.sort_unstable();
        let mut ours: Vec<_> = base
            .skill_groups
            .iter()
            .map(|g| (g.name.as_str(), i32::from(g.rating)))
            .collect();
        ours.sort_unstable();
        checked += groups.len();
        if ours != groups {
            wrong.push(format!("{name}: groups {ours:?}, saved {groups:?}"));
        }
        for s in each(new, "skills", "skill") {
            let of = |o: &&Skill| o.id.split(':').next() == Some(text(s, "suid"));
            let mut all = base.skills.iter().filter(of);
            let own = all
                .clone()
                .find(|o| !o.exotic || o.subject() == text(s, "specific"));
            let Some(own) = own.or(all.next()) else {
                if number(s, "base") + number(s, "karma") > 0 || !specs(s).is_empty() {
                    wrong.push(format!("{name}: {} is missing", text(s, "suid")));
                }
                continue;
            };
            checked += 1;
            // Points in a skill whose group has points are left over, and don't count.
            let group = base
                .skill_groups
                .iter()
                .find(|g| g.skills.contains(&own.name));
            let points = match group {
                Some(g) if g.rating > g.karma => 0,
                _ => number(s, "base"),
            };
            let given = improved("SkillBase", &own.name) + improved("SkillLevel", &own.name);
            let above = i32::from(own.rating) - group.map_or(0, |g| i32::from(g.rating));
            let levels = points + number(s, "karma") + given;
            if above != levels || (!own.exotic && names(&own.specializations) != specs(s)) {
                let theirs = specs(s);
                wrong.push(format!("{name}: {own:?}, saved {levels} {theirs:?}"));
            }
        }
        let problems = learning::creation_problems(&common::as_draft(&base));
        wrong.extend(problems.iter().map(|(_, p)| format!("{name}: {p}")));
    }
    assert_eq!(checked, 559);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What the rules for new characters say about ones that were made with Chummer.
#[tokio::test]
#[ignore = "needs vendor/"]
async fn sr4_characters_keep_to_the_creation_rules() {
    let mut found = vec![];
    for (name, _, base) in common::sr4_saves("").await {
        let problems = learning::creation_problems(&common::as_draft(&base)).into_iter();
        found.extend(problems.map(|(_, p)| format!("{name}: {p}")));
    }
    let known = [
        // Uncouth or Uneducated, with a group that Chummer greys out for them.
        ("Centaur Soldier.chum: Influence", 1),
        ("The Iron Horse.chum: Electronics", 1),
        ("The Iron Horse.chum: Influence", 1),
        // The file leaves the weapon out.
        ("Rainwalker.chum: Exotic Ranged Weapon", 1),
        ("Stone Homunculi.chum: Exotic Ranged Weapon", 1),
        // Spanish is listed twice.
        ("Picador.chum: 2 native languages", 1),
        // Resonance skills without Resonance.
        ("Urban Anthropologist", 3),
        ("Antiquities and Oddities Dealer.chum: Decompiling", 1),
        // Boxing at 1, with two advantages.
        ("Derma Club Security.chum: Boxing", 1),
    ];
    for (name, count) in known {
        let before = found.len();
        found.retain(|f: &String| !f.contains(name));
        assert_eq!(before - found.len(), count, "{name}");
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
