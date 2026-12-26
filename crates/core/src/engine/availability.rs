//! How hard things are to get, and what a new character may start with.

use crate::model::said::{Said, name};
use crate::say;
use serde_json::Value;

use super::{
    effects::{Effect, EffectKind},
    expr::{self, Availability, ExprError, Legality},
    fit, sheet, sr6_gear, vehicles,
};
use crate::model::rule_table::{Rule, Rules};
use crate::model::{
    build::BuildSettings, character::CharacterDraft, edition::Edition, items::OwnedItem,
};

/// What a tag about availability does: a kind of effect, its value and how many items it covers.
pub fn effect(tag: &str, edition: Edition, number: &dyn Fn(&str) -> f64) -> Option<Effect> {
    let (kind, value, items) = match (tag, edition) {
        ("restricteditemcount", Edition::SR4) => (EffectKind::RestrictedGear, 0.0, number("")),
        (_, Edition::SR4) => return None,
        ("restrictedgear", _) => (
            EffectKind::RestrictedGear,
            // Older character files don't say: it was the same.
            match number("availability") {
                0.0 => 24.0,
                highest => highest,
            },
            number("amount").max(1.0),
        ),
        ("availability", _) => (EffectKind::Availability, number(""), 0.0),
        _ => return None,
    };
    let mut effect = Effect::new(kind, "", value);
    effect.aug = items;
    Some(effect)
}

fn worse(a: Legality, b: Legality) -> Legality {
    match (a, b) {
        (Legality::Forbidden, _) | (_, Legality::Forbidden) => Legality::Forbidden,
        (Legality::Restricted, _) | (_, Legality::Restricted) => Legality::Restricted,
        _ => Legality::Legal,
    }
}

/// Two parts of the same thing.
pub(super) fn plus(a: Availability, b: Availability) -> Availability {
    Availability {
        value: a.value + b.value,
        legality: worse(a.legality, b.legality),
        ..a
    }
}

/// `12R`, or `+2` for something that changes what it's part of.
pub fn shown(a: Availability) -> String {
    let sign = if a.is_modifier && a.value >= 0 {
        "+"
    } else {
        ""
    };
    let letter = match a.legality {
        Legality::Legal => "",
        Legality::Restricted => "R",
        Legality::Forbidden => "F",
    };
    format!("{sign}{}{letter}", a.value)
}

/// The item by itself.
fn own(
    item: &OwnedItem,
    holder: Option<&OwnedItem>,
    vehicle: Option<&OwnedItem>,
    edition: Edition,
) -> Result<Availability, ExprError> {
    // Some SR4 gear has an availability for each few ratings.
    let field = match item.rating {
        ..=3 => "avail3",
        4..=6 => "avail6",
        _ => "avail10",
    };
    let mut text = item.field(field);
    if text.is_empty() {
        text = item.field("avail");
    }
    // "12R or Gear" for what is bought with the gear it takes, and a slip in the data.
    let text = text.trim_end_matches(" or Gear").replace("FF", "F");
    let mut vars = vehicle.map_or(vec![], |v| {
        vehicles::variables(v, edition, Some(&item.id)).to_vec()
    });
    let limb = |field: &str| {
        holder
            .and_then(|h| h.field(field).parse().ok())
            .unwrap_or(3.0)
    };
    let (agility, strength) = (limb("minagility"), limb("minstrength"));
    // Older files put the names the other way round.
    vars.extend([
        ("AGIMinimum", agility),
        ("STRMinimum", strength),
        ("MinimumAGI", agility),
        ("MinimumSTR", strength),
    ]);
    let minimum = match item.field("minrating") {
        "" => 1.0,
        text => expr::evaluate(text, vars.as_slice())?,
    };
    vars.extend([
        ("Rating", item.rating.into()),
        ("MinRating", minimum),
        ("Parent Rating", holder.map_or(0.0, |h| h.rating.into())),
    ]);
    if matches!(text.as_str(), "" | "-") {
        return Ok(Availability {
            value: 0,
            legality: Legality::Legal,
            is_modifier: false,
        });
    }
    expr::availability(&text, vars.as_slice())
}

/// An item with its grade, and with the parts that make it harder to get.
pub fn total(
    item: &OwnedItem,
    holder: Option<&OwnedItem>,
    vehicle: Option<&OwnedItem>,
    edition: Edition,
) -> Result<Availability, ExprError> {
    let mut out = own(item, holder, vehicle, edition)?;
    if let Some(grade) = item.grade.as_ref().filter(|_| !out.is_modifier) {
        out.value += i64::from(grade.avail);
    }
    let vehicle = match item.kind.as_str() {
        vehicles::VEHICLE => Some(item),
        _ => vehicle,
    };
    for part in &item.children {
        // A mount's options are part of it, whether or not they say so.
        let option = fit::vehicles::is_mount_option(part);
        if part.included && !option {
            continue;
        }
        let more = total(part, Some(item), vehicle, edition)?;
        let adds = more.is_modifier || option;
        if adds {
            out.value += more.value;
        }
        if adds || edition != Edition::SR4 {
            out.legality = worse(out.legality, more.legality);
        }
    }
    if !out.is_modifier {
        out.value = out.value.max(0);
    }
    Ok(out)
}

