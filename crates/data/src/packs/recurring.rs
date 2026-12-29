//! An opponent of a stat block as a character that can come back: with the attributes and skills that
//! are printed, and whatever of its belongings the game data knows by the printed name. Nothing is
//! guessed. What isn't found is told, and the whole block can be kept as a text.

use personafix_core::engine::drugs::DRUG;
use personafix_core::model::{
    attributes::{Attributes, RacialLimits},
    build::BuildSettings,
    opponent::{Line, Opponent, OpponentSkill},
};

use super::*;
use crate::{opponents::pieces, sr6, sr6_magic};

const WARE: [&str; 2] = ["cyberware/cyberwares", "bioware/biowares"];
const THINGS: [&str; 6] = [
    "weapons/weapons",
    "armor/armors",
    "gear/gears",
    DRUG,
    "vehicles/vehicles",
    "armor/mods",
];

/// A piece of a line, such as "2 Beaks (Rating 3) [Blade, 1P]".
#[derive(Debug, Default, PartialEq)]
struct Printed {
    /// Without what is in brackets.
    plain: String,
    /// What is in round brackets, but for a rating.
    detail: String,
    rating: Option<u8>,
}

/// "Rating 3", "rating 2 w/ camera" or "Force 2".
fn says_rating(text: &str) -> Option<u8> {
    let text = text.trim().to_lowercase();
    let number = ["rating ", "force "]
        .iter()
        .find_map(|word| text.strip_prefix(word))?;
    let end = number.find(|c: char| !c.is_ascii_digit());
    number[..end.unwrap_or(number.len())].parse().ok()
}

fn printed(piece: &str) -> Printed {
    let mut out = Printed::default();
    let (mut inside, mut open) = (String::new(), vec![]);
    for c in piece.chars() {
        match c {
            '(' | '[' => {
                open.push(c);
                continue;
            }
            ')' | ']' => {
                let round = open.pop() == Some('(');
                if open.is_empty() {
                    let text = std::mem::take(&mut inside);
                    match says_rating(&text) {
                        Some(rating) => out.rating = Some(rating),
                        None if round && out.detail.is_empty() => out.detail = text,
                        None => {}
                    }
                }
                continue;
            }
            _ => {}
        }
        match open.is_empty() {
            true => out.plain.push(c),
            false => inside.push(c),
        }
    }
    let words: Vec<_> = out.plain.split_whitespace().collect();
    let plain = words.join(" ");
    out.plain = plain.split(" w/ ").next().unwrap_or_default().to_string();
    out
}

/// What it may be called in the game data, with the rating and the number of them.
fn names(piece: &Printed) -> Vec<(String, Option<u8>, f64)> {
    let mut all = vec![(piece.plain.clone(), piece.rating, 1.0)];
    if let Some((name, last)) = piece.plain.rsplit_once(' ')
        && let Ok(rating) = last.parse()
    {
        all.push((name.to_string(), Some(rating), 1.0));
    }
    for (name, rating, _) in all.clone() {
        if let Some((first, rest)) = name.split_once(' ')
            && let Ok(count) = first.trim_end_matches('x').parse::<u16>()
            && count > 0
        {
            let dose = ["doses of ", "dose of "];
            let rest = dose
                .iter()
                .find_map(|d| rest.strip_prefix(d))
                .unwrap_or(rest);
            all.push((rest.to_string(), rating, count.into()));
        }
    }
    // How the lists write what a block puts another way.
    let mut out = vec![];
    for (name, rating, count) in all {
        if !piece.detail.is_empty() {
            out.push((format!("{name} ({})", piece.detail), rating, count));
        }
        let other = match name.strip_suffix('s') {
            Some(one) => one.to_string(),
            None => format!("{name}s"),
        };
        let system = format!("{name} basic system");
        let model = name.strip_suffix(" commlink").map(str::to_string);
        out.push((name, rating, count));
        let others = [Some(other), Some(system), model].into_iter().flatten();
        out.extend(others.map(|name| (name, rating, count)));
    }
    out
}

