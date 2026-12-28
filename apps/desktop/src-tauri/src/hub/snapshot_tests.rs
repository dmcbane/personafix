use std::collections::BTreeSet;

use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::attributes::Metatype;
use personafix_core::model::character::CharacterBase;
use personafix_core::model::details::Details;
use personafix_core::sheets::{Block, Options, Row, Table};
use personafix_hub::token::Token;
use serde_json::{Value, json};

use super::*;
use crate::commands::campaign::create_campaign_db;
use crate::commands::character::{create_character_db, get_character_base_db};
use crate::commands::metatypes::get_racial_limits_for;
use crate::commands::sheets::in_language;
use crate::commands::sheets::tests::{game, saves};
use crate::commands::test_support::setup_test_db;
use crate::hub::client::tests::{Fake, answer};
use crate::hub::commands::{look, target, upload};
use crate::hub::keep::{Hub, Keep, from};
use crate::hub::picture::tests::small_png;

const NOTHING: Share = Share {
    notes: false,
    description: false,
    portrait: false,
};
const EDITIONS: [Edition; 3] = [Edition::SR4, Edition::SR5, Edition::SR6];

fn edition_name(edition: Edition) -> String {
    edition.to_string()
}

async fn campaign() -> SqlitePool {
    let pool = setup_test_db().await;
    for edition in EDITIONS {
        let name = edition_name(edition);
        create_campaign_db(&pool, &name, "Campaign", &name)
            .await
            .unwrap();
    }
    pool
}

fn item(id: &str, kind: &str) -> Value {
    json!({
        "id": id, "kind": kind, "catalog_id": "x", "name": "Thing", "rating": 1, "quantity": 1.0,
        "choice": "red", "equipped": true, "stored": "car", "loaded": "Balls", "overclocked": "a",
        "grade": {"name": "Used", "cost": 1.0, "essence": 1.0, "avail": 0, "bonus": {"a": "b"}},
        "data": {"source": "SR5", "page": "1", "category": "Blades", "unknown": "x"},
        "by_hand": {"name": "Named", "notes": "mine", "price": 5, "bonus": {"a": "b"}},
        "children": [], "included": false, "wireless": true, "bonded": true, "active": true,
    })
}

fn contact(id: &str) -> Value {
    json!({
        "id": id, "name": "Bob", "archetype": "Cook", "connection": 1, "loyalty": 1,
        "notes": "n", "metatype": "m", "gender": "g", "age": "a", "relation": "r", "payment": "p",
        "hobby": "h", "personal_life": "l", "location": "o", "group_name": "g", "file": "f",
        "brought_by": "b",
    })
}

