//! Worked examples for technomancers. The numbers come from the rules and Chummer's code (its line
//! is named where it decides), not from what this program answers.

use personafix_core::engine::{
    learning, magic, pools,
    requirements::{Facts, check},
    resonance::{self, Persona},
};
use personafix_core::ledger::{events::LedgerEvent, projection::project};
use personafix_core::model::{character::ComputedCharacter, edition::Edition, magic::GradeStep};
use personafix_core::rules::{sr4::SR4Rules, sr5::SR5Rules, traits::CharacterRules};
use serde_json::{Value, json};

/// Resonance 6, Willpower 5, Logic 4, Intuition 3 and Charisma 2, with `more` on top.
fn character(edition: Edition, more: Value) -> ComputedCharacter {
    let mut all = json!({
        "id": "", "campaign_id": "", "name": "", "edition": edition, "metatype": "Human",
        "magic_tradition": "Technomancer",
        "attributes": {
            "body": 3, "agility": 3, "reaction": 3, "strength": 3, "willpower": 5, "logic": 4,
            "intuition": 3, "charisma": 2, "edge": 3, "essence": 600, "magic": null,
            "resonance": 6,
        },
        "skills": [], "skill_groups": [], "qualities": [], "augmentations": [], "spells": [],
        "adept_powers": [], "complex_forms": [], "contacts": [], "weapons": [], "armor": [],
        "gear": [], "vehicles": [], "priority_selection": null,
    });
    for (key, value) in more.as_object().unwrap() {
        all[key] = value.clone();
    }
    let base = serde_json::from_value(all).unwrap();
    filled(match edition {
        Edition::SR4 => SR4Rules.apply_improvements(&base, &[]),
        _ => SR5Rules.apply_improvements(&base, &[]),
    })
}

fn filled(mut c: ComputedCharacter) -> ComputedCharacter {
    c.pools = pools::of(&c, &[]);
    c.resonance = resonance::of(&c);
    c
}

fn play(c: &ComputedCharacter, events: Value) -> ComputedCharacter {
    let events: Vec<LedgerEvent> = serde_json::from_value(events).unwrap();
    filled(match c.base.edition {
        Edition::SR4 => project(&c.base, &events, &SR4Rules),
        _ => project(&c.base, &events, &SR5Rules),
    })
}

fn skill(name: &str, rating: u8, attribute: &str) -> Value {
    json!({"id": name, "name": name, "rating": rating, "linked_attribute": attribute,
        "group": null, "improvements": [], "specializations": []})
}

fn form(name: &str, more: Value) -> Value {
    let mut form = json!({"id": name, "name": name, "target": "", "duration": "", "fading": "L-2",
        "source": "", "page": ""});
    for (key, value) in more.as_object().unwrap() {
        form[key] = value.clone();
    }
    form
}

fn item(kind: &str, name: &str, rating: i32, data: Value) -> Value {
    json!({"id": name, "kind": kind, "name": name, "rating": rating, "quantity": 1, "data": data,
        "equipped": true})
}

fn quality(name: &str, bonus: Value) -> Value {
    json!({"id": name, "name": name, "quality_type": "Positive", "cost": 5, "source": "",
        "page": "", "improvements": [], "incompatible_with": [], "data": {"bonus": bonus}})
}

fn ware(name: &str, kind: &str, essence: i32) -> Value {
    json!({"id": name, "name": name, "augmentation_type": kind, "grade": "Standard",
        "essence_cost": essence, "rating": null, "improvements": [], "source": "", "page": "",
        "availability": "", "cost": 0})
}

fn part(persona: &Persona, name: &str) -> i32 {
    let mut all = persona.attributes.iter();
    all.find(|a| a.name == name).unwrap().value
}

fn initiatives(persona: &Persona) -> Vec<(i32, i32)> {
    let all = persona.initiatives.iter();
    all.map(|i| (i.score, i.dice)).collect()
}

fn messages(c: &ComputedCharacter, new: bool) -> Vec<String> {
    let all = resonance::problems(c, new).into_iter();
    all.map(|p| p.1).collect()
}

