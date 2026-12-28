//! Plugins while a character is being made: they see the draft and what is left to spend, and what
//! they propose is a new draft.

use std::collections::BTreeSet;

use personafix_core::model::build::Budget;
use personafix_core::model::character::CharacterDraft;
use personafix_core::model::magic::Spell;
use personafix_core::model::said::{self, Said};
use personafix_core::model::validation::ValidationSeverity;
use personafix_core::say;
use serde::Serialize;
use sqlx::SqlitePool;

use super::{Known, Proposed};
use crate::commands::character::{DraftReview, review_draft_db, with_pools};
use crate::commands::{rules_for_edition, sheets};
use crate::error::AppError;
use crate::plugins::changes::{Change, Told};

/// Something there is a limited amount of, before and after.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub label: String,
    pub spent: [i64; 2],
    pub available: Option<i64>,
}

/// What a yes would lead to.
#[derive(Debug, Clone, Serialize)]
pub struct Drafted {
    pub draft: Box<CharacterDraft>,
    pub budget: Vec<Line>,
    /// What would be wrong then and isn't now. The builder allows that until it is saved.
    pub problems: Vec<Said>,
}

/// It needs a lot of the stack, which plugins don't leave much of.
async fn checked(
    game: Option<&SqlitePool>,
    draft: &CharacterDraft,
) -> Result<DraftReview, AppError> {
    Box::pin(review_draft_db(game, draft.clone())).await
}

/// The draft with what comes with its metatype and belongings.
fn settled(draft: &CharacterDraft, review: &DraftReview) -> CharacterDraft {
    CharacterDraft {
        qualities: review.qualities.clone(),
        adept_powers: review.adept_powers.clone(),
        spells: review.spells.clone(),
        items: review.items.clone(),
        contacts: review.contacts.clone(),
        ..draft.clone()
    }
}

pub async fn load(game: Option<&SqlitePool>, draft: &CharacterDraft) -> Result<Known, AppError> {
    let review = checked(game, draft).await?;
    let base = settled(draft, &review).as_base();
    let now = rules_for_edition(&base.edition)?.apply_improvements(&base, &[]);
    Ok(Known {
        sheet: sheets::Loaded {
            character: with_pools(now, game).await?,
            extras: Default::default(),
            accounts: Default::default(),
            language: Default::default(),
        },
        budget: Some(review.budget),
    })
}

fn spell_said(spell: &Spell) -> Said {
    say!("{name}", name = said::name("spells/spells", &spell.name))
}

/// Everything a character has, by id and name.
fn things(draft: &CharacterDraft) -> Vec<(&str, Said)> {
    let items = draft.items.iter().map(|i| (i.id.as_str(), i.said()));
    let qualities = draft.qualities.iter().map(|q| (q.id.as_str(), q.said()));
    let spells = draft.spells.iter().map(|s| (s.id.as_str(), spell_said(s)));
    let powers = draft.adept_powers.iter().map(|p| (p.id.as_str(), p.said()));
    let all = items.chain(qualities).chain(spells).chain(powers);
    all.collect()
}

fn wrong(review: &DraftReview) -> impl Iterator<Item = &Said> {
    let errors = review.errors.iter();
    let errors = errors.filter(|e| matches!(e.severity, ValidationSeverity::Error));
    errors.map(|e| &e.message)
}

fn lines(before: &[Budget], after: &[Budget]) -> Vec<Line> {
    let line = |now: &Budget| {
        let old = before.iter().find(|b| b.key == now.key);
        let spent = [old.map_or(0, |b| b.spent), now.spent];
        let same = spent[0] == spent[1] && old.is_none_or(|b| b.available == now.available);
        (!same).then(|| Line {
            label: now.label.clone(),
            spent,
            available: now.available,
        })
    };
    after.iter().filter_map(line).collect()
}

/// The draft with the changes, each after the one before, or why not.
pub async fn propose(
    game: Option<&SqlitePool>,
    draft: &CharacterDraft,
    changes: &[Change],
) -> Result<Result<Proposed, Said>, AppError> {
    let before = checked(game, draft).await?;
    let old = settled(draft, &before);
    let (mut new, mut told) = (old.clone(), vec![]);
    for change in changes {
        match change.draft(game, &mut new).await {
            Ok(words) => told.push(words),
            Err(e) => return Ok(Err(e.problem()?)),
        }
    }
    let after = checked(game, &new).await?;
    let last = settled(&new, &after);
    let known: BTreeSet<&str> = things(&new).into_iter().map(|(id, _)| id).collect();
    let more = things(&last)
        .into_iter()
        .filter(|(id, _)| !known.contains(id));
    told.extend(more.map(|(_, name)| Told::with_it(say!("{name} comes with it", name))));
    let kept: BTreeSet<&str> = things(&last).into_iter().map(|(id, _)| id).collect();
    let gone = things(&new)
        .into_iter()
        .filter(|(id, _)| !kept.contains(id));
    told.extend(gone.map(|(_, name)| Told::with_it(say!("{name} goes", name))));
    let notes = after
        .unapplied
        .iter()
        .filter(|n| !before.unapplied.contains(n));
    told.extend(notes.cloned().map(Told::with_it));
    let old_wrong: Vec<&Said> = wrong(&before).collect();
    let problems = wrong(&after).filter(|p| !old_wrong.contains(p));
    Ok(Ok(Proposed {
        token: String::new(),
        changes: told,
        karma: [0; 2],
        nuyen: [0; 2],
        draft: Some(Drafted {
            budget: lines(&before.budget, &after.budget),
            problems: problems.cloned().collect(),
            draft: Box::new(last),
        }),
    }))
}
