use super::*;
use crate::shop::tests::game;
use personafix_core::model::attributes::Metatype;
use personafix_core::model::opponent::Rated;
use personafix_core::{ledger::projection, rules::sr6::SR6Rules};

fn rules_for(edition: Edition) -> Box<dyn CharacterRules> {
    match edition {
        Edition::SR4 => Box::new(SR4Rules),
        Edition::SR5 => Box::new(SR5Rules),
        Edition::SR6 => Box::new(SR6Rules),
    }
}

fn ids() -> impl FnMut() -> String + Send {
    let mut n = 0;
    move || {
        n += 1;
        format!("new-{n}")
    }
}

#[test]
fn pieces_are_read_as_they_are_printed() {
    let read = |text: &str| {
        let p = printed(first(text));
        (p.plain, p.detail, p.rating)
    };
    let of = |name: &str, detail: &str, rating| (name.to_string(), detail.to_string(), rating);
    assert_eq!(read("Beak [Blade, 1P (2P), AP –1]"), of("Beak", "", None));
    assert_eq!(
        read("Honking Focus (Force 2)"),
        of("Honking Focus", "", Some(2))
    );
    assert_eq!(read("Louder (Song) 3"), of("Louder 3", "Song", None));
    assert_eq!(read("Beak or Claws, sharp"), of("Beak", "", None));
    assert_eq!(
        read("Goggles [Rating 2, w/ low-light vision]"),
        of("Goggles", "", Some(2))
    );
    assert_eq!(read("Beak w/ laser sight"), of("Beak", "", None));
    let all = names(&printed("2 doses of Bread"));
    assert!(all.contains(&("Bread".to_string(), None, 2.0)));
    let all = names(&printed("Feathers 3"));
    assert_eq!(all[0].0, "Feathers 3");
    for name in ["Feathers", "Feather"] {
        assert!(all.contains(&(name.to_string(), Some(3), 1.0)), "{name}");
    }
    let all = names(&printed("beaks (rating 2 w/ camera) (gold)"));
    for name in ["beaks (gold)", "beaks basic system", "beak"] {
        assert!(all.contains(&(name.to_string(), Some(2), 1.0)), "{name}");
    }
}

fn goose() -> Opponent {
    let of = |code: &str, natural, value| Rated {
        code: code.to_string(),
        natural,
        value,
    };
    let skill = |name: &str, natural, rating, note: &str| OpponentSkill {
        name: name.to_string(),
        natural,
        rating,
        note: note.to_string(),
        ..Default::default()
    };
    let line = |label: &str, text: &str| Line {
        label: label.to_string(),
        texts: vec![text.to_string()],
    };
    Opponent {
        name: "Goose".to_string(),
        rating: 4,
        attributes: vec![
            of("BOD", 3, 3),
            of("AGI", 3, 5),
            of("REA", 4, 4),
            of("STR", 2, 4),
            of("WIL", 3, 3),
            of("LOG", 2, 2),
            of("INT", 3, 3),
            of("CHA", 1, 1),
        ],
        essence: "3.1".to_string(),
        skills: vec![
            skill("Pistols", 0, 4, "Tasers +2"),
            skill("Perception", 3, 5, ""),
            skill("Honking or Hissing", 0, 2, ""),
        ],
        lines: vec![
            line("Augmentations", "Muscle toner 2, muscle augmentation 2"),
            line("Gear", "Ares Predator V [Heavy Pistol], Beak of Doom"),
            line("Notes", "Bites"),
        ],
        ..Default::default()
    }
}