#[test]
fn the_stream_decides_what_resists_fading() {
    let fading = |c: &ComputedCharacter| {
        let mut all = c.pools.tests.iter();
        all.find(|t| t.name == "Fading").map(|t| t.value)
    };
    for edition in [Edition::SR4, Edition::SR5] {
        // Without a stream: Willpower and Resonance.
        assert_eq!(fading(&character(edition, json!({}))), Some(11));
        let stream = json!({"drain": "CHA + RES", "spirits": {"spirit": ["Crack Sprite"]}});
        let stream = item(resonance::STREAM, "Technoshamans", 0, stream);
        let c = character(edition, json!({"items": [stream]}));
        assert_eq!(fading(&c), Some(8));
        assert_eq!(c.resonance.sprites, ["Crack Sprite"]);
        let mut mundane = c.base.clone();
        mundane.attributes.resonance = None;
        let mundane = filled(SR5Rules.apply_improvements(&mundane, &[]));
        assert_eq!(fading(&mundane), None);
        assert_eq!(mundane.resonance, Default::default());
    }
    let otaku = quality("Otaku to Technomancer", json!({"fadingresist": "2"}));
    let c = character(Edition::SR5, json!({"qualities": [otaku]}));
    assert_eq!(fading(&c), Some(13));
}

/// clsCharacter.cs:2078-2115.
#[test]
fn an_sr4_persona_is_capped_by_resonance() {
    let echoes = [
        item(
            resonance::ECHO,
            "Overclocking",
            1,
            json!({"bonus": {"livingpersona": {"response": "1"}, "matrixinitiativepassadd": "1"}}),
        ),
        item(
            resonance::ECHO,
            "Firewall Upgrade",
            1,
            json!({"bonus": {"livingpersona": {"firewall": "2"}}}),
        ),
        item(
            resonance::ECHO,
            "NeuroFilter",
            2,
            json!({"bonus": {"livingpersona": {"biofeedback": "1"}}}),
        ),
    ];
    let c = character(Edition::SR4, json!({"items": echoes}));
    let persona = c.resonance.persona.unwrap();
    // Willpower 5 + 2, but Resonance is 6.
    assert_eq!(part(&persona, "Firewall"), 6);
    assert_eq!(part(&persona, "Response"), 4);
    assert_eq!(part(&persona, "Signal"), 3);
    assert_eq!(part(&persona, "System"), 4);
    assert_eq!(part(&persona, "Biofeedback filter"), 3);
    // Twice Intuition, 1 and the Response bonus.
    assert_eq!(initiatives(&persona), [(8, 4)]);
    assert_eq!(persona.monitor, c.stun_condition_monitor);
}

/// Gear.cs:3945, Character.cs:29900-30234.
#[test]
fn an_sr5_persona_comes_from_mental_attributes() {
    let c = character(Edition::SR5, json!({}));
    let persona = c.resonance.persona.unwrap();
    let all = [
        "Attack",
        "Sleaze",
        "Data Processing",
        "Firewall",
        "Device Rating",
    ];
    assert_eq!(all.map(|n| part(&persona, n)), [2, 3, 4, 5, 6]);
    assert_eq!(initiatives(&persona), [(7, 3), (7, 4)]);

    let paragon = json!({"bonus": {"matrixinitiative": "-2", "initiative": "-2",
        "livingpersona": {"dataprocessing": "1"}}});
    let c = character(
        Edition::SR5,
        json!({
            "qualities": [quality("Overclocking", json!({"matrixinitiativediceadd": "1"})),
                quality("Better", json!({"matrixinitiativedice": {"$text": "1", "@precedence": "-1"}}))],
            "items": [item(resonance::PARAGON, "Delphi", 0, paragon)],
        }),
    );
    // 3 + 5 - 2, and never more than 5 dice.
    assert_eq!(initiatives(&c.resonance.persona.unwrap()), [(6, 5), (6, 5)]);
}

/// ComplexForm.cs:819-890 and 1270-1290.
#[test]
fn sr5_forms_have_a_pool_and_fading() {
    let forms = json!([
        form("Cleaner", json!({})),
        form("Puppeteer", json!({"fading": "L+1"})),
        form("Hyperthreading", json!({"fading": "Special"})),
    ]);
    let c = character(
        Edition::SR5,
        json!({
            "skills": [skill("Software", 5, "LOG")],
            "complex_forms": forms,
            "qualities": [quality("Machinist", json!({"fadingvalue":
                [{"$text": "-2", "@specific": "Puppeteer"}]}))],
            "items": [item(resonance::PARAGON, "Delphi", 0,
                json!({"bonus": {"actiondicepool": {"name": "Threading", "val": "1"}}}))],
        }),
    );
    let [cleaner, puppeteer, hyper] = c.resonance.forms.as_slice() else {
        panic!()
    };
    // Software 5, Resonance 6, and 1 for threading.
    assert_eq!((cleaner.pool, c.resonance.threading), (Some(12), Some(12)));
    assert_eq!(cleaner.fading, "L-2");
    // At least 2, for levels up to twice Resonance.
    assert_eq!(cleaner.fading_by_level[..5], [2, 2, 2, 2, 3]);
    assert_eq!(cleaner.fading_by_level.len(), 12);
    assert_eq!(puppeteer.fading, "L-1");
    assert_eq!(puppeteer.fading_by_level[9], 9);
    assert!(hyper.fading_by_level.is_empty() && hyper.fading == "Special");
    assert_eq!((c.resonance.form_limit, c.resonance.new_form), (12, 4));
}

