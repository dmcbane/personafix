//! What a character may take in the shop or learn, by the rules of the game data. All entries here
//! are invented.

mod house;

use house::build;
use personafix_core::engine::may_take::{self, reasons};
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    build::BuildMethod, character::CharacterDraft, edition::Edition, items::OwnedItem,
    magic::Spell, qualities::Quality, rule_table::Rule,
};
use serde_json::{Value, json};

const WARE: &str = "cyberware/cyberwares";

fn quality(name: &str) -> Quality {
    Quality {
        name: name.to_string(),
        ..Default::default()
    }
}

fn why(d: &CharacterDraft, kind: &str, data: Value, holder: Option<&str>) -> Vec<String> {
    let all = reasons(d, kind, &data, holder, true);
    all.blocked.into_iter().map(Into::into).collect()
}

fn new(edition: Edition) -> CharacterDraft {
    house::runner(edition, BuildMethod::Karma)
}

fn owned(kind: &str, name: &str, data: Value) -> OwnedItem {
    OwnedItem {
        id: name.to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        data,
        ..Default::default()
    }
}

#[test]
fn every_kind_is_refused_without_what_it_needs() {
    let needs = json!({"name": "X", "required": {"oneof": {"quality": "Gift"}}});
    for kind in [
        WARE,
        "bioware/biowares",
        "gear/gears",
        "spells/spells",
        "powers/powers",
        "powers/enhancements",
        "metamagic/metamagics",
        "metamagic/arts",
        "echoes/echoes",
        "complexforms/complexforms",
        "mentors/mentors",
        "traditions/traditions",
        "programs/programs",
        "critterpowers/powers",
        "qualities/qualities",
    ] {
        let mut d = new(Edition::SR5);
        assert_eq!(why(&d, kind, needs.clone(), None), ["Needs Gift"], "{kind}");
        d.qualities.push(quality("Gift"));
        assert!(why(&d, kind, needs.clone(), None).is_empty(), "{kind}");
    }
}

#[test]
fn the_table_can_let_it_pass() {
    let mut d = new(Edition::SR5);
    build(&mut d).insert(Rule::IgnoreRequirements, 1);
    let needs = json!({"name": "X", "required": {"oneof": {"quality": "Gift"}}});
    assert!(why(&d, "spells/spells", needs, None).is_empty());
}

#[test]
fn ware_is_taken_once_in_sr5_only() {
    for (edition, limit, times) in [
        (Edition::SR4, None, 9),
        (Edition::SR5, None, 1),
        (Edition::SR5, Some("False"), 9),
        (Edition::SR5, Some("{arm}"), 2),
        (Edition::SR5, Some("{skull}"), 1),
    ] {
        let mut data = json!({"name": "Plate"});
        if let Some(limit) = limit {
            data["limit"] = limit.into();
        }
        let mut d = new(edition);
        for n in 0..times {
            assert!(
                why(&d, WARE, data.clone(), None).is_empty(),
                "{edition} {limit:?} {n}"
            );
            d.items.push(owned(WARE, "Plate", data.clone()));
        }
        let more = why(&d, WARE, data.clone(), None).is_empty();
        assert_eq!(more, times == 9, "{edition} {limit:?}");
    }
}

/// Each arm has its own; what plugs into a joint isn't counted.
#[test]
fn parts_count_in_their_own_limb() {
    let part = json!({"name": "Grip"});
    let mut d = new(Edition::SR5);
    for side in ["Left", "Right"] {
        d.items.push(owned(WARE, side, json!({"limbslot": "arm"})));
    }
    d.items[0].children = vec![owned(WARE, "Grip", part.clone())];
    assert!(why(&d, WARE, part.clone(), Some("Right")).is_empty());
    assert_eq!(why(&d, WARE, part.clone(), Some("Left")), ["Already taken"]);
    // A condition finds it wherever it is.
    let hates = json!({"name": "X", "forbidden": {"oneof": {"cyberware": "Grip"}}});
    assert_eq!(
        why(&d, "bioware/biowares", hates, None),
        ["Not allowed with Grip"]
    );
    d.items[0].children[0].data["modularmount"] = "wrist".into();
    assert!(why(&d, WARE, part, Some("Left")).is_empty());
}