/// The first of "this or that".
fn first(piece: &str) -> &str {
    piece.split(" or ").next().unwrap_or(piece).trim()
}

struct Entry {
    kind: String,
    id: String,
    name: String,
    rating: Option<u8>,
    count: f64,
}

/// The entry with exactly this name, in the first of these kinds that has one.
async fn entry(
    pool: &SqlitePool,
    edition: Edition,
    kinds: &[&str],
    piece: &Printed,
) -> DataResult<Option<Entry>> {
    for (name, rating, count) in names(piece) {
        for kind in kinds {
            // "Improved Honk (Song)" is an entry that says what to pick.
            let found: Option<(String, String)> = sqlx::query_as(
                "SELECT id, name FROM catalog WHERE edition = ?1 AND kind = ?2 \
                 AND (name = ?3 COLLATE NOCASE \
                      OR (?2 = 'powers/powers' AND name LIKE ?4 ESCAPE '\\')) \
                 ORDER BY name <> ?3 COLLATE NOCASE, json_extract(data_json, ?5) IS NOT NULL, rowid",
            )
            .bind(edition.to_string())
            .bind(kind)
            .bind(&name)
            .bind(format!(
                "{} (%",
                name.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
            ))
            .bind(format!("$.\"{}\"", catalog::UNSELECTED))
            .fetch_optional(pool)
            .await?;
            if let Some((id, name)) = found {
                return Ok(Some(Entry {
                    kind: kind.to_string(),
                    id,
                    name,
                    rating,
                    count,
                }));
            }
        }
    }
    Ok(None)
}

fn small(value: u32) -> u8 {
    value.try_into().unwrap_or(u8::MAX)
}

/// The Essence that is left is printed, so what took it takes no more.
fn takes_no_essence(item: &mut OwnedItem) {
    if item.data.get("ess").is_some() {
        item.data["ess"] = Value::from("0");
    }
    item.children.iter_mut().for_each(takes_no_essence);
}

