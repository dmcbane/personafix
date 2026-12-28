//! Essence: what augmentations and qualities take of it, and the Magic or Resonance that goes with
//! it. All amounts are in hundredths.

use std::collections::BTreeMap;

use serde_json::Value;

use super::natural_magic;
use super::{
    effects::{Effect, EffectKind, Support},
    expr, sheet, sr6_gear,
};
use crate::model::rule_table::Rule;
use crate::model::{
    augmentations::{Augmentation, AugmentationGrade, AugmentationType, Essence},
    character::{CharacterBase, CharacterDraft},
    edition::Edition,
    items::OwnedItem,
};

/// What is left of a character's Essence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Left {
    pub essence: Essence,
    /// Points of Magic and of Resonance lost with it.
    pub magic_loss: u8,
    pub resonance_loss: u8,
}

/// What tags about Essence do: the kind of effect, what it's about, and what one of its value is
/// worth.
fn meaning(tag: &str, edition: Edition) -> Option<(EffectKind, &'static str, f64)> {
    use EffectKind::*;
    Some(match (tag, edition) {
        ("cyberwareessmultiplier", _) => (WareEssence, "cyberware", 1.0),
        ("biowareessmultiplier", _) => (WareEssence, "bioware", 1.0),
        ("basicbiowareessmultiplier", Edition::SR4) => (WareEssence, "basic bioware", 1.0),
        ("cyborgessence", Edition::SR4) => (CyborgEssence, "", 1.0),
        ("sensitivesystem", Edition::SR4) => (WareEssenceTotal, "cyberware", 1.0),
        (_, Edition::SR4) => return None,
        ("genetechessmultiplier", _) => (WareEssence, "genetech", 1.0),
        ("cyberwaretotalessmultiplier", _) => (WareEssenceTotal, "cyberware", 1.0),
        ("essencepenalty", _) => (Essence, "", 100.0),
        ("essencepenaltyt100", _) => (Essence, "", 1.0),
        ("essencepenaltymagonlyt100", _) => (Essence, "MAG", 1.0),
        ("essencemax", _) => (EssenceMaximum, "", 100.0),
        ("specialattburnmultiplier", _) => (SpecialBurn, "", 1.0),
        ("prototypetranshuman", _) => (FreeBioware, "", 100.0),
        _ => return None,
    })
}

pub fn support(tag: &str, edition: Edition) -> Option<Support> {
    meaning(tag, edition).map(|_| Support::Applied)
}

/// The effect of a tag about Essence whose number is given.
pub fn effect(tag: &str, edition: Edition, number: f64) -> Option<Effect> {
    let (kind, name, worth) = meaning(tag, edition)?;
    let number = match tag {
        "sensitivesystem" => 200.0,
        _ => number,
    };
    Some(Effect::new(kind, name, number * worth))
}

/// Something installed.
struct Ware {
    cyberware: bool,
    essence: f64,
    /// Percent its grade makes of the cost. None: it has no grade.
    grade: Option<f64>,
    category: String,
    suite: bool,
    /// Percent off.
    discount: f64,
    prototype: Option<bool>,
    /// SR5: put in after Adapsin, at a grade that doesn't count it.
    adapted: bool,
}

impl Ware {
    fn from_old(a: &Augmentation, edition: Edition) -> Self {
        let grade = a.grade_percent.unwrap_or(match a.grade {
            AugmentationGrade::Standard => 100,
            AugmentationGrade::Alpha => 80,
            AugmentationGrade::Beta => 70,
            AugmentationGrade::Delta => 50,
            AugmentationGrade::Used if edition == Edition::SR4 => 120,
            AugmentationGrade::Used => 125,
        });
        Ware {
            cyberware: a.augmentation_type == AugmentationType::Cyberware,
            essence: f64::from(a.essence_cost),
            grade: (!a.ungraded).then_some(f64::from(grade)),
            category: String::new(),
            suite: false,
            discount: 0.0,
            prototype: a.prototype,
            adapted: false,
        }
    }

    fn from_item(item: &OwnedItem, grade: Option<f64>) -> Self {
        let number = |field: &str| {
            let vars = [("Rating", f64::from(item.rating)), ("MinRating", 1.0)];
            // Text that isn't a formula is reported with the item's other problems.
            expr::evaluate(item.field(field), &vars).unwrap_or(0.0)
        };
        Ware {
            cyberware: item.file() == "cyberware",
            essence: number("ess") * 100.0,
            grade,
            category: item.field("category").to_string(),
            suite: item.field("suite") == "True",
            discount: number("essdiscount"),
            prototype: item.prototype,
            adapted: false,
        }
    }