#[test]
fn echoes_have_their_limit() {
    let data = json!({"name": "Hum", "limit": "2"});
    let mut d = new(Edition::SR5);
    d.items = vec![owned("echoes/echoes", "Hum", data.clone())];
    assert!(why(&d, "echoes/echoes", data.clone(), None).is_empty());
    d.items.push(owned("echoes/echoes", "Hum", data.clone()));
    let most = why(&d, "echoes/echoes", data, None);
    assert_eq!(most, ["Can be taken 2 times at most"]);
}

#[test]
fn spells_martial_arts_and_gear_are_known() {
    let mut d = new(Edition::SR5);
    let needs = |what: Value| json!({"name": "X", "required": {"allof": what}});
    let school = needs(json!({"spellcategory": {"name": "Combat", "count": "2"}}));
    let art = needs(json!({"martialart": "Drunk Fist"}));
    let tool = needs(json!({"gear": {"$text": "Kit", "@minrating": "3"}}));
    let kind = "traditions/traditions";
    for data in [&school, &art, &tool] {
        assert_eq!(why(&d, kind, data.clone(), None).len(), 1, "{data}");
    }
    let words = why(&d, kind, school.clone(), None);
    assert_eq!(words, ["Needs spells of the kind Combat: 2"]);
    for n in ["A", "B"] {
        let data = json!({"name": n, "category": "Combat"});
        d.spells.push(Spell::new(n.to_string(), data).unwrap());
    }
    d.items
        .push(owned("martialarts/martialarts", "Drunk Fist", json!({})));
    let mut kit = owned("gear/gears", "Kit", json!({}));
    kit.rating = 3;
    d.items.push(kit);
    for data in [school, art, tool] {
        assert!(why(&d, kind, data.clone(), None).is_empty(), "{data}");
    }
}

/// The core rulebook teaches its own without arts (p. 325-326), whatever later books add.
#[test]
fn metamagics_of_the_core_book_need_no_art() {
    let d = new(Edition::SR5);
    let of = |book: &str| {
        let data = json!({"name": "X", "source": book, "required": {"allof": {"art": "Calm"}}});
        why(&d, "metamagic/metamagics", data, None)
    };
    assert!(of("SR5").is_empty());
    assert_eq!(of("SG"), ["Needs Calm"]);
}

/// What the holder has to be is checked where parts are listed.
#[test]
fn what_it_goes_in_is_not_reported_as_unknown() {
    let data = json!({"name": "X", "required": {"parentdetails": {"name": "Arm"}}});
    let found = reasons(&new(Edition::SR5), WARE, &data, None, true);
    assert!(
        found.blocked.is_empty() && found.unknown.is_empty(),
        "{found:?}"
    );
}

#[test]
fn only_something_new_is_checked_in_play() {
    let data = json!({"name": "Leap", "limit": "1", "points": "0.5",
        "required": {"oneof": {"quality": "Gift"}}});
    let mut d = new(Edition::SR5);
    let change = |id: &str, granted: bool| -> LedgerEvent {
        serde_json::from_value(json!({"PowerChanged": {"power": {
            "id": id, "name": "Leap", "cost": 50, "levels": true, "source": "", "page": "",
            "granted": granted, "data": data,
        }}}))
        .unwrap()
    };
    let first = change("p1", false);
    assert!(may_take::check(&d.as_base(), &first).is_err());
    // What something else brings isn't the player's choice.
    assert_eq!(may_take::check(&d.as_base(), &change("p1", true)), Ok(()));
    d.qualities.push(quality("Gift"));
    assert_eq!(may_take::check(&d.as_base(), &first), Ok(()));
    let LedgerEvent::PowerChanged { power } = first.clone() else {
        unreachable!()
    };
    d.adept_powers.push(*power);
    // Another level of the same.
    assert_eq!(may_take::check(&d.as_base(), &first), Ok(()));
    assert!(may_take::check(&d.as_base(), &change("p2", false)).is_err());
}