impl Filling<'_> {
    fn printed_attributes(&mut self, block: &Opponent, limits: &RacialLimits) {
        let of = |code: &str| {
            let found = block.attributes.iter().find(|a| a.code == code);
            found.map(|a| small(a.natural))
        };
        let value = |code| of(code).unwrap_or(1);
        let essence = block.essence.trim().parse::<f64>();
        if essence.is_err() {
            self.notes.push(say!(
                "The block has no Essence that can be read, so it is 6"
            ));
        }
        self.draft.attributes = Attributes {
            body: value("BOD"),
            agility: value("AGI"),
            reaction: value("REA"),
            strength: value("STR"),
            willpower: value("WIL"),
            logic: value("LOG"),
            intuition: value("INT"),
            charisma: value("CHA"),
            // Their rating is their Edge.
            edge: small(block.rating).clamp(limits.edge.0, limits.edge.1.max(limits.edge.0)),
            essence: (essence.unwrap_or(6.0).clamp(0.0, 6.0) * 100.0).round() as i32,
            // `awakened` goes by these.
            magic: printed_magic(block, "MAG"),
            resonance: printed_magic(block, "RES"),
            depth: None,
        };
    }

    async fn printed_skills(&mut self, all: &[OpponentSkill]) -> DataResult<()> {
        let facts = skills::facts(self.pool, self.draft.edition).await?;
        for one in all {
            let called = first(&one.name);
            if called != one.name {
                self.notes
                    .push(say!("Of “{all}” it has the first", all = one.name.clone()));
            }
            let called = match called {
                "Thrown Weapons" => "Throwing Weapons",
                called => called,
            };
            // What augmentations add comes from those.
            let rating = small(if one.natural == 0 {
                one.rating
            } else {
                one.natural
            });
            if u32::from(rating) != one.rating {
                self.notes.push(say!(
                    "{name} is {rating}, and {more} with augmentations in the block",
                    name = skill_name(called),
                    rating,
                    more = one.rating
                ));
            }
            let members = facts.iter().filter(|f| !f.knowledge && f.group == called);
            if one.group && members.clone().next().is_some() {
                let mut categories: Vec<String> =
                    members.clone().map(|f| f.category.clone()).collect();
                categories.sort();
                categories.dedup();
                self.draft.skill_groups.push(SkillGroup {
                    name: called.to_string(),
                    skills: members.map(|f| f.name.clone()).collect(),
                    rating,
                    categories,
                    ..Default::default()
                });
                continue;
            }
            let fact = facts.iter().find(|f| !f.knowledge && f.name == called);
            let Some(fact) = fact.filter(|_| !one.group) else {
                self.notes.push(say!(
                    "{name}: there is no such skill",
                    name = called.to_string()
                ));
                continue;
            };
            let specializations = one.note.split(", ").filter(|n| !n.is_empty()).map(|note| {
                let (name, bonus) = note.rsplit_once(" +").unwrap_or((note, "2"));
                Specialization {
                    name: name.to_string(),
                    bonus: bonus.parse().unwrap_or(2),
                    free: true,
                    ..Default::default()
                }
            });
            self.draft.skills.push(Skill {
                id: (self.new_id)(),
                name: fact.name.clone(),
                linked_attribute: fact.attribute.clone(),
                group: Some(fact.group.clone()).filter(|g| !g.is_empty()),
                rating,
                specializations: specializations.collect(),
                category: fact.category.clone(),
                exotic: fact.exotic,
                ..Default::default()
            });
        }
        Ok(())
    }

    /// Whether the game data has it. What it can't be given for another reason is noted.
    async fn printed_piece(&mut self, label: &str, text: &str) -> DataResult<bool> {
        let edition = self.draft.edition;
        let kinds: &[&str] = match label {
            "Gear" | "Weapons" | "Programs" | "Vehicles and Drones" => &THINGS,
            "Augmentations" => &WARE,
            "Qualities" => &[QUALITY],
            "Spells" | "Spells and Rituals" => &[SPELL],
            "Adept Powers" => &[ADEPT],
            "Complex Forms" if edition == Edition::SR4 => &["programs/programs"],
            "Complex Forms" => &["complexforms/complexforms"],
            _ => return Ok(false),
        };
        let piece = printed(first(text));
        let Some(found) = entry(self.pool, edition, kinds, &piece).await? else {
            return Ok(false);
        };
        let (name, detail) = (&*found.name, piece.detail.clone());
        match &*found.kind {
            QUALITY => {
                let had = self.draft.qualities.len();
                let data = json!({"qualities": {"positive": {"quality": {
                    "name": {"$text": name, "@select": detail}}}}});
                self.qualities(&data).await?;
                return Ok(self.draft.qualities.len() > had);
            }
            SPELL => {
                let id = (self.new_id)();
                let spell = match edition {
                    Edition::SR6 => sr6_magic::spell(self.pool, name, id).await?,
                    _ => {
                        let data = shop::describe(self.pool, edition, SPELL, name).await?.data;
                        Spell::new(id, data).map_err(DataError::Invalid)?
                    }
                };
                self.draft.spells.push(Spell {
                    choice: detail,
                    ..spell
                });
            }
            ADEPT => {
                let id = (self.new_id)();
                let power = match edition {
                    Edition::SR6 => sr6_magic::power(self.pool, name, id).await?.0,
                    _ => {
                        let data = shop::describe(self.pool, edition, ADEPT, name).await?.data;
                        AdeptPower::new(id, data).map_err(DataError::Invalid)?
                    }
                };
                self.draft.adept_powers.push(AdeptPower {
                    choice: detail,
                    rating: match power.levels {
                        true => found.rating.unwrap_or(1).max(1),
                        false => power.rating,
                    },
                    ..power
                });
            }
            "programs/programs" | "complexforms/complexforms" => {
                let data = shop::describe(self.pool, edition, &found.kind, name)
                    .await?
                    .data;
                let form = ComplexForm::new((self.new_id)(), data).map_err(DataError::Invalid)?;
                let rating = match form.rating {
                    0 => 0,
                    least => found.rating.unwrap_or(least),
                };
                self.draft.complex_forms.push(ComplexForm {
                    choice: detail,
                    rating,
                    ..form
                });
            }
            kind => {
                let graded = WARE.contains(&kind) && edition != Edition::SR6;
                let order = Order {
                    id: found.id,
                    rating: found.rating.unwrap_or(1),
                    grade: graded.then(|| "Standard".to_string()),
                    quantity: found.count,
                    // Nobody has to find a dealer for it.
                    career: true,
                    ..Order::of(kind, name)
                };
                let offer = shop::offer(self.pool, &self.draft, &order, None, self.new_id).await;
                let Some(offer) = self.found(kind, name, offer)? else {
                    return Ok(true);
                };
                if offer.pick.as_ref().is_some_and(|p| !p.optional) && offer.item.choice.is_empty()
                {
                    self.notes.push(say!(
                        "{name} still needs a choice.",
                        name = self::name(kind, name)
                    ));
                }
                let mut new = vec![offer.item];
                new.extend(offer.also);
                new.iter_mut().for_each(takes_no_essence);
                self.draft.items.extend(new);
            }
        }
        Ok(true)
    }

    async fn awakened(&mut self, lines: &[Line]) -> DataResult<()> {
        if self.draft.magic_tradition.is_some() {
            return Ok(());
        }
        let has = |label: &str| lines.iter().any(|l| l.label.starts_with(label));
        let a = &self.draft.attributes;
        let (tradition, quality) = match (a.magic, a.resonance) {
            (_, Some(_)) => (MagicTradition::Technomancer, "Technomancer"),
            (Some(_), _) if has("Adept Powers") && has("Spells") => {
                (MagicTradition::MysticAdept, "Mystic Adept")
            }
            (Some(_), _) if has("Adept Powers") => (MagicTradition::Adept, "Adept"),
            (Some(_), _) => (MagicTradition::Magician, "Magician"),
            (None, None) => return Ok(()),
        };
        // In SR4 it is always a quality that makes the difference.
        if self.draft.edition == Edition::SR4 {
            let data = json!({"qualities": {"positive": {"quality": quality}}});
            self.qualities(&data).await?;
        }
        self.draft.magic_tradition = Some(tradition);
        Ok(())
    }
}