/// What qualities add to the availability of everything. Some only count in play.
pub fn extra(draft: &CharacterDraft, career: bool) -> i64 {
    let all = effects(draft).into_iter();
    let counts = all.filter(|e| e.kind == EffectKind::Availability);
    let counts = counts.filter(|e| career || e.condition != "career");
    counts.map(|e| e.value).sum::<f64>() as i64
}

/// Something the character has, with its availability.
struct Entry {
    label: Said,
    availability: i64,
    amount: f64,
}

fn gather(
    items: &[OwnedItem],
    holder: Option<&OwnedItem>,
    vehicle: Option<&OwnedItem>,
    edition: Edition,
    out: &mut Vec<Entry>,
    unknown: &mut Vec<Said>,
) {
    for item in items {
        let within = match item.kind.as_str() {
            vehicles::VEHICLE => Some(item),
            _ => vehicle,
        };
        if !item.included && !fit::vehicles::is_mount_option(item) {
            match total(item, holder, vehicle, edition) {
                Ok(a) if a.is_modifier => {}
                Ok(a) => out.push(Entry {
                    label: item.said(),
                    availability: a.value,
                    amount: match edition {
                        Edition::SR4 => 1.0,
                        _ => item.quantity.ceil().max(1.0),
                    },
                }),
                Err(e) => unknown.push(say!(
                    "{thing}: availability {problem}",
                    thing = item.said(),
                    problem = e.to_string()
                )),
            }
        }
        gather(&item.children, Some(item), within, edition, out, unknown);
    }
}

fn effects(draft: &CharacterDraft) -> Vec<Effect> {
    let edition = draft.edition;
    let ours = |tag: &str, _: &Value| effect(tag, edition, &|_| 0.0).is_some();
    sheet::effects_of(&draft.as_base(), &ours)
}

/// The highest availability the character can start with.
pub fn limit(draft: &CharacterDraft) -> i64 {
    match (draft.edition, &draft.build) {
        // Its rules aren't in the table's list.
        (Edition::SR6, Some(build)) => build.max_availability.into(),
        (Edition::SR6, None) => BuildSettings::standard(Edition::SR6)
            .max_availability
            .into(),
        _ => draft.rules().get(Rule::Availability).into(),
    }
}

/// The grades that only come with playing, and the rule that lets a new character have them.
const LATER: [(&str, Rule); 5] = [
    ("Greyware", Rule::GreyAtCreation),
    ("Omegaware", Rule::OmegaAtCreation),
    ("Betaware", Rule::BetaAtCreation),
    ("Deltaware", Rule::DeltaAtCreation),
    ("Gammaware", Rule::GammaAtCreation),
];

fn later_grades(items: &[OwnedItem], rules: Rules, out: &mut Vec<Said>) {
    for item in items {
        let grade = item.grade.as_ref().map_or("", |g| g.name.as_str());
        let mut later = LATER.iter();
        if later.any(|(name, rule)| grade.contains(name) && !rules.on(*rule)) {
            out.push(say!(
                "{name}: a new character can't have {grade}",
                name = name(&item.kind, &item.name),
                grade = name("cyberware/grades", grade)
            ));
        }
        later_grades(&item.children, rules, out);
    }
}

