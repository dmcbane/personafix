//! What qualities do, and what everything a character has does in play that isn't a number on its
//! sheet: dice for some tests, Edge, and states such as being ill.

pub mod data;
pub mod pace;
pub mod play;
pub mod statuses;

use serde_json::{Value, json};

use super::{
    sr6_arts, sr6_fighting,
    sr6_gear::data::rules_of,
    sr6_magic::{foci, powers},
};
use crate::model::said::{self, Said, k, word};
use crate::model::{character::CharacterBase, items::OwnedItem, qualities::Quality};
use crate::say;

const QUALITY: &str = "qualities/qualities";
const WEAPON: &str = "weapons/weapons";

/// A quality as an item that does something. Its `effects` are for making the character; what they
/// are for items is called `bonuses`.
fn as_item(base: &CharacterBase, quality: &Quality, data: &Value) -> OwnedItem {
    let mut own = json!({});
    for (to, from) in [
        ("effects", "bonuses"),
        ("play", "play"),
        ("rules", "rules"),
        ("effectInProse", "effectInProse"),
    ] {
        if let Some(value) = data.get(from) {
            own[to] = value.clone();
        }
    }
    if sr6_arts::is_covered(quality) {
        own["effectInProse"] = Value::Null;
    }
    own["source"] = json!(quality.source);
    own["page"] = json!(quality.page);
    own["option"] = json!(quality.option);
    own["nuyenKarma"] = json!(base.purchases.nuyen_points);
    OwnedItem {
        id: quality.id.clone(),
        kind: QUALITY.to_string(),
        name: quality.label(),
        rating: quality.level.into(),
        choice: quality.choice.clone(),
        data: own,
        ..Default::default()
    }
}

fn known(base: &CharacterBase) -> impl Iterator<Item = (&Quality, &Value)> {
    let all = base.qualities.iter();
    all.filter_map(|q| Some((q, q.data.as_ref()?)))
}

/// What does something without being among the belongings: powers, qualities and techniques.
pub fn extras(base: &CharacterBase) -> Vec<OwnedItem> {
    let mut out = powers::as_items(base);
    out.extend(known(base).map(|(q, data)| as_item(base, q, data)));
    out.extend(sr6_arts::as_items(base));
    out.extend(sr6_fighting::techniques(&base.items));
    out
}

/// Weapons that are part of the body: a quality's `weapon` has the fields of one from the shop.
pub fn weapons(base: &CharacterBase) -> Vec<OwnedItem> {
    let natural = known(base).filter_map(|(q, data)| {
        let data = data.get("weapon")?;
        Some(OwnedItem {
            kind: WEAPON.to_string(),
            name: data["name"].as_str().unwrap_or(&q.name).to_string(),
            data: data.clone(),
            ..as_item(base, q, data)
        })
    });
    natural.collect()
}

/// Says what isn't applied, and where to read about it. None: everything is.
pub fn note(item: &OwnedItem) -> Option<Said> {
    let what = left_out(item)?;
    let name = said::name(&item.kind, &item.name);
    Some(say!("{name}: {what}", name, what))
}

/// The same without the name of the item.
pub fn left_out(item: &OwnedItem) -> Option<Said> {
    // What can't be read is reported where it is used.
    let rules = rules_of(&item.data, &item.name).ok()?;
    let of = |field: &str| item.data[field].as_str().unwrap_or_default();
    let source = match of("source") {
        "" => word(k("the book")),
        source => said::name("", source),
    };
    let page = of("page");
    Some(if item.kind == QUALITY && data::kind_missing(item) {
        say!(
            "it isn't saved which kind it is, see {source} p. {page}",
            source,
            page
        )
    } else if rules.partly {
        say!("only partly applied, see {source} p. {page}", source, page)
    } else if item.data["effectInProse"] == true
        && (!rules.plain || foci::is_told(item))
        && ["effects", "play", "cast"]
            .iter()
            .all(|f| item.data.get(f).is_none())
    {
        say!("not applied, see {source} p. {page}", source, page)
    } else {
        return None;
    })
}

