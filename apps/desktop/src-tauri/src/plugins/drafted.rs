//! What a plugin proposes while a character is being made. The draft isn't changed here for good:
//! the player gets the new one with the proposal, and it takes the old one's place with a yes.

use personafix_core::engine::may_take;
use personafix_core::ledger::events::LedgerEvent;
use personafix_core::model::{
    character::CharacterDraft,
    edition::Edition,
    qualities::Quality,
    said::{self, Said},
};
use personafix_core::say;
use personafix_data::{DataError, propose};
use sqlx::SqlitePool;

use super::changes::{Change, Told};

/// Those that awaken someone where points are bought instead of priorities set.
const TALENTS: [&str; 5] = [
    "Magician",
    "Adept",
    "Mystic Adept",
    "Aspected Magician",
    "Technomancer",
];

/// Whether taking it also changes attributes or the talent, which the builder does by itself.
fn changes_more(edition: Edition, quality: &Quality) -> bool {
    match edition {
        Edition::SR6 => {
            let arts = quality.data.as_ref().and_then(|d| d.get("arts"));
            let has = |key: &str| arts.and_then(|a| a.get(key)).is_some_and(|v| !v.is_null());
            ["infection", "infectedPower", "attributes"]
                .into_iter()
                .any(has)
        }
        Edition::SR4 | Edition::SR5 => TALENTS.contains(&quality.name.as_str()),
    }
}

fn take(draft: &mut CharacterDraft, event: LedgerEvent) -> Result<(), Said> {
    match event {
        LedgerEvent::ItemAcquired { item, .. } => draft.items.push(*item),
        LedgerEvent::QualityAdded {
            quality: Some(quality),
            ..
        } => {
            if changes_more(draft.edition, &quality) {
                return Err(say!(
                    "{name} changes more than a plugin can. Take it under Qualities",
                    name = quality.said()
                ));
            }
            draft.qualities.push(*quality);
        }
        LedgerEvent::SpellLearned { spell, .. } => draft.spells.push(*spell),
        _ => return Err(say!("That can't be proposed while a character is made")),
    }
    Ok(())
}

impl Change {
    /// Puts it into the draft, and says what the player is told.
    pub async fn draft(
        &self,
        game: Option<&SqlitePool>,
        draft: &mut CharacterDraft,
    ) -> Result<Told, DataError> {
        let game = || game.ok_or_else(|| DataError::from(say!("There is no game data")));
        let mut new_id = || uuid::Uuid::new_v4().to_string();
        let (events, told) = match self {
            Change::Buy { .. } => self.buy(game()?, draft, false, &mut new_id).await?,
            Change::Quality {
                name,
                level,
                choice,
            } => {
                let base = draft.as_base();
                let made =
                    propose::one_quality(game()?, &base, name, *level, choice, &mut new_id).await?;
                let what = say!("Quality: {name}", name = made.said());
                let event = LedgerEvent::QualityAdded {
                    quality_id: made.id.clone(),
                    quality_name: made.label(),
                    karma_cost: 0,
                    quality: Some(Box::new(made)),
                };
                (vec![event], Told::with_it(what))
            }
            Change::Spell { name, choice } => {
                let edition = draft.edition;
                let spell = propose::one_spell(game()?, edition, name, choice, &mut new_id).await?;
                let event = LedgerEvent::SpellLearned {
                    spell: Box::new(spell),
                    karma_cost: 0,
                };
                let what = say!("Spell: {name}", name = said::name("spells/spells", name));
                let quote = choice.clone();
                (vec![event], Told { what, quote })
            }
            _ => return Err(say!("That can't be proposed while a character is made").into()),
        };
        for event in events {
            may_take::check(&draft.as_base(), &event)?;
            take(draft, event)?;
        }
        Ok(told)
    }
}