/// frmCareer.cs:26656 and 7603.
#[test]
fn sr4_forms_use_their_rating_instead_of_the_attribute() {
    let data = |skill: &str, most: &str| json!({"skill": skill, "maxrating": most});
    let forms = json!([
        form(
            "Exploit",
            json!({"rating": 4, "data": data("Hacking", ""), "category": "Hacking"})
        ),
        form(
            "Armor",
            json!({"rating": 3, "data": data("None", ""), "category": "Hacking"})
        ),
        form(
            "Activesoft",
            json!({"rating": 5, "data": data("Varies", "4"),
            "category": "Skillsofts"})
        ),
    ]);
    let c = character(
        Edition::SR4,
        json!({"skills": [skill("Hacking", 3, "LOG"), skill("Software", 2, "LOG")],
            "complex_forms": forms}),
    );
    let of = |n: usize| &c.resonance.forms[n];
    assert_eq!((of(0).pool, of(0).next_karma), (Some(7), 5));
    assert_eq!((of(1).pool, of(1).highest), (None, 6));
    assert_eq!((of(2).highest, of(2).next_karma), (4, 1));
    // Software 2 and Resonance 6.
    assert_eq!(c.resonance.threading, Some(8));
    assert_eq!(c.resonance.form_limit, 8);
    let wrong = messages(&c, true);
    assert_eq!(wrong, ["Complex form Activesoft can't be above rating 4"]);
}

#[test]
fn submersion_costs_less_with_help() {
    let step = |group, ordeal, schooling| GradeStep {
        group,
        ordeal,
        schooling,
    };
    let sr4 = |grade, s| resonance::grade_karma(Edition::SR4, grade, s);
    let sr5 = |grade, s| resonance::grade_karma(Edition::SR5, grade, s);
    assert_eq!(sr4(1, step(false, false, false)), 13);
    // 16 less 40 %, rounded up.
    assert_eq!(sr4(2, step(true, true, false)), 10);
    // InitiationGrade.cs:350: a task takes off 20 %, the others 10 % each.
    assert_eq!(sr5(1, step(false, true, false)), 11);
    assert_eq!(sr5(1, step(true, false, false)), 12);
    assert_eq!(sr5(2, step(true, true, true)), 10);

    let echo = |name: &str| item(resonance::ECHO, name, 1, json!({}));
    let known = json!([echo("Defrag"), echo("Siphon"), echo("granted:x:addecho0")]);
    let c = character(
        Edition::SR5,
        json!({"items": known, "purchases": {"submersions": [{"ordeal": true}]}}),
    );
    // One echo comes with the grade; another costs 15.
    assert_eq!(resonance::submersion_karma(&c.base), 26);
    assert_eq!(c.resonance.next_grade.len(), 8);
    assert_eq!(c.resonance.next_grade[..4], [16, 15, 13, 12]);
    let facts = Facts::from_draft(&c.base.as_draft(), 6.0);
    let needs = |rule: Value| check(&json!({"required": rule}), "echo", &facts).allowed();
    assert!(needs(json!({"allof": {"echo": "Siphon"}})));
    assert!(!needs(json!({"allof": {"echo": "Aegis"}})));
    assert!(needs(json!({"oneof": {"submersiongrade": "1"}})));
    assert!(!needs(json!({"oneof": {"submersiongrade": "2"}})));
}