    fn genetic(&self) -> bool {
        self.category.starts_with("Genetech") || self.category == "Genetic Infusions"
    }

    /// SR5: a quality that pays for bioware can pay for it.
    fn covered(&self) -> bool {
        !self.cyberware && self.grade.is_some() && self.prototype != Some(false)
    }

    /// What it costs in hundredths, rounded to so many decimals of a point.
    fn cost(&self, effects: &[Effect], edition: Edition, decimals: i32) -> f64 {
        let own = if self.cyberware {
            "cyberware"
        } else {
            "bioware"
        };
        let of = |kind: EffectKind, name: &'static str| {
            let all = effects.iter().filter(move |e| e.kind == kind);
            all.filter(move |e| e.name == name).map(|e| e.value)
        };
        let off = |name| {
            of(EffectKind::WareEssence, name)
                .map(|v| v - 100.0)
                .sum::<f64>()
        };
        let total: f64 = of(EffectKind::WareEssenceTotal, own)
            .map(|v| v / 100.0)
            .product();
        let suite = if self.suite { 10.0 } else { 0.0 };
        let percent = if edition == Edition::SR4 {
            let mut percent = self.grade.unwrap_or(100.0) - suite - self.discount;
            if !self.genetic() {
                percent += off(own);
            }
            if self.category == "Basic" {
                percent += off("basic bioware");
            }
            percent * total
        } else if let Some(grade) = self.grade {
            let adapsin = if self.adapted { 0.9 } else { 1.0 };
            (grade + off(own) - suite) * total * adapsin * (1.0 - self.discount / 100.0)
        } else if !self.cyberware {
            100.0 + off("genetech")
        } else {
            100.0
        };
        let step = 10f64.powi(2 - decimals);
        round(self.essence * percent.max(0.0) / 100.0 / step) * step
    }
}

fn round(hundredths: f64) -> f64 {
    (hundredths + 1e-6).round()
}

/// An item's own Essence, and that of the parts whose cost comes on top.
fn installed(item: &OwnedItem, edition: Edition, out: &mut Vec<Ware>) {
    let grade = item.grade.as_ref().map(|g| g.essence * 100.0);
    out.push(Ware::from_item(item, grade));
    if edition == Edition::SR4 {
        return;
    }
    for part in &item.children {
        // An empty tag in the game data; character files say "True" or "False".
        let on_top = part.data.get("addtoparentess");
        if part.is_ware() && on_top.is_some_and(|v| v != "False") {
            let own = part.grade.as_ref().map(|g| g.essence * 100.0);
            out.push(Ware::from_item(part, own.or(grade)));
        }
    }
}

/// Qualities of characters from before their game data was kept with them.
fn by_name(quality: &str) -> &'static [(&'static str, f64)] {
    match quality {
        // Older data misspells it.
        "Biocompatibility (Cyberware)" | "Biocompatability (Cyberware)" => {
            &[("cyberwareessmultiplier", 90.0)]
        }
        "Biocompatibility (Bioware)" | "Biocompatability (Bioware)" => {
            &[("biowareessmultiplier", 90.0)]
        }
        "'Ware Intolerance" => &[
            ("cyberwareessmultiplier", 120.0),
            ("biowareessmultiplier", 120.0),
        ],
        "Sensitive System" => &[
            ("cyberwaretotalessmultiplier", 200.0),
            ("sensitivesystem", 200.0),
        ],
        "Prototype Transhuman" => &[("prototypetranshuman", 1.0)],
        _ => &[],
    }
}

fn effects(base: &CharacterBase) -> Vec<Effect> {
    let edition = base.edition;
    let wanted = |tag: &str, node: &Value| {
        meaning(tag, edition).is_some()
            || tag == "cyberadeptdaemon"
            || (tag == "specificattribute" && node["name"] == "ESS")
    };
    let mut out = sheet::effects_of(base, &wanted);
    let unsaid = |data: &Value| data.get("bonus").is_none();
    let old = base.qualities.iter();
    let old = old.filter(|q| q.data.as_ref().is_none_or(unsaid));
    for (tag, number) in old.flat_map(|q| by_name(&q.name)) {
        out.extend(effect(tag, edition, *number));
    }
    out
}