/// The opponent as a character of this metatype, which blocks don't always say, and what the game
/// master should look at.
pub async fn character(
    pool: &SqlitePool,
    block: &Opponent,
    limits: RacialLimits,
    new_id: &mut (dyn FnMut() -> String + Send),
) -> DataResult<(CharacterDraft, Vec<Said>)> {
    let edition = limits.edition;
    let empty = CharacterDraft {
        name: block.name.clone(),
        edition,
        metatype: limits.metatype.clone(),
        racial_limits: Some(limits.clone()),
        build: Some(BuildSettings {
            method: match edition {
                Edition::SR4 => BuildMethod::BuildPoints,
                Edition::SR5 | Edition::SR6 => BuildMethod::Karma,
            },
            points: 0,
            ..BuildSettings::standard(edition)
        }),
        purchases: Default::default(),
        attributes: Default::default(),
        skills: vec![],
        skill_groups: vec![],
        knowledge_skills: vec![],
        qualities: vec![],
        augmentations: vec![],
        spells: vec![],
        adept_powers: vec![],
        complex_forms: vec![],
        contacts: vec![],
        weapons: vec![],
        armor: vec![],
        gear: vec![],
        vehicles: vec![],
        items: vec![],
        priority_selection: None,
        magic_tradition: None,
        tradition_name: None,
        creation_points_spent: 0,
        nuyen_spent: 0,
    };
    let mut making = filling(pool, &empty, new_id);
    making.printed_attributes(block, &limits);
    making.printed_skills(&block.skills).await?;
    let mut left = vec![];
    for line in &block.lines {
        for text in line.texts.iter().flat_map(|t| pieces(t)) {
            if !making.printed_piece(&line.label, text).await? {
                left.push(format!("{}: {text}", line.label));
            }
        }
    }
    making.awakened(&block.lines).await?;
    // A quality that awakens sets these to 1.
    making.draft.attributes.magic = printed_magic(block, "MAG");
    making.draft.attributes.resonance = printed_magic(block, "RES");
    let (mut draft, mut notes) = (making.draft, making.notes);
    if !left.is_empty() {
        notes.push(say!(
            "Only in the notes, as the game data doesn't have it by this name: {all}",
            all = left.join("; ")
        ));
    }
    notes.extend(match edition {
        Edition::SR6 => sr6::settle(pool, &mut draft).await?,
        _ => {
            let essence = draft.essence().essence.as_f64();
            grants::settle(pool, &mut draft, essence).await?
        }
    });
    Ok((draft, notes))
}