/// Grades count, not when the echo was learned.
#[test]
fn echoes_grow_with_later_grades() {
    let daemon = item(
        resonance::ECHO,
        "Sourcerer Daemon",
        1,
        json!({"bonus": {"penaltyfreesustain": {"count": "(Rating - 1) / 2"}}}),
    );
    let start = character(
        Edition::SR5,
        json!({"items": [daemon], "purchases": {"submersions": [{}]}}),
    );
    assert_eq!(start.resonance.free_sustained, 0);
    let after = play(
        &start,
        json!([
            // As entries before 0.68 are, and as they are now.
            {"Submerged": {"new_grade": 2, "karma_cost": 16}},
            {"Submerged": {"new_grade": 3, "karma_cost": 18, "nuyen": 10000,
                "step": {"group": false, "ordeal": false, "schooling": true}}},
            {"FormChanged": {"form": form("Cleaner", json!({})), "karma_cost": 4}},
        ]),
    );
    assert_eq!(after.resonance.free_sustained, 1);
    assert_eq!((after.submersion_grade, after.initiation_grade), (3, 0));
    assert_eq!((after.total_karma_spent, after.nuyen), (38, -10_000));
    assert_eq!(after.base.attributes.resonance, Some(6));
    assert_eq!(after.base.complex_forms.len(), 1);

    let start = character(
        Edition::SR4,
        json!({"complex_forms": [form("Edit", json!({"rating": 2}))]}),
    );
    let raised = form("Edit", json!({"rating": 3}));
    let after = play(
        &start,
        json!([{"FormChanged": {"form": raised, "karma_cost": 3}}]),
    );
    let ratings: Vec<_> = after.base.complex_forms.iter().map(|f| f.rating).collect();
    assert_eq!(ratings, [3]);
}

#[test]
fn sprites_owe_tasks_and_have_limits() {
    let sprite = |n: usize, level: i32, kept: bool| {
        let mut sprite = item(resonance::SPRITE, &format!("Sprite {n}"), level, json!({}));
        sprite["quantity"] = json!(3);
        sprite["bonded"] = json!(true);
        if kept {
            sprite["children"] = json!([item(magic::FETTER, "Kept", 0, json!({}))]);
        }
        sprite
    };
    let c = character(
        Edition::SR5,
        json!({"items": [sprite(1, 4, false), sprite(2, 7, false), sprite(3, 3, true),
            sprite(4, 3, false)]}),
    );
    assert_eq!(resonance::services(&c.base), (12, 3));
    assert_eq!(magic::services(&c.base), (0, 0));
    let new = messages(&c, true);
    assert_eq!(
        new,
        [
            "Sprite 2 has level 7; Resonance allows 6",
            "3 sprites are registered; Charisma allows 2",
            "Only a technoshaman can have a fettered sprite",
        ]
    );
    // Twice Resonance in play.
    assert_eq!(messages(&c, false).len(), 2);

    let shaman = quality("Technoshaman", json!({"allowspritefettering": ""}));
    let affinity = json!({"id": "a", "name": "Sprite Affinity", "quality_type": "Positive",
        "cost": 5, "source": "", "page": "", "improvements": [], "incompatible_with": [],
        "choice": "Tank Sprite", "data": {"bonus": {"selectsprite": ""}}});
    let c = character(
        Edition::SR5,
        json!({"items": [sprite(3, 3, true)], "qualities": [shaman, affinity]}),
    );
    assert!(c.resonance.can_fetter && messages(&c, true).is_empty());
    assert_eq!(c.resonance.sprites, ["Tank Sprite"]);
}

/// Character.cs:46262-46308 and InitiationGrade.cs:78.
#[test]
fn some_keep_resonance_when_essence_goes() {
    let resonance = |wares: Value, grades: usize, bonus: Value| {
        let c = character(
            Edition::SR5,
            json!({"augmentations": wares, "qualities": [quality("Stream", bonus)],
                "purchases": {"submersions": vec![json!({}); grades], "special_start": 6}}),
        );
        c.computed_attributes.resonance
    };
    let daemon = json!({"cyberadeptdaemon": ""});
    let cyber = || ware("Arm", "Cyberware", 250);
    assert_eq!(resonance(json!([cyber()]), 3, json!({})), Some(3));
    // Half of 3 grades, rounded up.
    assert_eq!(resonance(json!([cyber()]), 3, daemon.clone()), Some(5));
    // Never more than was lost to cyberware.
    assert_eq!(resonance(json!([cyber()]), 9, daemon.clone()), Some(6));
    let bio = json!([ware("Gland", "Bioware", 250)]);
    assert_eq!(resonance(bio, 3, daemon), Some(3));
    // A fifth of 2.5 is lost.
    let burnout = json!({"specialattburnmultiplier": "20"});
    assert_eq!(resonance(json!([cyber()]), 0, burnout), Some(5));
}