/// All that is installed, with the id of the item it belongs to.
fn wares(base: &CharacterBase) -> Vec<(&str, Ware)> {
    let edition = base.edition;
    let old = base.augmentations.iter();
    let mut out: Vec<_> = old
        .map(|a| (a.id.as_str(), Ware::from_old(a, edition)))
        .collect();
    let mut adapsin = false;
    for item in base.items.iter().filter(|i| i.is_ware()) {
        let mut own = vec![];
        installed(item, edition, &mut own);
        // Grades with Adapsin in their name have it in their numbers.
        let plain = !item
            .grade
            .as_ref()
            .is_some_and(|g| g.name.contains("Adapsin"));
        for mut ware in own {
            ware.adapted = adapsin && plain && ware.cyberware;
            out.push((item.id.as_str(), ware));
        }
        adapsin |= item.name == "Adapsin";
    }
    out
}

/// SR5: what each augmentation takes from the character, in hundredths, with that of its parts
/// and without what a quality pays for.
pub fn paid(base: &CharacterBase) -> BTreeMap<String, i32> {
    let edition = base.edition;
    let effects = effects(base);
    let decimals = base.rules().get(Rule::EssenceDecimals);
    let free = effects.iter().filter(|e| e.kind == EffectKind::FreeBioware);
    let mut free: f64 = free.map(|e| e.value).sum();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for (id, ware) in wares(base) {
        let mut cost = ware.cost(&effects, edition, decimals);
        if ware.covered() {
            let part = cost.min(free);
            free -= part;
            cost -= part;
        }
        *out.entry(id.to_string()).or_default() += cost;
    }
    out.into_iter()
        .map(|(id, cost)| (id, round(cost) as i32))
        .collect()
}

pub fn of(base: &CharacterBase) -> Left {
    let edition = base.edition;
    if edition == Edition::SR6 {
        return sr6_gear::essence::of(base);
    }
    let effects = effects(base);
    let sum = |kind: EffectKind, name: &str| -> f64 {
        let all = effects.iter().filter(|e| e.kind == kind && e.name == name);
        all.map(|e| e.value).sum()
    };
    let wares: Vec<Ware> = wares(base).into_iter().map(|(_, w)| w).collect();
    let decimals = base.rules().get(Rule::EssenceDecimals);
    let cost = |w: &&Ware| w.cost(&effects, edition, decimals);
    let total = |cyberware: bool| -> f64 {
        let kind = wares.iter().filter(|w| w.cyberware == cyberware);
        kind.map(|w| cost(&w)).sum()
    };
    let (cyberware, mut bioware) = (total(true), total(false));
    let hole = f64::from(base.essence_hole);
    // One that is lower from the start takes no Magic.
    let full = f64::from(base.attributes.essence) + sum(EffectKind::EssenceMaximum, "");
    let cyborg = effects.iter().any(|e| e.kind == EffectKind::CyborgEssence);

    if edition == Edition::SR4 {
        // The smaller of the two totals counts half.
        let used = cyberware.max(bioware) + cyberware.min(bioware) / 2.0;
        let natural = effects.iter().filter(|e| e.kind == EffectKind::Attribute);
        let value: f64 = natural.clone().map(|e| e.value * 100.0).sum();
        let maximum: f64 = natural.map(|e| e.max * 100.0).sum();
        let left = if cyborg {
            10.0
        } else {
            full + value - used - hole
        };
        let whole = (round(left) / 100.0).floor() * 100.0;
        let loss = points(full + maximum - whole);
        return Left {
            essence: Essence(round(left) as i32),
            magic_loss: loss,
            resonance_loss: loss,
        };
    }

    let free = sum(EffectKind::FreeBioware, "");
    if free > 0.0 {
        // The first point of graded bioware, or as much as is marked to be.
        let covered = wares.iter().filter(|w| w.covered());
        let covered: f64 = covered.map(|w| cost(&w)).sum();
        bioware -= covered.min(free);
    }
    let left = full + sum(EffectKind::Essence, "") - cyberware - bioware - hole;
    let burn = effects.iter().filter(|e| e.kind == EffectKind::SpecialBurn);
    let burn = 1.0 + burn.map(|e| e.value / 100.0 - 1.0).sum::<f64>();
    let loss = |only: &str, left: f64| {
        let lost = (full - left - sum(EffectKind::Essence, only)) * burn;
        points(lost)
    };
    let resonance_loss = loss("RES", left);
    let spared = natural_magic::dormant(base).map_or(0.0, |n| n.essence.into());
    let mut recovers = effects.iter();
    let back = match recovers.any(|e| e.kind == EffectKind::ResonanceRecovery)
        && base.rules().get(Rule::CyberadeptRecovers) != 0
    {
        // Half the grade of submersion, but no more than the cyberware took.
        true => {
            let from_cyberware = resonance_loss - loss("RES", left + cyberware);
            from_cyberware.min(base.purchases.submersions.len().div_ceil(2) as u8)
        }
        false => 0,
    };
    Left {
        essence: Essence(round(left) as i32),
        // What brought natural Magic doesn't take it away again.
        magic_loss: loss("MAG", left + spared),
        resonance_loss: resonance_loss - back,
    }
}