/// A character with something in every text that there is.
async fn sample(pool: &SqlitePool, edition: Edition, critter: bool) -> Value {
    let id = format!("start{edition}");
    let name = edition_name(edition);
    let mut limits = get_racial_limits_for(&Edition::SR5, &Metatype::Human).unwrap();
    limits.edition = edition;
    let human = (&Metatype::Human, Some(&limits));
    create_character_db(pool, &id, &name, &edition, "Name", human.0, human.1)
        .await
        .unwrap();
    let mut base = json!(get_character_base_db(pool, &id).await.unwrap());
    let quality = json!({
        "id": "q", "name": "Brave", "quality_type": "Positive", "cost": 5, "source": "s",
        "page": "1", "improvements": [{"SpecialModifier": {"name": "a", "value": "b"}}],
        "incompatible_with": ["x"], "data": {"a": "b"}, "choice": "c", "option": "o",
    });
    let skill = |name: &str| {
        json!({
            "id": name, "name": name, "linked_attribute": "agility", "group": "g", "rating": 3,
            "specializations": [{"name": "special", "bonus": 2}], "category": "Combat Active",
        })
    };
    let knows = json!({
        "name": "Cakes", "category": "Interest", "rating": 2,
        "specializations": [{"name": "Cream", "bonus": 2}],
    });
    let spell = json!({
        "id": "s", "name": "Glow", "category": "Combat", "spell_type": "Mana", "range": "LOS",
        "damage": "P", "duration": "I", "drain": "F-3", "source": "s", "page": "1",
        "descriptors": "d", "data": {"a": "b"}, "choice": "c",
    });
    let power = json!({
        "id": "p", "name": "Jump", "cost": 25, "levels": true, "source": "s", "page": "1",
        "rating": 1, "data": {"a": "b"}, "choice": "c",
    });
    let form = json!({
        "id": "f", "name": "Ping", "target": "Device", "duration": "I", "fading": "L",
        "source": "s", "page": "1", "rating": 1, "category": "c", "data": {"a": "b"},
        "choice": "c", "options": [{"name": "o", "rating": 1, "most": 2, "source": "s",
        "page": "1"}],
    });
    let house = json!({
        "name": "House", "books": ["b"], "rules": {},
        "data": [{"id": "i", "name": "n", "version": "1", "print": "p"}],
    });
    let all = json!({
        "tradition_name": "Baker", "magic_tradition": "MysticAdept", "notes": "n",
        "skills": [skill("Baking")], "knowledge_skills": [knows],
        "skill_groups": [{"name": "Group", "skills": ["Baking"], "rating": 1,
            "categories": ["c"]}],
        "qualities": [quality], "spells": [spell], "adept_powers": [power],
        "complex_forms": [form], "contacts": [contact("c1"), contact("c2")],
        "items": [
            item("i1", "gear/gears"), item("i2", "weapons/weapons"), item("i3", "armor/armors"),
            item("i4", "vehicles/vehicles"), item("i5", "cyberware/cyberwares"),
            item("i6", "lifestyles/lifestyles"),
        ],
        "purchases": {
            "attribute_karma": {"body": 0}, "attribute_adjusted": {"body": 0},
            "group_sizes": {"g": 0}, "attribute_free": {"body": 0},
            "other": [{"kind": "k", "name": "n", "karma": 1}],
            "life_modules": [{"id": "l", "module_id": "m", "name": "Life", "version": "v",
                "stage": "s", "karma": 1, "source": "s", "page": "1", "notes": ["n"],
                "grants": [
                    {"Skill": {"name": "Rowing", "linked_attribute": "body", "category": "c",
                        "levels": 1, "specialization": "s"}},
                    {"Contact": {"name": "Friend", "connection": 1, "loyalty": 1}},
                ]}],
        },
    });
    let old = json!({
        "augmentations": [{"id": "a", "name": "Eye", "augmentation_type": "Cyberware",
            "grade": "Used", "essence_cost": 10, "availability": "1", "cost": 1, "source": "s",
            "page": "1", "improvements": []}],
        "weapons": [{"id": "w", "name": "Old spoon", "category": "c", "damage": "1", "ap": "0",
            "mode": "SA", "recoil_comp": 0, "ammo": "1", "availability": "1", "cost": 1,
            "source": "s", "page": "1"}],
        "armor": [{"id": "r", "name": "Old apron", "armor_value": 1, "availability": "1",
            "cost": 1, "source": "s", "page": "1"}],
        "gear": [{"id": "g", "name": "Old bowl", "category": "c", "rating": 1,
            "availability": "1", "cost": 1, "source": "s", "page": "1"}],
        "vehicles": [{"id": "v", "name": "Old cart", "handling": "1", "speed": 1,
            "acceleration": 1, "body": 1, "armor": 1, "pilot": 1, "sensor": 1,
            "availability": "1", "cost": 1, "source": "s", "page": "1"}],
    });
    for (key, value) in all.as_object().into_iter().chain(old.as_object()).flatten() {
        base[key] = value.clone();
    }
    base["build"] = json!({
        "name": "Method", "method": "Karma", "points": 800, "sum_to_ten": 0, "priority_array": [],
        "quality_limit": 25, "contact_multiplier": 3, "resources": {}, "max_nuyen_karma": 1,
        "max_availability": 12, "house": house,
    });

    base["racial_limits"]["metavariant"] = json!("Neighbour");
    base["racial_limits"]["category"] = json!("Metahuman");
    base["racial_limits"]["bonus"] = json!({"a": "b"});
    if critter {
        base["racial_limits"]["critter"] = json!({
            "catalog_id": "x", "force": 3, "most_skill": 6, "optional_powers": "o",
            "possession": "p", "vessel": "Chair", "owner": {"character_id": "a", "item_id": "b"},
        });
    }

    let mut changed = contact("c2");
    changed["name"] = json!("Bobby");
    let grade = json!({"name": "Used", "cost": 1.0, "essence": 1.0, "avail": 0});
    let events = vec![
        json!({"HouseRulesChanged": {"house": house}}),
        json!({"RunCompleted": {"run_id": "r", "name": "n", "date": "d", "notes": "n"}}),
        json!({"KarmaReceived": {"amount": 500, "reason": "r", "run_id": "i"}}),
        json!({"KarmaSpent": {"amount": 1, "description": "d"}}),
        json!({"NuyenReceived": {"amount": 90000, "reason": "r", "run_id": "i"}}),
        json!({"NuyenSpent": {"amount": 1, "description": "d"}}),
        json!({"GearAcquired": {"item_id": "ga", "item_name": "Gift", "cost": 1}}),
        json!({"GearLost": {"item_id": "ga", "item_name": "Gift"}}),
        json!({"ContactAdded": {"contact_id": "c3", "name": "Bill", "connection": 1, "loyalty": 1}}),
        json!({"ContactChanged": {"contact_id": "c3", "new_connection": 2, "new_loyalty": 2}}),
        json!({"ContactLost": {"contact_id": "c3", "reason": "r"}}),
        json!({"SkillImproved": {"skill_name": "Baking", "from": 3, "to": 4, "karma_cost": 1,
            "linked_attribute": "agility", "subject": "s"}}),
        json!({"SkillLearned": {"skill": skill("Singing"), "karma_cost": 1}}),
        json!({"SkillGroupImproved": {"group_name": "Group", "members": ["Baking"], "from": 1, "to": 2,
            "karma_cost": 1}}),
        json!({"KnowledgeSkillLearned": {"skill": {"name": "Pies", "category": "Interest", "rating": 1,
            "specializations": [{"name": "Apple", "bonus": 2}]}, "karma_cost": 1}}),
        json!({"KnowledgeSkillImproved": {"skill_name": "Cakes", "from": 2, "to": 3, "karma_cost": 1}}),
        json!({"SpecializationLearned": {"skill_name": "Singing", "knowledge": false,
            "specialization": "Loud", "karma_cost": 1}}),
        json!({"ExpertiseLearned": {"skill_name": "Singing", "specialization": "Loud", "karma_cost": 1}}),
        json!({"AttributeImproved": {"attribute": "body", "from": 1, "to": 2, "karma_cost": 1}}),
        json!({"Initiated": {"new_grade": 1, "karma_cost": 1}}),
        json!({"SpellLearned": {"spell": spell, "karma_cost": 1}}),
        json!({"PowerChanged": {"power": power}}),
        json!({"PowerRemoved": {"power_id": "none", "power_name": "n"}}),
        json!({"PowerPointsChanged": {"points": 1, "karma_cost": 1}}),
        json!({"Transhumanized": {"new_grade": 1, "karma_cost": 1}}),
        json!({"Awakened": {"talent": "Adept", "karma_cost": 1}}),
        json!({"Submerged": {"new_grade": 1, "karma_cost": 1}}),
        json!({"GroupMembershipChanged": {"member": true, "karma_cost": 1}}),
        json!({"FormChanged": {"form": form, "karma_cost": 1}}),
        json!({"QualityAdded": {"quality_id": "q2", "quality_name": "Kind", "karma_cost": 1,
            "quality": quality}}),
        json!({"QualityRemoved": {"quality_id": "q3", "quality_name": "Rude", "karma_cost": 1}}),
        json!({"PathStepped": {"step": {"name": "Step", "data": {"a": "b"}, "choice": "c",
            "gained": [quality], "bought_off": "none", "karma": 1, "nuyen": 1}}}),
        json!({"EssenceDrained": {"now": 500, "reason": "r"}}),
        json!({"EssenceLost": {"amount": 10, "reason": "r"}}),
        json!({"Fed": {"step": {"Reconnected": {"karma": 1}}}}),
        json!({"Habit": {"step": {"Dropped": {"substance": "s"}}}}),
        json!({"Quickening": {"step": {"Quickened": {"spell": {"id": "q", "name": "Glow",
            "category": "Illusion", "force": 2, "karma": 1}}}}}),
        json!({"Ally": {"step": {"Bound": {"karma": 1, "ally": {"id": "a", "name": "Fluff",
            "force": 1, "edge": 1, "way": "Materialization", "forms": 1, "powers": ["Purr"],
            "skills": ["Baking"], "spells": [{"name": "Glow", "known": true}]}}}}}),
        json!({"CyberzombieMade": {"items": [item("i7", "cyberware/cyberwares")]}}),
        json!({"ItemAcquired": {"item": item("i8", "gear/gears"), "parent_id": "i1", "nuyen": 1}}),
        json!({"ItemAcquired": {"item": item("i9", "gear/gears"), "nuyen": 1}}),
        json!({"ItemChanged": {"item_id": "i9", "item_name": "Thing", "change": {
            "grade": grade, "choice": "c", "loaded": "l", "stored": "s", "overclocked": "o",
            "by_hand": {"name": "Again", "notes": "n", "bonus": {"a": "b"}}}}}),
        json!({"ItemMoved": {"item_id": "i8", "item_name": "Thing", "parent_id": "i9"}}),
        // What was in both of them is gone.
        json!({"ItemRemoved": {"item_id": "i9", "item_name": "Thing", "reason": "r"}}),
        json!({"ConditionChanged": {"now": {
            "matrix": {"i1": 1}, "vehicles": {"i4": 1}, "states": {"s": 1}, "spirits": {"s": 1}, "animal": true,
            "sustained": [{"name": "Glow", "category": "c", "drain": 1, "focus": "f", "of": "s", "hits": 1,
                "force": 1}],
            "preparations": [{"id": "p", "name": "Glow", "category": "c", "force": 1,
                "potency": 1, "trigger": "Time", "hours": 1}]}}}),
        json!({"ContactSaved": {"contact": changed, "karma": 0, "nuyen": 0, "reason": "r"}}),
        json!({"EntryRecorded": {"entry": {"date": "d", "reason": "r", "karma": 1, "nuyen": 1,
            "refund": false, "earned": true}}}),
        json!({"ReputationChanged": {"what": "StreetCred", "by": 1, "faction": "f", "reason": "r",
            "helper": "h", "spent": false}}),
        json!({"ReputationChanged": {"what": "Reputation", "by": 1, "faction": "f", "reason": "r"}}),
        json!({"StreetCredBurned": {"points": 1}}),
        json!({"WeekSaved": {"week": {"year": 2080, "week": 1, "notes": "n"}}}),
        json!({"WeekSaved": {"week": {"year": 2080, "week": 2, "notes": "n"}}}),
        json!({"WeekRemoved": {"year": 2080, "week": 2}}),
        json!({"Undone": {"position": 9999, "what": "w"}}),
    ];
    let mut details = json!(Details::default());
    for text in details.as_object_mut().unwrap().values_mut() {
        *text = json!("d");
    }
    details["thing_notes"] = json!({"q": "n"});
    let base: CharacterBase = serde_json::from_value(base).unwrap();
    let events: Vec<LedgerEvent> = serde_json::from_value(events.into()).unwrap();
    json!({
        "base": base, "events": events, "details": details,
        "chummer": {"notes": {"s": "n"}, "other": "o"},
        "plugin": {"name": "p", "data": {"a": "b"}},
        "written": "2080-01-01",
    })
}