#[test]
fn matrix_actions_show_with_their_skill() {
    let mut slinger = quality(
        "Codeslinger",
        json!({"actiondicepool": {"@category": "Matrix"}}),
    );
    slinger["choice"] = json!("Brute Force (2 Marks)");
    let c = character(
        Edition::SR5,
        json!({"skills": [skill("Cybercombat", 4, "LOG")], "qualities": [slinger]}),
    );
    let pool = &c.pools.skills[0];
    assert_eq!(pool.pool, Some(8));
    let bonus = &pool.situational[0];
    assert_eq!(
        (bonus.value, bonus.when.as_str()),
        (2, "Brute Force (2 Marks)")
    );
    let mut odd = c.base.clone();
    odd.qualities[0].choice = "Dance".to_string();
    let odd = SR5Rules.apply_improvements(&odd, &[]);
    assert!(
        odd.unapplied.iter().any(|u| u.contains("Dance")),
        "{:?}",
        odd.unapplied
    );
}

#[test]
fn what_a_new_technomancer_costs() {
    let mut sprite = item(resonance::SPRITE, "Data Sprite", 4, json!({}));
    sprite["quantity"] = json!(3);
    let more = json!({"items": [sprite], "purchases": {"submersions": [{}]},
        "complex_forms": [form("Edit", json!({"rating": 1, "free": true}))]});
    let c = character(Edition::SR4, more.clone());
    let line = |rules: &dyn CharacterRules, c: &ComputedCharacter, key: &str| {
        let lines = rules.budget(&c.base.as_draft());
        lines.iter().find(|l| l.key == key).map(|l| l.spent)
    };
    assert_eq!(line(&SR4Rules, &c, "sprites"), Some(3));
    assert_eq!(line(&SR4Rules, &c, "submersion"), Some(13));
}

/// The game data has the living persona as gear too; it isn't something the player must add.
#[test]
fn the_persona_is_not_missing_gear() {
    let gives = |gear: &str| {
        let quality = quality("Technomancer", json!({"addgear": {"name": gear}}));
        let c = character(Edition::SR5, json!({"qualities": [quality]}));
        c.unapplied.len()
    };
    assert_eq!(gives("Living Persona"), 0);
    assert_eq!(gives("Fake SIN"), 1);
}

/// One echo or complex form comes with each grade, and everything else has its price.
#[test]
fn what_is_learned_in_play_is_paid_for() {
    let echo = item(resonance::ECHO, "Aegis", 1, json!({}));
    let refused = |c: &ComputedCharacter, event: Value| {
        let mut c = c.clone();
        c.total_karma_earned = c.total_karma_spent + 14;
        let event: LedgerEvent = serde_json::from_value(event).unwrap();
        learning::check(&c, &event).err().unwrap_or_default()
    };
    let learn = |more: Value, karma: i32| json!({"FormChanged": {"form": form("Edit", more), "karma_cost": karma}});
    let submerge = |karma: i32, step: Value| json!({"Submerged": {"new_grade": 1, "karma_cost": karma, "step": step}});
    let grade = json!({"submersions": [{}]});

    let new = character(Edition::SR5, json!({}));
    assert_eq!(refused(&new, learn(json!({}), 4)), "");
    assert!(refused(&new, learn(json!({}), 3)).contains("4 karma"));
    assert!(refused(&new, learn(json!({"free": true}), 0)).contains("grade"));
    let task = json!({"group": false, "ordeal": true, "schooling": false});
    assert_eq!(refused(&new, submerge(11, task)), ""); // 13 less 20%
    let plain = json!({"group": false, "ordeal": false, "schooling": false});
    assert!(refused(&new, submerge(11, plain.clone())).contains("13 karma"));

    let submerged = character(Edition::SR5, json!({"purchases": grade}));
    assert_eq!(submerged.resonance.free_lessons, 1);
    assert_eq!(refused(&submerged, learn(json!({"free": true}), 0)), "");
    assert!(refused(&submerged, submerge(13, plain)).contains("grade 2"));
    let taught = character(Edition::SR5, json!({"purchases": grade, "items": [echo]}));
    assert_eq!(taught.resonance.free_lessons, 0);
    assert!(refused(&taught, learn(json!({"free": true}), 0)).contains("grade"));

    let sr4 = character(
        Edition::SR4,
        json!({"complex_forms": [form("Edit", json!({"rating": 2}))]}),
    );
    assert_eq!(refused(&sr4, learn(json!({"rating": 3}), 3)), "");
    assert!(refused(&sr4, learn(json!({"rating": 4}), 3)).contains("2 to 3"));
    let mundane = json!({"magic_tradition": null, "attributes": {"body": 3, "agility": 3,
        "reaction": 3, "strength": 3, "willpower": 5, "logic": 4, "intuition": 3, "charisma": 2,
        "edge": 3, "essence": 600, "magic": null, "resonance": null}});
    let mundane = character(Edition::SR5, mundane);
    assert!(!refused(&mundane, learn(json!({}), 4)).is_empty());
}