/// Choices that are missing, and qualities that are there too often. Those of the metatype aren't
/// the player's to choose.
pub fn picks(qualities: &[Quality]) -> Vec<Said> {
    let mut out = vec![];
    for (i, q) in qualities.iter().enumerate().filter(|(_, q)| !q.free) {
        let data = q.data.as_ref().unwrap_or(&Value::Null);
        // What can't be read is reported with what the quality does.
        let rules = rules_of(data, &q.name).unwrap_or_default();
        if let Some(pick) = rules.pick {
            let listed = pick.open || pick.options.is_empty() || pick.options.contains(&q.choice);
            if q.choice.is_empty() || !listed {
                out.push(say!(
                    "{name}: choose what it is for",
                    name = said::name("qualities/qualities", &q.name)
                ));
            }
        }
        let before = qualities[..i].iter().filter(|o| o.name == q.name).count();
        if rules.times.is_some_and(|most| before == most) {
            let most = rules.times.unwrap_or_default();
            out.push(say!(
                "{name} can be taken {most} time(s) at most",
                name = said::name("qualities/qualities", &q.name),
                most
            ));
        }
    }
    out
}

/// For something that is part of a weapon, or loaded in it: what to remember when it is used.
pub fn weapon_notes(item: &OwnedItem) -> Result<Vec<Said>, Said> {
    let lines = data::play(item)?.lines.into_iter();
    let mut out: Vec<Said> = lines
        .map(|l| {
            say!(
                "{name}: {text}",
                name = said::name(&item.kind, &item.name),
                text = &l.text
            )
        })
        .collect();
    out.extend(note(item));
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::engine::sr6_learning;
    use crate::engine::{pools::SkillFacts, sheet::tests::base, sr6, sr6_gear::bonuses::Bonuses};
    use crate::ledger::{events::LedgerEvent, projection::project};
    use crate::model::{character::CharacterDraft, skills::KnowledgeSkill};
    use crate::model::{character::ComputedCharacter, edition::Edition};
    use crate::rules::sr6_creation::tests::blank;
    use crate::rules::{sr6::SR6Rules, traits::CharacterRules};

    pub fn quality(name: &str, level: u8, choice: &str, data: Value) -> Quality {
        Quality {
            id: name.to_lowercase(),
            name: name.to_string(),
            level,
            choice: choice.to_string(),
            source: "XX".to_string(),
            page: "9".to_string(),
            data: Some(data),
            ..Default::default()
        }
    }

    pub fn show(qualities: Vec<Quality>, items: Vec<OwnedItem>) -> ComputedCharacter {
        let mut base = base(Edition::SR6);
        base.attributes.essence = 600;
        (base.qualities, base.items) = (qualities, items);
        let mut c = SR6Rules.apply_improvements(&base, &[]);
        let skill = |name: &str, attribute: &str| SkillFacts {
            name: name.to_string(),
            attribute: attribute.to_string(),
            defaults: true,
            ..Default::default()
        };
        let skills = [
            skill("Juggling", "AGI"),
            skill("Close Combat", "AGI"),
            skill("Chatter", "CHA"),
        ];
        c.pools = sr6::pools(&c, &skills);
        sr6::arm(&mut c);
        c
    }

    #[test]
    fn a_quality_changes_numbers_like_an_item() {
        let plain = show(vec![], vec![]);
        let scales = quality(
            "Scales",
            2,
            "",
            json!({"effectInProse": true, "bonuses": [
            {"perRating": true, "defenseRating": 3, "attributes": {"strength": 1}, "stunBoxes": -1}]}),
        );
        let now = show(vec![scales], vec![]);
        assert_eq!(now.unapplied, plain.unapplied);
        let rating = |c: &ComputedCharacter| c.sr6.as_ref().unwrap().defense_rating;
        assert_eq!(rating(&now), rating(&plain) + 6);
        assert_eq!(
            now.computed_attributes.strength,
            plain.computed_attributes.strength + 2
        );
        assert_eq!(now.stun_condition_monitor, plain.stun_condition_monitor - 2);
    }

    #[test]
    fn what_is_not_applied_is_said_with_its_page() {
        let unapplied = |data| show(vec![quality("Hum", 0, "", data)], vec![]).unapplied;
        let before = show(vec![], vec![]).unapplied.len();
        assert_eq!(
            unapplied(json!({"effectInProse": true}))[before..],
            ["Hum: not applied, see XX p. 9"]
        );
        for known in [
            json!({"rules": {"plain": true}}),
            json!({"play": {}}),
            json!({"bonuses": []}),
        ] {
            let mut data = json!({"effectInProse": true});
            data.as_object_mut()
                .unwrap()
                .extend(known.as_object().unwrap().clone());
            assert_eq!(unapplied(data).len(), before);
        }
        let half = json!({"play": {}, "rules": {"partly": true}});
        assert_eq!(
            unapplied(half)[before..],
            ["Hum: only partly applied, see XX p. 9"]
        );
        assert_eq!(
            unapplied(json!({"bonuses": [{"zeal": 1}]})).len(),
            before + 1
        );
    }

    #[test]
    fn a_quality_says_what_has_to_be_picked_and_how_often() {
        let friend = |choice: &str| {
            let rules = json!({"pick": {"what": "colour", "options": ["Red", "Blue"]}, "times": 1});
            quality("Friend", 0, choice, json!({"rules": rules}))
        };
        assert!(picks(&[friend("Red")]).is_empty());
        assert_eq!(picks(&[friend("")]), ["Friend: choose what it is for"]);
        assert_eq!(picks(&[friend("Green")]).len(), 1);
        assert_eq!(
            picks(&[friend("Red"), friend("Blue")]),
            ["Friend can be taken 1 time(s) at most"]
        );
        let mut given = friend("");
        given.free = true;
        assert!(picks(&[given]).is_empty());
    }

    #[test]
    fn natural_weapons_are_used_like_others() {
        let claws = json!({"weapon": {"name": "Pincers", "damageValue": "Rating + 1", "damageType": "P",
            "attackRatings": [4, null, null, null, null],
            "rules": {"skill": "Close Combat", "specialization": "Unarmed Combat", "attackAttribute": "strength"}}});
        let now = show(vec![quality("Crab", 2, "", claws)], vec![]);
        let weapons = &now.sr6.as_ref().unwrap().weapons;
        let own = weapons.iter().find(|w| w.name == "Pincers").unwrap();
        assert_eq!(own.damage, "3P");
        let strength = i32::from(now.computed_attributes.strength);
        assert_eq!(own.attack_ratings[0], Some(4 + strength));
        assert_eq!(own.pool, weapons[0].pool);
    }

    #[test]
    fn a_part_of_the_body_can_hit_with_two_attributes() {
        let weapon = json!({"name": "Ear", "attackRatings": [1, null, null, null, null],
            "damageValue": "Rating * 2", "damageType": "S",
            "rules": {"skill": "Juggling", "attackAttribute": "strength+agility", "mounts": []}});
        let c = show(
            vec![quality("Ears", 3, "", json!({"weapon": weapon}))],
            vec![],
        );
        let weapons = &c.sr6.as_ref().unwrap().weapons;
        let ear = weapons.iter().find(|w| w.name == "Ear").unwrap();
        let a = &c.computed_attributes;
        assert_eq!(
            ear.attack_ratings[0],
            Some(1 + i32::from(a.strength + a.agility))
        );
        assert_eq!(ear.damage, "6S");
    }

    #[test]
    fn essence_costs_can_double_and_later_ones_be_free() {
        let ware = |hundredths: i32| OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: json!({"ess": f64::from(hundredths) / 100.0}),
            ..Default::default()
        };
        let left = |data: Value, level, hundredths| {
            let c = show(
                vec![quality("Hum", level, "", data)],
                vec![ware(hundredths)],
            );
            c.computed_attributes.essence
        };
        let touchy = json!({"effects": {"essenceTimes": 2}});
        assert_eq!(left(touchy, 0, 110), 380);
        let room = json!({"effects": {"essenceFree": 20, "essenceAtMost": 400}});
        // Nothing comes back, but the next things take nothing.
        assert_eq!(left(room.clone(), 2, 150), 450);
        assert_eq!(left(room.clone(), 2, 220), 400);
        assert_eq!(left(room, 2, 300), 340);
    }

    #[test]
    fn a_small_body_has_a_small_monitor() {
        let c = show(
            vec![quality(
                "Hum",
                0,
                "",
                json!({"effects": {"smallMonitor": true}}),
            )],
            vec![],
        );
        let body = c.computed_attributes.body;
        assert_eq!(c.physical_condition_monitor, 6 + body / 2);
    }

    #[test]
    fn qualities_move_the_highest_ratings() {
        let limits = |data: Value, level| {
            let base = show(vec![], vec![]).base;
            let limits =
                base.racial_limits
                    .unwrap_or_else(|| crate::model::attributes::RacialLimits {
                        most_initiative: None,
                        body: (1, 6),
                        ..crate::rules::sr5::SR5Rules
                            .racial_limits(&base.metatype)
                            .unwrap()
                    });
            let traits = sr6::Traits::of(&[quality("Hum", level, "", data)]);
            traits.attribute_range(&limits, "body")
        };
        assert_eq!(
            limits(json!({"effects": {"maxima": {"body": 1}}}), 2),
            (1, 8)
        );
        assert_eq!(
            limits(json!({"effects": {"maxima": {"body": -1}}}), 9),
            (1, 2)
        );
    }

    #[test]
    fn languages_can_be_cheap_and_friends_distant() {
        let of = |data: Value| sr6::Traits::of(&[quality("Hum", 0, "", data)]);
        assert_eq!(of(json!({})).languages(), ((3, 2), 3));
        let easy = of(json!({"effects": {"languageKarma": [4, 1], "languageLevels": 5}}));
        assert_eq!(easy.languages(), ((4, 1), 5));
        assert_eq!(easy.loyalty_maximum(), None);
        assert_eq!(
            of(json!({"effects": {"loyaltyMaximum": 2}})).loyalty_maximum(),
            Some(2)
        );
    }

    #[test]
    fn a_kind_that_was_never_saved_is_told() {
        let data =
            json!({"play": {"states": [{"label": "sneezing", "option": "mild", "dice": -1}]}});
        let mut q = quality("Flowers", 0, "Dust", data);
        let told = |q: &Quality| show(vec![q.clone()], vec![]).unapplied.join(" ");
        assert!(told(&q).contains("which kind it is"), "{}", told(&q));
        // One for which there is nothing to say.
        q.option = "Common, Bad".to_string();
        assert!(!told(&q).contains("which kind it is"), "{}", told(&q));
    }

    fn draft(data: Value) -> CharacterDraft {
        let mut draft = blank();
        draft.qualities = vec![quality("Hum", 0, "", data)];
        draft
    }

    #[test]
    fn some_pay_more_for_clothes_or_a_home() {
        let buyer = |data: Value| draft(data).price_modifiers().buyer;
        let usual = buyer(json!({}));
        assert_eq!((usual.armor, usual.lifestyle), (0, 0));
        let spiny = buyer(json!({"bonuses": [{"armorPercent": 30}, {"lifestylePercent": 15}]}));
        assert_eq!((spiny.armor, spiny.lifestyle), (30, 15));
    }

    #[test]
    fn friends_and_languages_in_play_follow_the_qualities() {
        let data = json!({"effects":
            {"loyaltyMaximum": 2, "languageKarma": [4, 1], "languageLevels": 5}});
        let base = draft(data).as_base();
        let earned = LedgerEvent::KarmaReceived {
            amount: 50,
            reason: String::new(),
            run_id: None,
        };
        let mut c = project(&base, &[earned], &SR6Rules);
        c.learning = sr6_learning::of(&c, &[], false);
        let friend = |loyalty| LedgerEvent::ContactAdded {
            contact_id: "x".to_string(),
            name: "Moss".to_string(),
            connection: 1,
            loyalty,
        };
        let check = |event: &LedgerEvent| sr6_learning::check(&c, event);
        assert_eq!(check(&friend(2)), Ok(()));
        assert!(check(&friend(3)).is_err());
        let learn = |category: &str, karma_cost| LedgerEvent::KnowledgeSkillLearned {
            skill: Box::new(KnowledgeSkill {
                name: "Moss".to_string(),
                rating: 1,
                category: category.to_string(),
                ..Default::default()
            }),
            karma_cost,
        };
        assert_eq!(check(&learn(sr6::LANGUAGE, 4)), Ok(()));
        assert!(check(&learn(sr6::LANGUAGE, 3)).is_err());
        assert_eq!(check(&learn("Knowledge", 3)), Ok(()));
    }

    #[test]
    fn room_for_implants_gives_nothing_back() {
        let mut base = draft(json!({})).as_base();
        base.items = vec![OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: json!({"ess": 3}),
            ..Default::default()
        }];
        let essence = |events: &[LedgerEvent]| {
            project(&base, events, &SR6Rules)
                .computed_attributes
                .essence
        };
        let before = essence(&[]);
        let data = json!({"effects": {"essenceFree": 50, "essenceAtMost": 400}});
        let room = LedgerEvent::QualityAdded {
            quality_id: "room".to_string(),
            quality_name: "Room".to_string(),
            karma_cost: 0,
            quality: Some(Box::new(quality("Room", 1, "", data))),
        };
        assert_eq!(essence(std::slice::from_ref(&room)), before);
        let bought = LedgerEvent::ItemAcquired {
            item: Box::new(OwnedItem {
                id: "ear".to_string(),
                name: "Ear".to_string(),
                kind: "cyberware/cyberwares".to_string(),
                data: json!({"ess": 0.7}),
                ..Default::default()
            }),
            parent_id: None,
            nuyen: 0,
            karma: 0,
        };
        assert_eq!(essence(&[room, bought]), before - 20);
    }

    #[test]
    fn some_qualities_can_be_had_a_few_times_and_ask_for_something() {
        let rules = |rules: Value| json!({"rules": rules});
        let twice = rules(json!({"times": 2}));
        let own = |n: usize, data: &Value| vec![quality("Hum", 0, "", data.clone()); n];
        assert_eq!(picks(&own(2, &twice)).len(), 0);
        assert_eq!(picks(&own(4, &twice)).len(), 1);
        let asks = rules(json!({"pick": {"what": "food", "options": ["Worms"]}}));
        assert_eq!(picks(&own(1, &asks)).len(), 1);
        for (choice, wrong) in [("Worms", 0), ("Bricks", 1)] {
            assert_eq!(
                picks(&[quality("Hum", 0, choice, asks.clone())]).len(),
                wrong
            );
        }
    }

    /// One that lives on the Essence of others starts with a point.
    #[test]
    fn room_for_implants_adds_no_essence_to_the_infected() {
        let mut base = draft(json!({})).as_base();
        let rot = json!({"id": "rot", "arts": {"infection": {"strain": "I", "mostEssence": 2}}});
        let room = quality(
            "Room",
            1,
            "",
            json!({"effects": {"essenceFree": 50, "essenceAtMost": 400}}),
        );
        base.qualities = vec![quality("Rot", 0, "", rot)];
        let essence = |base: &CharacterBase, events: &[LedgerEvent]| {
            project(base, events, &SR6Rules).computed_attributes.essence
        };
        assert_eq!(essence(&base, &[]), 100);
        let drained = LedgerEvent::EssenceDrained {
            now: 500,
            reason: String::new(),
        };
        let gained = LedgerEvent::QualityAdded {
            quality_id: "room".to_string(),
            quality_name: "Room".to_string(),
            karma_cost: 0,
            quality: Some(Box::new(room.clone())),
        };
        assert_eq!(essence(&base, std::slice::from_ref(&gained)), 100);
        assert_eq!(essence(&base, &[gained, drained.clone()]), 500);
        base.qualities.push(room);
        assert_eq!(essence(&base, &[]), 100);
        assert_eq!(essence(&base, &[drained]), 500);
    }

    /// p. 38
    #[test]
    fn losing_or_changing_a_quality_gives_no_essence_back() {
        let mut base = draft(json!({})).as_base();
        base.items = vec![OwnedItem {
            kind: "cyberware/cyberwares".to_string(),
            data: json!({"ess": 1}),
            ..Default::default()
        }];
        base.qualities = vec![quality(
            "Touchy",
            0,
            "",
            json!({"id": "touchy", "effects": {"essenceTimes": 2}}),
        )];
        let essence = |events: &[LedgerEvent]| {
            project(&base, events, &SR6Rules)
                .computed_attributes
                .essence
        };
        let before = essence(&[]);
        let removed = LedgerEvent::QualityRemoved {
            quality_id: "touchy".to_string(),
            quality_name: "Touchy".to_string(),
            karma_cost: 0,
        };
        assert_eq!(essence(&[removed]), before);
        let step = |data: Value| LedgerEvent::PathStepped {
            step: Box::new(
                serde_json::from_value(json!({
                "name": "Step", "data": {"step": data}, "karma": 0, "nuyen": 0}))
                .unwrap(),
            ),
        };
        assert_eq!(essence(&[step(json!({"drops": ["touchy"]}))]), before);
    }

    /// The book prints the limits of a species with its own traits counted in.
    #[test]
    fn a_species_has_its_traits_in_its_limits_already() {
        let mut extra = quality("Arms", 2, "", json!({"effects": {"maxima": {"body": 1}}}));
        let limits = draft(json!({})).racial_limits.unwrap();
        let most = |q: &Quality| {
            let traits = sr6::Traits::of(std::slice::from_ref(q));
            traits.attribute_range(&limits, "body").1
        };
        let bought = most(&extra);
        extra.id = "granted:metatype:0".to_string();
        assert_eq!(most(&extra), i32::from(limits.body.1));
        assert!(bought > most(&extra));
    }

    /// Whoever lives somewhere has what is said about it, but no numbers of it.
    #[test]
    fn a_home_says_what_it_does() {
        let part = |name: &str, rating: i32, data: Value| OwnedItem {
            kind: "lifestyles/qualities".to_string(),
            name: name.to_string(),
            rating,
            data,
            ..Default::default()
        };
        let pond = json!({"effectInProse": true, "effects": {"armor": 3}, "play": {"lines": [
            {"at": ["Healing"], "text": "At home: calm", "levels": [1]},
            {"at": ["Healing"], "text": "At home: very calm", "levels": [2]},
        ]}});
        let quiet = json!({"effectInProse": true, "source": "XX", "page": "9"});
        let home = OwnedItem {
            id: "home".to_string(),
            kind: "lifestyles/lifestyles".to_string(),
            name: "Loft".to_string(),
            quantity: 1.0,
            equipped: true,
            children: vec![part("Pond", 2, pond), part("Hum", 0, quiet)],
            ..Default::default()
        };
        let items = [home];
        let bonuses = Bonuses::of(&items);
        assert_eq!(bonuses.defense_rating(), 0);
        assert_eq!(bonuses.notes, ["Hum: not applied, see XX p. 9"]);
        let mut notes = vec![];
        let play = play::of(&bonuses, &Default::default(), 3, &mut notes);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(play.reminders.len(), 1);
        assert_eq!(play.reminders[0].text, "At home: very calm");
    }
}