/// None: it isn't a character any more, as a text was one of a few words.
async fn put(pool: &SqlitePool, id: &str, of: &Value) -> Option<()> {
    let base: CharacterBase = serde_json::from_value(of["base"].clone()).ok()?;
    serde_json::from_value::<Vec<LedgerEvent>>(of["events"].clone()).ok()?;
    let campaign = edition_name(base.edition);
    let (edition, name, metatype) = (&base.edition, &base.name, &base.metatype);
    let limits = Some(base.racial_limits.as_ref()?);
    create_character_db(pool, id, &campaign, edition, name, metatype, limits)
        .await
        .unwrap();
    let texts = ["notes", "tradition_name"];
    let not_there = [
        "id",
        "campaign_id",
        "name",
        "edition",
        "metatype",
        "essence_hole",
    ];
    for (key, value) in json!(base).as_object().unwrap() {
        if not_there.contains(&key.as_str()) || value.is_null() {
            continue;
        }
        let (column, value) = match value.as_str().filter(|_| texts.contains(&key.as_str())) {
            Some(text) => (key.to_string(), text.to_string()),
            None if key == "magic_tradition" => (key.to_string(), value.to_string()),
            None => (format!("{key}_json"), value.to_string()),
        };
        let sql = format!("UPDATE character_base SET {column} = ? WHERE character_id = ?");
        let done = sqlx::query(&sql).bind(value).bind(id).execute(pool).await;
        assert_eq!(done.unwrap().rows_affected(), 1);
    }
    for event in of["events"].as_array().unwrap() {
        sqlx::query(
            "INSERT INTO ledger (character_id, event_type, payload_json, occurred_at)
             VALUES (?, 'x', ?, ?)",
        )
        .bind(id)
        .bind(event.to_string())
        .bind(of["written"].as_str())
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query("INSERT INTO character_details VALUES (?, ?, ?)")
        .bind(id)
        .bind(of["details"].to_string())
        .bind(of["chummer"].to_string())
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO plugin_data VALUES (?, 'p', ?, ?)")
        .bind(id)
        .bind(of["plugin"]["name"].as_str().unwrap_or("p"))
        .bind(of["plugin"]["data"].to_string())
        .execute(pool)
        .await
        .unwrap();
    Some(())
}

/// Calls `found` with the way to each text and each key, and what the whole looks like with a mark
/// there.
fn marked(of: &Value) -> Vec<(String, Value)> {
    fn walk(whole: &Value, way: &str, name: &str, out: &mut Vec<(String, Value)>) {
        let mark = |at: &str, new: Value| {
            let mut other = whole.clone();
            *other.pointer_mut(at).unwrap() = new;
            other
        };
        match whole.pointer(way).unwrap() {
            Value::String(text) => {
                out.push((name.to_string(), mark(way, json!(format!("{text}MARK")))));
            }
            Value::Array(all) => {
                for i in 0..all.len() {
                    walk(whole, &format!("{way}/{i}"), name, out);
                }
            }
            Value::Object(all) => {
                for key in all.keys() {
                    let mut other = all.clone();
                    let value = other.remove(key).unwrap();
                    other.insert(format!("{key}MARK"), value);
                    if !way.is_empty() {
                        out.push((format!("{name}.{key}!"), mark(way, Value::Object(other))));
                    }
                    walk(
                        whole,
                        &format!("{way}/{key}"),
                        &format!("{name}.{key}"),
                        out,
                    );
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(of, "", "", &mut out);
    assert!(out.len() > 700, "{}", out.len());
    out
}

/// Which texts of a character get into an upload, tried one by one. For no option, and for each one
/// alone if `options`.
async fn what_gets_through(
    edition: Edition,
    critter: bool,
    options: bool,
    game: Option<SqlitePool>,
) -> [BTreeSet<String>; 4] {
    let mut shares = [NOTHING; 4];
    shares[1].notes = true;
    shares[2].description = true;
    shares[3].portrait = true;
    let pool = campaign().await;
    let sample = sample(&pool, edition, critter).await;
    let mut out: [BTreeSet<String>; 4] = Default::default();
    let mut tried = 0;
    for (i, (name, marked)) in marked(&sample).into_iter().enumerate() {
        // The rest is as without one.
        if critter && !name.starts_with(".base.racial_limits") {
            continue;
        }
        let id = format!("m{i}");
        if put(&pool, &id, &marked).await.is_none() {
            continue;
        }
        tried += 1;
        let most = if options { 4 } else { 1 };
        for (share, out) in shares.iter().zip(&mut out).take(most) {
            let made = make(&pool, Data::Same(game.as_ref()), &id, *share)
                .await
                .unwrap();
            let sent = serde_json::to_string(&made.upload).unwrap();
            if sent.contains("MARK") {
                out.insert(name.clone());
            }
        }
    }
    assert!(tried > 20 && (critter || tried > 700), "{tried}");
    out
}

/// Names, and what the game's own data says. What was written about them isn't here.
const SEEN: &str = "
    .base.armor.name
    .base.armor.page
    .base.armor.source
    .base.augmentations.name
    .base.augmentations.page
    .base.augmentations.source
    .base.contacts.archetype
    .base.contacts.name
    .base.gear.name
    .base.gear.page
    .base.gear.source
    .base.items.by_hand.name
    .base.items.choice
    .base.items.data.category
    .base.items.data.page
    .base.items.data.source
    .base.items.grade.name
    .base.items.name
    .base.items.overclocked
    .base.knowledge_skills.category
    .base.knowledge_skills.name
    .base.knowledge_skills.specializations.name
    .base.metatype
    .base.name
    .base.qualities.choice
    .base.qualities.name
    .base.qualities.option
    .base.qualities.page
    .base.qualities.source
    .base.racial_limits.bonus.a!
    .base.racial_limits.category
    .base.racial_limits.metatype
    .base.racial_limits.metavariant
    .base.skill_groups.name
    .base.skill_groups.skills
    .base.skills.linked_attribute
    .base.skills.name
    .base.skills.specializations.name
    .base.spells.choice
    .base.spells.damage
    .base.spells.descriptors
    .base.spells.drain
    .base.spells.duration
    .base.spells.name
    .base.spells.page
    .base.spells.range
    .base.spells.source
    .base.tradition_name
    .base.vehicles.name
    .base.vehicles.page
    .base.vehicles.source
    .base.weapons.ammo
    .base.weapons.ap
    .base.weapons.category
    .base.weapons.damage
    .base.weapons.name
    .base.weapons.page
    .base.weapons.source
    .events.ContactSaved.contact.archetype
    .events.ContactSaved.contact.name
    .events.FormChanged.form.category
    .events.FormChanged.form.choice
    .events.FormChanged.form.duration
    .events.FormChanged.form.fading
    .events.FormChanged.form.name
    .events.FormChanged.form.page
    .events.FormChanged.form.source
    .events.FormChanged.form.target
    .events.KnowledgeSkillLearned.skill.category
    .events.KnowledgeSkillLearned.skill.name
    .events.KnowledgeSkillLearned.skill.specializations.name
    .events.PowerChanged.power.choice
    .events.PowerChanged.power.name
    .events.PowerChanged.power.page
    .events.PowerChanged.power.source
    .events.QualityAdded.quality.choice
    .events.QualityAdded.quality.name
    .events.QualityAdded.quality.option
    .events.QualityAdded.quality.page
    .events.QualityAdded.quality.source
    .events.ReputationChanged.faction
    .events.SkillGroupImproved.group_name
    .events.SkillGroupImproved.members
    .events.SkillImproved.linked_attribute
    .events.SkillImproved.skill_name
    .events.SkillLearned.skill.linked_attribute
    .events.SkillLearned.skill.name
    .events.SkillLearned.skill.specializations.name
    .events.SpecializationLearned.specialization
    .events.SpellLearned.spell.choice
    .events.SpellLearned.spell.damage
    .events.SpellLearned.spell.descriptors
    .events.SpellLearned.spell.duration
    .events.SpellLearned.spell.name
    .events.SpellLearned.spell.page
    .events.SpellLearned.spell.range
    .events.SpellLearned.spell.source
";

const SEEN_WITH_NOTES: &str = "
    .base.contacts.age
    .base.contacts.gender
    .base.contacts.group_name
    .base.contacts.hobby
    .base.contacts.location
    .base.contacts.metatype
    .base.contacts.notes
    .base.contacts.payment
    .base.contacts.personal_life
    .base.contacts.relation
    .base.items.by_hand.notes
    .base.items.stored
    .base.notes
    .chummer.notes.s
    .details.game_notes
    .details.thing_notes.q
    .events.ContactSaved.contact.age
    .events.ContactSaved.contact.gender
    .events.ContactSaved.contact.group_name
    .events.ContactSaved.contact.hobby
    .events.ContactSaved.contact.location
    .events.ContactSaved.contact.metatype
    .events.ContactSaved.contact.notes
    .events.ContactSaved.contact.payment
    .events.ContactSaved.contact.personal_life
    .events.ContactSaved.contact.relation
    .events.WeekSaved.week.notes
";

const SEEN_WITH_DESCRIPTION: &str = "
    .details.age
    .details.alias
    .details.background
    .details.concept
    .details.description
    .details.eyes
    .details.group_name
    .details.group_notes
    .details.hair
    .details.height
    .details.player
    .details.sex
    .details.skin
    .details.weight
";

/// A new field that gets into uploads fails this. It may be added to the lists above if others may
/// see it.
#[test]
fn only_what_is_allowed_gets_into_an_upload() {
    // Each has sections that others don't have.
    let kinds = [
        (Edition::SR4, false, false),
        (Edition::SR5, false, true),
        (Edition::SR5, true, false),
        (Edition::SR6, false, false),
    ];
    let mut found: [BTreeSet<String>; 4] = Default::default();
    std::thread::scope(|s| {
        let work = |(edition, critter, options)| {
            s.spawn(move || {
                let runtime = tokio::runtime::Runtime::new().unwrap();
                runtime.block_on(what_gets_through(edition, critter, options, None))
            })
        };
        let all: Vec<_> = kinds.into_iter().map(work).collect();
        for some in all {
            for (out, some) in found.iter_mut().zip(some.join().unwrap()) {
                out.extend(some);
            }
        }
    });
    let set = |list: &str| {
        list.split_whitespace()
            .map(str::to_string)
            .collect::<BTreeSet<_>>()
    };
    let [nothing, notes, description, portrait] = found;
    assert_eq!(nothing, set(SEEN));
    let more =
        |found: BTreeSet<String>| found.difference(&nothing).cloned().collect::<BTreeSet<_>>();
    assert_eq!(more(notes), set(SEEN_WITH_NOTES));
    assert_eq!(more(description), set(SEEN_WITH_DESCRIPTION));
    assert_eq!(more(portrait), BTreeSet::new());
}

/// With the game's data there are pools, weapons and spirits to tell about.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn game_data_lets_nothing_else_in() {
    let set =
        |list: &str| -> BTreeSet<String> { list.split_whitespace().map(str::to_string).collect() };
    for edition in [Edition::SR5, Edition::SR6] {
        let [nothing, notes, description, portrait] =
            what_gets_through(edition, false, true, Some(game().await)).await;
        let seen = set(SEEN);
        let more = |found: &BTreeSet<String>, allowed: &BTreeSet<String>| -> Vec<String> {
            found.difference(allowed).cloned().collect()
        };
        assert_eq!(more(&nothing, &seen), Vec::<String>::new(), "{edition}");
        assert_eq!(more(&portrait, &seen), Vec::<String>::new(), "{edition}");
        let with = |list: &str| seen.union(&set(list)).cloned().collect();
        assert_eq!(more(&notes, &with(SEEN_WITH_NOTES)), Vec::<String>::new());
        let described = with(SEEN_WITH_DESCRIPTION);
        assert_eq!(more(&description, &described), Vec::<String>::new());
    }
}

/// In each edition and language, others read what the player reads.
#[tokio::test]
async fn others_read_what_the_player_reads() {
    let pool = campaign().await;
    let kinds = EDITIONS.map(|e| [(e, false), (e, true)]);
    for (edition, critter) in kinds.into_iter().flatten() {
        let pool = if critter { &campaign().await } else { &pool };
        let sample = sample(pool, edition, critter).await;
        put(pool, &format!("a{edition}"), &sample).await.unwrap();
        let id = format!("a{edition}");
        let character = get_character_db(pool, &id).await.unwrap();
        let loaded = load(pool, None, &id, character).await.unwrap();
        same_for_others(&format!("{edition} {critter}"), loaded, None).await;
    }
}

/// A new kind of event has to be in the sample, too.
#[tokio::test]
async fn the_sample_has_every_kind_of_event() {
    let sample = sample(&campaign().await, Edition::SR5, false).await;
    let events = sample["events"].as_array().unwrap();
    let kinds = events.iter().flat_map(|e| e.as_object().unwrap().keys());
    let kinds: BTreeSet<&str> = kinds.map(String::as_str).collect();
    let unknown = serde_json::from_value::<LedgerEvent>(json!({"?": {}})).unwrap_err();
    let unknown = unknown.to_string();
    let (_, all) = unknown.split_once("expected one of ").unwrap();
    let all: BTreeSet<&str> = all.split(", ").map(|k| k.trim_matches('`')).collect();
    assert_eq!(kinds, all);
}

/// The bytes that a server gets, with something private everywhere at once.
#[tokio::test]
async fn nothing_private_is_in_the_request() {
    let pool = campaign().await;
    let mut all = sample(&pool, Edition::SR5, false).await;
    all["base"]["notes"] = json!("NOTEMARK");
    all["base"]["contacts"][0]["notes"] = json!("NOTEMARK");
    all["base"]["items"][0]["stored"] = json!("NOTEMARK");
    for (key, text) in all["details"].as_object_mut().unwrap() {
        let mark = if key == "game_notes" {
            "NOTEMARK"
        } else {
            "TOLDMARK"
        };
        *text = json!(mark);
    }
    all["details"]["thing_notes"] = json!({"q": "NOTEMARK", "gone": "NEVERMARK"});
    for event in all["events"].as_array_mut().unwrap() {
        for (_, inside) in event.as_object_mut().unwrap() {
            for key in ["reason", "description", "run_id", "helper"] {
                if inside.get(key).is_some() {
                    inside[key] = json!("NEVERMARK");
                }
            }
            // Later changed or gone.
            if inside.get("item").is_some() {
                inside["item"]["by_hand"]["notes"] = json!("NEVERMARK");
            }
        }
    }
    all["chummer"]["other"] = json!("NEVERMARK");
    all["plugin"] = json!({"name": "NEVERMARK", "data": {"a": "NEVERMARK"}});
    put(&pool, "a", &all).await.unwrap();
    let pictures = [
        ("p1", "", small_png("NEVERMARK")),
        ("p2", "", small_png("NEVERMARK other")),
        ("p3", "c1", small_png("NEVERMARK other")),
    ];
    for (i, (id, contact, data)) in pictures.into_iter().enumerate() {
        sqlx::query("INSERT INTO portraits VALUES (?, 'a', ?, ?, 'image/png', ?)")
            .bind(id)
            .bind(contact)
            .bind(i as i64)
            .bind(data)
            .execute(&pool)
            .await
            .unwrap();
    }

    let about = json!({
        "id": "r1", "owner": "m1", "owner_name": "Ann", "mine": true, "name": "Name",
        "edition": "SR5", "format": 1, "shared": false, "created": 1, "updated": 1, "bytes": 1,
    });
    let picture = STANDARD.encode(include_bytes!("../pages/blank.png"));
    for i in 0..4 {
        let fake = Fake::new(&answer("200 OK", "", &about.to_string())).await;
        let folder = tempfile::tempdir().unwrap();
        let keep = Keep::at(folder.path().to_path_buf());
        let hub = Hub {
            id: "h".to_string(),
            name: "Hub".to_string(),
            address: fake.address.clone(),
            trust: fake.trust(),
            me: personafix_hub::protocol::Me {
                id: "m1".to_string(),
                name: "Ann".to_string(),
                game_master: false,
            },
        };
        keep.change(|k| k.hubs.push(hub)).unwrap();
        keep.set_key("h", Some(&Token::new().unwrap())).unwrap();
        let share = Share {
            notes: i == 1,
            description: i == 2,
            portrait: i == 3,
        };
        let game = Data::Same(None);
        let seen = look(&pool, game, None, "a", share, "en", Paper::A4)
            .await
            .unwrap();
        // Looking sends nothing.
        assert!(fake.heard().is_empty());
        let to = target(&keep, "h", &from("a"));
        upload(&keep, &pool, game, &to, &from("a"), share, &seen.print)
            .await
            .unwrap();
        let heard = String::from_utf8(fake.heard()).unwrap();
        assert_eq!(heard.contains("NOTEMARK"), i == 1);
        assert_eq!(heard.contains("TOLDMARK"), i == 2);
        assert_eq!(heard.contains(&picture), i == 3);
        assert!(!heard.contains("NEVERMARK"));
        let hidden = STANDARD.encode(b"NEVERMARK");
        assert!(!heard.contains(hidden.trim_end_matches('=')));
        // What the player has seen is what was sent.
        let (_, body) = heard.split_once("\r\n\r\n").unwrap();
        let body: Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["upload"]["content"], json!(seen.content));
        let told = |of: &Value| {
            let mut told: Vec<_> = of.as_object().unwrap().keys().cloned().collect();
            told.sort();
            told
        };
        assert_eq!(told(&body), ["revision", "shared", "upload"]);
        let own = ["content", "edition", "format", "name"];
        assert_eq!(told(&body["upload"]), own);
    }
}

/// As it was sent by the first version. It has to stay readable.
const FIRST: &str = r##"{"format":1,"edition":"SR5","document":{"title":[{"text":"#panic(\"x\") $x$ <script>alert(1)</script>"}],
"subtitle":[{"word":["","Skill"]},{"text":" "},{"name":[["skills/skills"],"Baking"]},{"codes":["damage","9P"]}],
"sections":[{"id":"other","title":[{"word":["","Gear"]}],"wide":false,"blocks":[
{"kind":"text","title":[],"text":[{"whole":3},{"number":[0.5,1]},{"grouped":12000},{"reminder":{"text":"Rope: tag: Long"}},
{"sentence":{"template":"Choose {most} characters at most","parts":{"most":[{"whole":3}]}}}]}]}]},"portrait":null}"##;

#[tokio::test]
async fn the_first_format_stays_readable() {
    let read = read(FIRST).unwrap();
    let german = in_language("de", None, Edition::SR5).await.unwrap();
    let text = json!(shared::read(&read.document, &german).unwrap()).to_string();
    for part in [
        "Fertigkeit Baking",
        "9K",
        "12.000",
        "Rope: Long",
        "höchstens 3",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    // Text is only text on the page.
    let page = json!(shown(FIRST.to_string()).await.unwrap()).to_string();
    assert!(!page.contains("<script") && page.contains("<svg"));
}

#[tokio::test]
async fn odd_characters_are_refused_with_a_reason() {
    let newer = r#"{"format": 2, "other": true}"#.to_string();
    let error = shown(newer).await.unwrap_err();
    assert_eq!(error.kind, "hub_newer");
    // A small file that would be a picture of ten gigabytes.
    let mut large = include_bytes!("../pages/blank.png").to_vec();
    large[16..24].copy_from_slice(&[0, 0, 0xC0, 0, 0, 0, 0xC0, 0]);
    for bad in [
        String::new(),
        "[]".to_string(),
        r#"{"format": 1}"#.to_string(),
        "[".repeat(1_000_000),
        snapshot(vec![], Some(&large)),
        snapshot(vec![], Some(b"<svg/>")),
        snapshot(
            vec![
                Block::Picture {
                    portrait: 0,
                    caption: vec![]
                };
                2
            ],
            None,
        ),
    ] {
        assert_eq!(shown(bad).await.unwrap_err().kind, "hub_odd");
    }
    // One that only looks like a picture costs nothing but the picture.
    let mut broken = include_bytes!("../pages/blank.png").to_vec();
    broken.truncate(40);
    let picture = Block::Picture {
        portrait: 0,
        caption: vec![],
    };
    shown(snapshot(vec![picture], Some(&broken))).await.unwrap();
}

#[test]
fn names_from_others_are_one_plain_line() {
    assert_eq!(tidy_name(" a\nb\u{202e}\u{e000} "), "a b");
    assert_eq!(tidy_name("\u{200b}"), "?");
    assert_eq!(tidy_name("a\u{ad}\u{61c}\u{fff9}\u{e0041}b"), "ab");
    assert!(is_name(&tidy_name(&"x\u{0}y ".repeat(100))));
}

fn snapshot(blocks: Vec<Block<Phrase>>, portrait: Option<&[u8]>) -> String {
    let section = personafix_core::sheets::Section {
        id: "other".to_string(),
        blocks,
        ..Default::default()
    };
    let document = Document {
        sections: vec![section],
        ..Default::default()
    };
    let portrait = portrait.map(|p| STANDARD.encode(p));
    let edition = Edition::SR5;
    json!(Snapshot {
        format: FORMAT,
        edition,
        document,
        portrait
    })
    .to_string()
}

fn plain(text: &str) -> Phrase {
    vec![personafix_core::phrase::Part::Text(text.to_string())]
}

async fn shown(content: String) -> Result<Preview, AppError> {
    show(content, None, "de", Paper::A4).await
}

/// Whatever the hub sends, there is an end to it.
#[tokio::test]
async fn the_largest_character_is_still_shown() {
    let row = |text: &str| Row {
        cells: vec![plain(text)],
        details: vec![],
        depth: 0,
    };
    let table = |rows: Vec<Row<Phrase>>| {
        Block::Table(Table {
            columns: vec![Default::default()],
            rows,
            ..Default::default()
        })
    };
    let word = "Lorem ipsum ";
    for (name, blocks) in [
        ("rows", vec![table(vec![row("a"); 4_900])]),
        (
            "text",
            vec![Block::Text {
                title: vec![],
                text: plain(&word.repeat(400_000 / 12)),
            }],
        ),
        (
            "lines",
            vec![Block::Text {
                title: vec![],
                text: plain(&"a\n".repeat(4_900)),
            }],
        ),
        (
            "boxes",
            vec![
                Block::Monitor(personafix_core::sheets::Monitor {
                    boxes: 100,
                    ..Default::default()
                });
                450
            ],
        ),
    ] {
        let made = shown(snapshot(blocks, None)).await;
        let made = json!(made.unwrap_or_else(|e| panic!("{name}: {e}")));
        // The rest is counted, but not drawn.
        let pages = made["pages"].as_array().unwrap();
        let bytes: usize = pages.iter().map(|p| p.as_str().unwrap().len()).sum();
        assert!(pages.len() <= 40 && bytes < 100 << 20, "{name}: {bytes}");
        assert!(made["count"].as_u64().unwrap() < 200, "{name}");
    }
}

/// The lengths of what is shown and what is sent.
async fn same_for_others(
    name: &str,
    mut loaded: crate::commands::sheets::Loaded,
    game: Option<&SqlitePool>,
) -> (usize, usize) {
    let all = Share {
        notes: true,
        description: true,
        portrait: true,
    };
    let known = || lang::known().unwrap();
    let made = shared::document(&loaded.subject(), all, known());
    let again = shared::document(&loaded.subject(), all, known());
    assert!(made == again && shared::is_fine(&made), "{name}");
    let mut most = 0;
    for code in ["en", "de"] {
        let edition = loaded.character.base.edition;
        loaded.language = in_language(code, game, edition).await.unwrap().into();
        let read = shared::read(&made, &loaded.language).unwrap();
        let own = personafix_core::sheets::document(&loaded.subject(), &Options::default());
        most = most.max(json!(read).to_string().len());
        assert!(read.sections.len() > 5, "{name}");
        for section in &read.sections {
            let same = own.sections.iter().find(|s| s.id == section.id).unwrap();
            if section.id == "skills" {
                // In the order of the names, which can be equal.
                let sorted = |section| {
                    let mut all: Vec<_> = json!(section).to_string().chars().collect();
                    all.sort();
                    all
                };
                assert_eq!(sorted(section), sorted(same), "{name} {code}");
            } else {
                assert_eq!(section, same, "{name} {code}");
            }
        }
    }
    (most, json!(made).to_string().len())
}

/// Every character that comes with Chummer looks the same to others as to its player.
#[tokio::test]
#[ignore = "needs game_data.db and the characters of Chummer"]
async fn real_characters_are_read_as_they_were_written() {
    let game = game().await;
    let mut most = (0, 0);
    for edition in ["SR4", "SR5"] {
        for (name, loaded) in saves(edition, &game).await {
            let sizes = same_for_others(&name, loaded, Some(&game)).await;
            most = (most.0.max(sizes.0), most.1.max(sizes.1));
        }
    }
    // The limits have room to spare.
    assert!(most.0 < 200_000 && most.1 < 1_000_000, "{most:?}");
}

/// Each of these once took minutes, or a gigabyte.
#[test]
fn what_is_made_to_take_long_is_refused_at_once() {
    let text = |text: String| {
        let text = plain(&text);
        let title = vec![];
        snapshot(vec![Block::Text { title, text }], None)
    };
    let letters = |n: usize| (0x40000..).filter_map(char::from_u32).take(n).collect();
    let id = |id: &str| text("a".to_string()).replace("\"other\"", &format!("\"{id}\""));
    // Numbers take all of the width, and the last column has room for one letter.
    let mut narrow = Table {
        columns: vec![Default::default(); 20],
        ..Default::default()
    };
    narrow.columns[..19]
        .iter_mut()
        .for_each(|c| c.number = true);
    let mut cells = vec![plain(&"w".repeat(24)); 19];
    cells.push(plain(&"a ".repeat(199_000)));
    narrow.rows.push(Row {
        cells,
        ..Default::default()
    });
    let mut long_id = narrow.clone();
    long_id.rows.clear();
    long_id.columns[0].id = letters(20_000);
    for (name, content) in [
        ("letters", text(letters(90_000))),
        ("an id", id(&letters(20_000))),
        ("a column", snapshot(vec![Block::Table(long_id)], None)),
        ("an unknown section", id("accounts")),
        ("narrow", snapshot(vec![Block::Table(narrow)], None)),
        ("no portrait", id("portrait")),
    ] {
        assert_eq!(quickly(content).unwrap_err().kind, "hub_odd", "{name}");
    }
    let drawn = |n: usize| {
        let text = letters(n);
        let title = String::new();
        let section = personafix_core::sheets::Section {
            blocks: vec![Block::Text { title, text }],
            ..Default::default()
        };
        can_be_drawn(&Document {
            sections: vec![section],
            ..Default::default()
        })
    };
    assert!(drawn(MOST_LETTERS) && !drawn(MOST_LETTERS + 1));
    // Towers of marks are cut off, and what languages need stays.
    let tower = format!("a{}", "\u{301}".repeat(100_000));
    assert_eq!(without_odd(&tower).chars().count(), 1 + MOST_MARKS);
    for word in [
        "e\u{302}\u{301}",
        "\u{e19}\u{e49}\u{e33}",
        "\u{5e9}\u{5c1}\u{5b8}\u{5bc}",
    ] {
        assert_eq!(without_odd(word), word);
    }
    quickly(text(tower)).unwrap();
}

/// Without waiting for the pages of other tests.
fn quickly(content: String) -> Result<Preview, AppError> {
    let started = std::time::Instant::now();
    let made = pages(Wanted {
        content,
        language: "de".to_string(),
        names: Names::new(),
        paper: Paper::A4,
    });
    assert!(started.elapsed().as_secs() < 10);
    made
}

#[tokio::test]
async fn a_portrait_can_be_before_an_empty_section() {
    let picture = Block::Picture {
        portrait: 0,
        caption: vec![],
    };
    let full = snapshot(vec![picture], Some(include_bytes!("../pages/blank.png")));
    let mut full: Value = serde_json::from_str(&full).unwrap();
    full["document"]["sections"][0]["id"] = json!("portrait");
    let empty = json!({"id": "other", "title": [], "blocks": []});
    let sections = full["document"]["sections"].as_array_mut().unwrap();
    sections.push(empty);
    shown(full.to_string()).await.unwrap();
}

/// What of the game data stands on sheets, and so what of custom data others can read, besides
/// names, categories and where it is from.
#[tokio::test]
#[ignore = "needs game_data.db and the characters of Chummer"]
async fn texts_of_custom_data_are_only_these() {
    const PLAIN: [&str; 5] = ["id", "name", "category", "source", "page"];
    fn mark(value: &mut Value, key: &str) {
        match value {
            Value::String(text) => {
                let words = text.contains(' ') && text.len() > 12;
                if words && !PLAIN.contains(&key) {
                    text.push_str(&format!("<<{key}>>"));
                }
            }
            Value::Array(all) => all.iter_mut().for_each(|v| mark(v, key)),
            Value::Object(all) => all.iter_mut().for_each(|(k, v)| mark(v, k)),
            _ => {}
        }
    }
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("marked.db").display().to_string();
    let all = sqlx::query("VACUUM INTO ?").bind(&path);
    all.execute(&game().await).await.unwrap();
    let marked = SqlitePool::connect(&path).await.unwrap();
    let rows = sqlx::query_as("SELECT rowid, data_json FROM catalog");
    let rows: Vec<(i64, String)> = rows.fetch_all(&marked).await.unwrap();
    let mut all = marked.begin().await.unwrap();
    for (id, text) in rows {
        let mut value: Value = serde_json::from_str(&text).unwrap();
        mark(&mut value, "");
        let set = sqlx::query("UPDATE catalog SET data_json = ? WHERE rowid = ?");
        let set = set.bind(value.to_string()).bind(id);
        set.execute(&mut *all).await.unwrap();
    }
    all.commit().await.unwrap();
    let mut seen = BTreeSet::new();
    for edition in ["SR4", "SR5"] {
        for (_, loaded) in saves(edition, &marked).await {
            let made = shared::document(&loaded.subject(), NOTHING, lang::known().unwrap());
            let text = json!(made).to_string();
            let after = text.split("<<").skip(1).map(|t| t.split_once(">>"));
            seen.extend(after.map(|t| t.unwrap().0.to_string()));
        }
    }
    let seen: Vec<_> = seen.iter().map(String::as_str).collect();
    assert_eq!(seen, IN_CUSTOM_DATA);
}

/// Of mentors, traditions, critters and bonuses.
const IN_CUSTOM_DATA: [&str; 11] = [
    "advantage",
    "condition",
    "disadvantage",
    "drain",
    "movement",
    "spirit",
    "spiritcombat",
    "spiritdetection",
    "spirithealth",
    "spiritillusion",
    "spiritmanipulation",
];
