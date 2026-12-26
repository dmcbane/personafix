//! What a character has from books its table doesn't use. It keeps all of that.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::model::{character::CharacterBase, items::OwnedItem, qualities::GRANTED};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OtherBook {
    pub name: String,
    /// The book's code.
    pub source: String,
}

/// By name, each once.
pub fn others(base: &CharacterBase) -> Vec<OtherBook> {
    let Some(house) = base.build.as_ref().map(|b| &b.house) else {
        return vec![];
    };
    if house.books.is_none() {
        return vec![];
    }
    let core = base.edition.to_string();
    let mut out = vec![];
    let mut see = |name: &str, source: &str| {
        if source != core && !house.uses_book(source) {
            out.push(OtherBook {
                name: name.to_string(),
                source: source.to_string(),
            });
        }
    };
    fn items(all: &[OwnedItem], see: &mut impl FnMut(&str, &str)) {
        // What comes with something else is no choice of its own.
        for item in all.iter().filter(|i| !i.included) {
            see(&item.name, item.field("source"));
            items(&item.children, see);
        }
    }
    items(&base.items, &mut see);
    let own = |id: &str| !id.starts_with(GRANTED);
    base.qualities
        .iter()
        .filter(|q| own(&q.id))
        .for_each(|q| see(&q.name, &q.source));
    base.spells
        .iter()
        .filter(|s| own(&s.id))
        .for_each(|s| see(&s.name, &s.source));
    base.adept_powers
        .iter()
        .filter(|p| own(&p.id))
        .for_each(|p| see(&p.name, &p.source));
    base.complex_forms
        .iter()
        .for_each(|f| see(&f.name, &f.source));
    base.purchases
        .life_modules
        .iter()
        .for_each(|m| see(&m.name, &m.source));
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::sheet::tests::base;
    use crate::model::{build::BuildSettings, edition::Edition, qualities::Quality};
    use serde_json::json;

    #[test]
    fn names_what_is_from_a_book_that_is_not_in_use() {
        let mut c = base(Edition::SR5);
        let item = |name: &str, source: &str| OwnedItem {
            name: name.to_string(),
            data: json!({ "source": source }),
            ..Default::default()
        };
        let mut bag = item("Bag", "SR5");
        bag.children = vec![item("Torch", "FAR"), item("Strap", "FAR")];
        bag.children[1].included = true;
        c.items = vec![bag, item("Home-made", "")];
        c.qualities = vec![Quality {
            name: "Lucky".to_string(),
            source: "NEAR".to_string(),
            ..Default::default()
        }];
        c.build = Some(BuildSettings::standard(Edition::SR5));
        assert_eq!(others(&c), []);
        c.build.as_mut().unwrap().house.books = Some(vec!["NEAR".to_string()]);
        let names: Vec<_> = others(&c).into_iter().map(|o| o.name).collect();
        assert_eq!(names, ["Torch"]);
    }
}