/// What a new character has that it couldn't get, once qualities are counted.
pub fn problems(draft: &CharacterDraft) -> Vec<Said> {
    let edition = draft.edition;
    let limit = limit(draft);
    if edition == Edition::SR6 {
        let found = sr6_gear::availability::problems(&draft.items, limit);
        return found.into_iter().map(Said::untranslated).collect();
    }
    let (mut entries, mut out) = (vec![], vec![]);
    gather(&draft.items, None, None, edition, &mut entries, &mut out);
    if edition == Edition::SR5 {
        later_grades(&draft.items, draft.rules(), &mut out);
    }
    entries.retain(|e| e.availability > limit);
    entries.sort_by_key(|e| e.availability);
    // Places for restricted gear, smallest first, so that each goes to what needs it least.
    let effects = effects(draft);
    let places = effects.iter();
    let places = places.filter(|e| e.kind == EffectKind::RestrictedGear);
    let mut places: Vec<(f64, f64)> = places.map(|e| (e.value, e.aug)).collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    for mut entry in entries {
        for (highest, left) in &mut places {
            // SR4 puts no ceiling on it.
            if edition == Edition::SR4 || *highest >= entry.availability as f64 {
                let used = left.min(entry.amount);
                *left -= used;
                entry.amount -= used;
            }
        }
        if entry.amount > 0.0 {
            out.push(say!(
                "{thing} has availability {availability}; a new character can have up to {limit}",
                thing = &entry.label,
                availability = entry.availability.to_string(),
                limit
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{items::Grade, qualities::Quality};
    use serde_json::json;

    fn item(kind: &str, avail: &str, rating: i32) -> OwnedItem {
        OwnedItem {
            name: "Thing".to_string(),
            kind: kind.to_string(),
            rating,
            quantity: 1.0,
            data: json!({"avail": avail}),
            ..Default::default()
        }
    }

    fn text(item: &OwnedItem) -> String {
        shown(total(item, None, None, Edition::SR5).unwrap())
    }

    #[test]
    fn grades_and_parts_change_it() {
        let mut arm = item("cyberware/cyberwares", "(Rating * 3)R", 2);
        assert_eq!(text(&arm), "6R");
        arm.grade = Some(Grade {
            avail: 4,
            ..Default::default()
        });
        assert_eq!(text(&arm), "10R");
        let part = |avail| item("cyberware/cyberwares", avail, 1);
        arm.children = vec![part("+2"), part("9F")];
        assert_eq!(text(&arm), "12F");
        arm.children.pop();
        arm.children[0].included = true;
        assert_eq!(text(&arm), "10R");
        arm.grade.as_mut().unwrap().avail = -20;
        assert_eq!(text(&arm), "0R");
        assert_eq!(text(&item("bioware/biowares", "12R or Gear", 0)), "12R");
        assert_eq!(text(&item("vehicles/vehicles", "24FF", 0)), "24F");
    }

    #[test]
    fn sr4_software_gets_rarer_by_rating() {
        let mut program = item("gear/gears", "0", 3);
        program.data = json!({"avail": "0", "avail3": "2", "avail6": "4", "avail10": "8R"});
        assert_eq!(text(&program), "2");
        program.rating = 6;
        assert_eq!(text(&program), "4");
        program.rating = 7;
        assert_eq!(text(&program), "8R");
    }

    fn draft(edition: Edition, bonuses: &[Value], items: Vec<OwnedItem>) -> CharacterDraft {
        let mut draft = base(edition).as_draft();
        draft.qualities = (bonuses.iter())
            .map(|bonus| Quality {
                data: Some(json!({ "bonus": bonus })),
                ..Default::default()
            })
            .collect();
        draft.items = items;
        draft
    }

    #[test]
    fn restricted_gear_covers_the_least_it_can() {
        let gear = |avail, quantity| OwnedItem {
            quantity,
            ..item("gear/gears", avail, 0)
        };
        let count =
            |edition, bonuses: &[Value], items| problems(&draft(edition, bonuses, items)).len();
        let one = json!({"restrictedgear": {"amount": "1", "availability": "24"}});
        let sr5 = |bonuses: &[Value], items| count(Edition::SR5, bonuses, items);
        assert_eq!(sr5(&[], vec![gear("12R", 5.0)]), 0);
        assert_eq!(sr5(&[], vec![gear("13", 1.0)]), 1);
        assert_eq!(sr5(std::slice::from_ref(&one), vec![gear("24F", 1.0)]), 0);
        assert_eq!(sr5(std::slice::from_ref(&one), vec![gear("25F", 1.0)]), 1);
        assert_eq!(sr5(std::slice::from_ref(&one), vec![gear("13", 2.0)]), 1);
        assert_eq!(sr5(&[one.clone(), one], vec![gear("13", 2.0)]), 0);
        let two = json!({"restricteditemcount": "2"});
        let many = vec![gear("30F", 10.0), gear("20", 1.0)];
        assert_eq!(count(Edition::SR4, &[two], many.clone()), 0);
        assert_eq!(count(Edition::SR4, &[], many), 2);
    }

    #[test]
    fn parts_are_judged_by_themselves_unless_they_add_or_came_with_it() {
        let part = |avail, included| OwnedItem {
            included,
            ..item("weapons/accessories", avail, 0)
        };
        let mut gun = item("weapons/weapons", "10", 0);
        gun.children = vec![part("14F", false), part("20", true)];
        let found = problems(&draft(Edition::SR5, &[], vec![gun.clone()]));
        assert_eq!(
            found,
            ["Thing has availability 14; a new character can have up to 12"]
        );
        gun.children = vec![part("+3", false)];
        assert_eq!(problems(&draft(Edition::SR5, &[], vec![gun])).len(), 1);
    }

    #[test]
    fn a_mods_lowest_rating_can_follow_the_vehicle() {
        let mut drone = OwnedItem {
            id: "d".to_string(),
            kind: "vehicles/vehicles".to_string(),
            data: json!({"handling": "4", "avail": "6"}),
            ..Default::default()
        };
        drone.children = vec![OwnedItem {
            id: "m".to_string(),
            kind: "vehicles/mods".to_string(),
            rating: 5,
            data: json!({"minrating": "Handling + 1", "avail": "Rating * 2"}),
            ..Default::default()
        }];
        let part = total(&drone.children[0], Some(&drone), Some(&drone), Edition::SR5);
        assert_eq!(part.unwrap().value, 10);
        assert_eq!(total(&drone, None, None, Edition::SR5).unwrap().value, 6);
    }
}