/// 0 is what is left when the game master takes it away.
fn printed_magic(block: &Opponent, code: &str) -> Option<u8> {
    let found = block.attributes.iter().find(|a| a.code == code);
    found.map(|a| small(a.natural)).filter(|&n| n > 0)
}

/// None: the code isn't one of an attribute that blocks have.
fn value_of(a: &Attributes, code: &str) -> Option<u8> {
    Some(match code {
        "BOD" => a.body,
        "AGI" => a.agility,
        "REA" => a.reaction,
        "STR" => a.strength,
        "WIL" => a.willpower,
        "LOG" => a.logic,
        "INT" => a.intuition,
        "CHA" => a.charisma,
        "MAG" => a.magic?,
        "RES" => a.resonance?,
        _ => return None,
    })
}

/// Where the character comes to something else than the block, mostly for augmentations that the game
/// data doesn't know. `now`: its attributes with all that it has.
pub fn differences(block: &Opponent, now: &Attributes) -> Vec<Said> {
    let other = block.attributes.iter().filter_map(|a| {
        let value = value_of(now, &a.code).filter(|v| u32::from(*v) != a.value)?;
        Some(say!(
            "{attribute} is {value}, and {printed} in the block",
            attribute = word(&*a.code),
            value,
            printed = a.value
        ))
    });
    other.collect()
}

/// The whole block, to be kept with the character.
pub fn as_text(block: &Opponent) -> String {
    let mut out = vec![block.name.clone()];
    if !block.category.is_empty() {
        out.push(block.category.clone());
    }
    if !block.source.is_empty() {
        out.push(format!("{} p. {}", block.source, block.page));
    }
    out.push(format!("Professional Rating {}", block.rating));
    let augmented = |natural: u32, value: u32| match natural == value || natural == 0 {
        true => value.to_string(),
        false => format!("{natural} ({value})"),
    };
    let mut attributes: Vec<String> = block
        .attributes
        .iter()
        .map(|a| format!("{} {}", a.code, augmented(a.natural, a.value)))
        .collect();
    attributes.push(format!("ESS {}", block.essence));
    out.push(attributes.join(", "));
    out.push(format!(
        "Initiative {} / {}; Condition Monitor {}",
        block.initiative, block.dice, block.boxes
    ));
    if let Some(armor) = block.armor {
        out.push(format!("Armor {armor}"));
    }
    for (label, text) in [("Limits", &block.limits), ("Movement", &block.movement)] {
        if !text.is_empty() {
            out.push(format!("{label}: {text}"));
        }
    }
    let skills = block.skills.iter().map(|s| {
        let group = if s.group { " group" } else { "" };
        let note = match s.note.is_empty() {
            true => String::new(),
            false => format!(" ({})", s.note),
        };
        format!("{}{group} {}{note}", s.name, augmented(s.natural, s.rating))
    });
    out.push(format!("Skills: {}", skills.collect::<Vec<_>>().join(", ")));
    for line in &block.lines {
        out.push(format!("{}: {}", line.label, line.texts.join("; ")));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests;