/// SR4: what a character's kind changes of the Essence it starts with, as for the Infected.
pub fn by_nature(base: &CharacterBase) -> i32 {
    let effects = match base.edition {
        Edition::SR4 => effects(base),
        _ => return 0,
    };
    let own = effects.iter().filter(|e| e.kind == EffectKind::Attribute);
    round(own.map(|e| e.max * 100.0).sum()) as i32
}

/// A point for each hundred, or part of one.
fn points(lost: f64) -> u8 {
    ((lost - 1e-6).max(0.0) / 100.0).ceil() as u8
}

impl CharacterBase {
    pub fn essence(&self) -> Left {
        of(self)
    }
}

impl CharacterDraft {
    pub fn essence(&self) -> Left {
        of(&self.as_base())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{items::Grade, qualities::Quality};
    use serde_json::json;

    fn ware(kind: &str, ess: &str, grade: Option<f64>, more: Value) -> OwnedItem {
        let mut data = json!({"ess": ess});
        for (key, value) in more.as_object().unwrap() {
            data[key] = value.clone();
        }
        OwnedItem {
            id: ess.to_string(),
            kind: kind.to_string(),
            name: "Ware".to_string(),
            data,
            grade: grade.map(|essence| Grade {
                essence,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    const CYBER: &str = "cyberware/cyberwares";
    const BIO: &str = "bioware/biowares";

    fn left(edition: Edition, bonus: Value, items: Vec<OwnedItem>) -> (i32, u8, u8) {
        let mut base = base(edition);
        base.qualities = vec![Quality {
            data: Some(json!({ "bonus": bonus })),
            ..Default::default()
        }];
        base.items = items;
        let left = of(&base);
        (left.essence.0, left.magic_loss, left.resonance_loss)
    }

    /// What each took explains what is left, whatever qualities change it.
    #[test]
    fn each_augmentation_says_what_it_took() {
        let mut base = base(Edition::SR5);
        base.qualities = vec![Quality {
            data: Some(json!({"bonus": {
                "cyberwareessmultiplier": "90",
                "prototypetranshuman": "1",
            }})),
            ..Default::default()
        }];
        let mut limb = ware(CYBER, "1", Some(1.0), json!({}));
        limb.children = vec![ware(CYBER, "0.5", None, json!({"addtoparentess": null}))];
        base.items = vec![
            limb,
            ware(BIO, "0.7", Some(1.0), json!({})),
            ware(BIO, "0.6", Some(1.0), json!({})),
        ];
        let paid = paid(&base);
        let paid: Vec<_> = paid.iter().map(|(id, cost)| (id.as_str(), *cost)).collect();
        assert_eq!(paid, [("0.6", 30), ("0.7", 0), ("1", 135)]);
        assert_eq!(of(&base).essence.0, 600 - 30 - 135);
    }

    #[test]
    fn sr4_qualities_and_packages_change_the_cost() {
        let cost = |bonus: Value, item: OwnedItem| 600 - left(Edition::SR4, bonus, vec![item]).0;
        let arm = |more| ware(CYBER, "1", Some(1.0), more);
        assert_eq!(cost(json!({}), arm(json!({}))), 100);
        assert_eq!(
            cost(json!({"cyberwareessmultiplier": "90"}), arm(json!({}))),
            90
        );
        assert_eq!(cost(json!({"sensitivesystem": ""}), arm(json!({}))), 200);
        assert_eq!(cost(json!({}), arm(json!({"suite": "True"}))), 90);
        let gland = |category: &str| ware(BIO, "0.5", Some(1.0), json!({"category": category}));
        let basic = || json!({"basicbiowareessmultiplier": "50"});
        assert_eq!(cost(basic(), gland("Basic")), 25);
        assert_eq!(cost(basic(), gland("Cultured")), 50);
        let less = || json!({"biowareessmultiplier": "90"});
        assert_eq!(cost(less(), gland("Cultured")), 45);
        assert_eq!(cost(less(), gland("Genetech: Transgenics")), 50);
    }

    #[test]
    fn sr4_essence_that_was_never_there_takes_no_magic() {
        let infected = json!({"specificattribute": {"name": "ESS", "max": "-1", "val": "-1"}});
        assert_eq!(left(Edition::SR4, infected, vec![]), (500, 0, 0));
        let burnout = json!({"specificattribute": {"name": "ESS", "val": "-1"}});
        assert_eq!(left(Edition::SR4, burnout, vec![]), (500, 1, 1));
        let jar = ware(
            CYBER,
            "0",
            Some(1.0),
            json!({"bonus": {"cyborgessence": ""}}),
        );
        assert_eq!(left(Edition::SR4, json!({}), vec![jar]), (10, 6, 6));
    }

    #[test]
    fn sr5_essence_can_have_a_lower_maximum() {
        let fragmented = || json!({"essencemax": "-1"});
        assert_eq!(left(Edition::SR5, fragmented(), vec![]), (500, 0, 0));
        let arm = ware(CYBER, "1", Some(1.0), json!({}));
        assert_eq!(left(Edition::SR5, fragmented(), vec![arm]), (400, 1, 1));
    }

    #[test]
    fn sr5_penalties_can_spare_magic() {
        let infected = json!({"essencepenalty": "-1"});
        assert_eq!(left(Edition::SR5, infected, vec![]), (500, 1, 1));
        let crystal = json!({"essencepenaltyt100": "-50", "essencepenaltymagonlyt100": "50"});
        assert_eq!(left(Edition::SR5, crystal, vec![]), (550, 0, 1));
        let arm = ware(CYBER, "3", Some(1.0), json!({}));
        let slow = json!({"specialattburnmultiplier": "20"});
        assert_eq!(left(Edition::SR5, slow, vec![arm]), (300, 1, 1));
    }

    #[test]
    fn sr5_costs_are_rounded_once_everything_is_counted() {
        let arm = |ess, grade| ware(CYBER, ess, Some(grade), json!({}));
        let double = json!({"cyberwaretotalessmultiplier": "200"});
        // 0.05 at 70% is 0.035: twice that is 0.07, not 0.08.
        assert_eq!(left(Edition::SR5, double, vec![arm("0.05", 0.7)]).0, 593);
        // A grade made for Adapsin already has its tenth off.
        let mut adapsin = ware(BIO, "0.2", None, json!({"category": "Genetech"}));
        adapsin.name = "Adapsin".to_string();
        let mut adapted = arm("1", 0.7);
        adapted.grade.as_mut().unwrap().name = "Alphaware (Adapsin)".to_string();
        let both = vec![adapsin.clone(), adapted];
        assert_eq!(left(Edition::SR5, json!({}), both).0, 510);
        let older = vec![arm("1", 1.0), adapsin, arm("1", 1.0)];
        assert_eq!(left(Edition::SR5, json!({}), older).0, 600 - 100 - 20 - 90);
    }

    #[test]
    fn sr5_parts_count_only_if_they_say_so() {
        let mut arm = ware(CYBER, "1", Some(0.8), json!({}));
        arm.children = vec![
            ware(CYBER, "0.5", None, json!({})),
            ware(CYBER, "0.1", None, json!({"addtoparentess": ""})),
        ];
        assert_eq!(left(Edition::SR5, json!({}), vec![arm]).0, 600 - 80 - 8);
    }

    #[test]
    fn grades_and_the_smaller_half() {
        let both = |edition, cyber, grade, bio| {
            let items = vec![
                ware(CYBER, cyber, Some(grade), json!({})),
                ware(BIO, bio, Some(1.0), json!({})),
            ];
            left(edition, json!({}), items).0
        };
        assert_eq!(both(Edition::SR4, "0.5", 0.8, "0"), 560);
        assert_eq!(both(Edition::SR4, "2", 1.0, "1"), 350);
        assert_eq!(both(Edition::SR4, "1", 0.5, "2"), 375);
        assert_eq!(both(Edition::SR5, "2", 1.0, "1"), 300);
    }
}
