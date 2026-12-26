//! Traditions, and the numbers that come from them. p. 128.

use super::data::rules;
use crate::engine::sr6::{ATTRIBUTES, attribute};
use crate::model::said::{self, Said};
use crate::model::{
    attributes::Attributes, character::CharacterBase, items::OwnedItem, magic::MagicTradition,
};
use crate::say;

pub const TRADITION: &str = "traditions/traditions";
pub const MENTOR: &str = "mentors/mentors";
pub const METAMAGIC: &str = "metamagic/metamagics";
pub const SPIRIT: &str = "traditions/spirits";
/// Made in play from a spell. The catalogue has none.
pub const PREPARATION: &str = "magic/preparations";

/// Kept with what the character owns, but nothing that is bought or carried.
pub fn is_magical(kind: &str) -> bool {
    [TRADITION, MENTOR, METAMAGIC, SPIRIT, PREPARATION].contains(&kind)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tradition {
    pub name: String,
    /// The Tradition Attribute's name and rating.
    pub attribute: String,
    pub rating: i32,
    pub willpower: i32,
}

impl Tradition {
    /// Dice to resist drain.
    pub fn drain(&self) -> i32 {
        self.willpower + self.rating
    }
}

/// None: the character follows none.
pub fn of(items: &[OwnedItem], a: &Attributes) -> Result<Option<Tradition>, Said> {
    let Some(item) = items.iter().find(|i| i.kind == TRADITION) else {
        return Ok(None);
    };
    rules(Some(&item.data), &item.name)?;
    let code = item.data["traditionAttribute"].as_str().unwrap_or("");
    let known = ATTRIBUTES.iter().find(|a| a.1 == code);
    let rating = known.and_then(|known| attribute(a, known.0));
    let (Some(known), Some(rating)) = (known, rating) else {
        return Err(say!(
            "{name}: the data doesn't say which attribute it uses",
            name = said::name(&item.kind, &item.name)
        ));
    };
    Ok(Some(Tradition {
        name: item.name.clone(),
        attribute: known.2.to_string(),
        rating: rating.into(),
        willpower: a.willpower.into(),
    }))
}

pub fn problems(base: &CharacterBase) -> Vec<Said> {
    use MagicTradition::*;
    let mut out = vec![];
    let awakened = base.magic_tradition.filter(|t| *t != Technomancer);
    if let Some(item) = base.items.iter().find(|i| is_magical(&i.kind))
        && awakened.is_none()
    {
        out.push(say!(
            "{name} is only for the Awakened",
            name = said::name(&item.kind, &item.name)
        ));
    }
    let own = base.items.iter().filter(|i| i.kind == TRADITION).count();
    if own > 1 {
        out.push(say!("Only one tradition can be followed"));
    }
    // Adepts do without.
    if own == 0 && awakened.is_some_and(|t| t != Adept) {
        out.push(say!("Choose a tradition"));
    }
    out.extend(of(&base.items, &base.attributes).err());
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::edition::Edition;
    use serde_json::{Value, json};

    pub(crate) fn belief(data: Value) -> OwnedItem {
        OwnedItem {
            kind: TRADITION.to_string(),
            name: "Teapotism".to_string(),
            data,
            ..Default::default()
        }
    }

    #[test]
    fn a_tradition_has_an_attribute() {
        let mut a = base(Edition::SR6).attributes;
        (a.willpower, a.intuition) = (4, 7);
        assert_eq!(of(&[], &a), Ok(None));
        let teapots = belief(json!({"traditionAttribute": "INT"}));
        let found = of(&[teapots], &a).unwrap().unwrap();
        assert_eq!((found.attribute.as_str(), found.drain()), ("Intuition", 11));
        assert!(of(&[belief(json!({}))], &a).is_err());
    }

    #[test]
    fn magicians_need_one_tradition() {
        let mut c = base(Edition::SR6);
        let teapots = || belief(json!({"traditionAttribute": "INT"}));
        assert!(problems(&c).is_empty());
        c.magic_tradition = Some(MagicTradition::Adept);
        assert!(problems(&c).is_empty());
        c.magic_tradition = Some(MagicTradition::Magician);
        assert_eq!(problems(&c), ["Choose a tradition"]);
        c.items = vec![teapots()];
        assert!(problems(&c).is_empty());
        c.items.push(teapots());
        assert_eq!(problems(&c).len(), 1);
        c.items.pop();
        c.magic_tradition = None;
        assert_eq!(problems(&c), ["Teapotism is only for the Awakened"]);
    }
}