fn human(edition: Edition) -> RacialLimits {
    let rules = rules_for(edition);
    rules.racial_limits(&Metatype::Human).unwrap()
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_opponent_becomes_a_character() {
    let pool = game().await;
    let block = goose();
    let made = character(&pool, &block, human(Edition::SR5), &mut ids()).await;
    let (draft, notes) = made.unwrap();
    let a = &draft.attributes;
    // What the implants add isn't counted twice, and neither is what they cost.
    assert_eq!((a.agility, a.strength, a.edge), (3, 2, 4));
    let now = projection::project(&draft.as_base(), &[], rules_for(Edition::SR5).as_ref());
    let c = &now.computed_attributes;
    assert_eq!((c.agility, c.strength, c.essence), (5, 4, 310));
    assert_eq!(draft.essence().essence.0, 310);
    let names: Vec<_> = draft.items.iter().map(|i| &*i.name).collect();
    assert_eq!(
        names,
        ["Muscle Toner", "Muscle Augmentation", "Ares Predator V"]
    );
    let skills: Vec<_> = draft.skills.iter().map(|s| (&*s.name, s.rating)).collect();
    assert_eq!(skills, [("Pistols", 4), ("Perception", 3)]);
    assert_eq!(draft.skills[0].specializations[0].name, "Tasers");
    let notes: Vec<_> = notes.iter().map(|n| n.to_string()).collect();
    assert_eq!(
        notes,
        [
            "Perception is 3, and 5 with augmentations in the block",
            "Of “Honking or Hissing” it has the first",
            "Honking: there is no such skill",
            "Only in the notes, as the game data doesn't have it by this name: \
             Gear: Beak of Doom; Notes: Bites",
        ]
    );
    let text = as_text(&block);
    for part in [
        "AGI 3 (5)",
        "Perception 3 (5)",
        "Beak of Doom",
        "Notes: Bites",
    ] {
        assert!(text.contains(part), "{text}");
    }
}

/// Every opponent of the reader's books. Prints how much of them the game data knows.
#[tokio::test]
#[ignore = "needs game_data.db"]
async fn all_opponents_become_characters() {
    let pool = game().await;
    for edition in [Edition::SR4, Edition::SR5, Edition::SR6] {
        let all = crate::opponents::list(&pool, edition).await.unwrap();
        let options = crate::metatypes::list(&pool, edition).await.unwrap();
        let plain = |o: &&crate::metatypes::MetatypeOption| {
            o.limits.metatype == Metatype::Human && o.limits.metavariant.is_none()
        };
        let limits = &options.iter().find(plain).unwrap().limits;
        let (mut same, mut other, mut found, mut left) = (0, 0, 0, 0);
        for block in &all {
            let made = character(&pool, block, limits.clone(), &mut ids()).await;
            let (draft, notes) = made.unwrap_or_else(|e| panic!("{}: {e}", block.name));
            let now = projection::project(&draft.as_base(), &[], rules_for(edition).as_ref());
            let c = &now.computed_attributes;
            let printed = (block.essence.parse::<f64>().unwrap() * 100.0).round() as i32;
            assert_eq!(
                draft.essence().essence.0,
                printed,
                "{}: Essence",
                block.name
            );
            for a in &block.attributes {
                let value = value_of(c, &a.code).unwrap();
                match u32::from(value) == a.value {
                    true => same += 1,
                    false => {
                        other += 1;
                        println!(
                            "{} {}: {value}, printed {} ({})",
                            block.name, a.code, a.natural, a.value
                        );
                    }
                }
                // The rest comes from its belongings, and nothing is in both.
                let own = value_of(&draft.attributes, &a.code).unwrap();
                assert_eq!(u32::from(own), a.natural, "{} {}", block.name, a.code);
            }
            found += draft.items.len() + draft.spells.len() + draft.adept_powers.len();
            for note in &notes {
                if let Some((_, rest)) = note.split_once("by this name: ") {
                    left += rest.split("; ").count();
                }
                if std::env::var("SHOW").is_ok() {
                    println!("  {}: {}", block.name, &**note);
                }
            }
        }
        println!(
            "{edition}: {} blocks, attributes {same} same {other} other, {found} found, {left} not",
            all.len()
        );
    }
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn magic_of_0_is_none() {
    let game = game().await;
    let mut block = goose();
    block
        .attributes
        .retain(|a| !["MAG", "RES"].contains(&&*a.code));
    for code in ["MAG", "RES"] {
        block.attributes.push(Rated {
            code: code.to_string(),
            natural: 0,
            value: 0,
        });
    }
    let limits = human(Edition::SR5);
    let (draft, _) = character(&game, &block, limits, &mut ids()).await.unwrap();
    assert_eq!(draft.attributes.magic, None);
    assert_eq!(draft.attributes.resonance, None);
}

#[tokio::test]
#[ignore = "needs game_data.db"]
async fn an_adept_stays_one() {
    let pool = game().await;
    let mut block = goose();
    block.attributes.push(Rated {
        code: "MAG".to_string(),
        natural: 5,
        value: 5,
    });
    block.lines = vec![Line {
        label: "Adept Powers".to_string(),
        texts: vec!["Improved Reflexes 3".to_string()],
    }];
    for edition in [Edition::SR5, Edition::SR6] {
        let options = crate::metatypes::list(&pool, edition).await.unwrap();
        let plain = |l: &RacialLimits| l.metatype == Metatype::Human && l.metavariant.is_none();
        let limits = options.into_iter().map(|o| o.limits).find(plain).unwrap();
        let made = character(&pool, &block, limits, &mut ids()).await;
        let (draft, notes) = made.unwrap();
        let powers = draft.adept_powers.iter().map(|p| (&*p.name, p.rating));
        let powers: Vec<_> = powers.collect();
        assert_eq!(powers.len(), 1, "{edition}: {notes:?}");
        assert_eq!(powers[0].1, 3, "{edition}");
        assert_eq!(draft.attributes.magic, Some(5));
        assert_eq!(draft.magic_tradition, Some(MagicTradition::Adept));
        let now = projection::project(&draft.as_base(), &[], rules_for(edition).as_ref());
        assert_eq!(now.computed_attributes.reaction, 4 + 3, "{edition}");
    }
}
