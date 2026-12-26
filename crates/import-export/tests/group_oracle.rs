//! Magical groups, options of complex forms and stacked foci, which no sample has: added to saved characters,
//! exported and read again.

mod common;

use personafix_core::model::{edition::Edition, items::OwnedItem, magic::FormOption};
use personafix_import_export::{
    export::{people::Career, sr4::export_sr4, sr5::export_sr5},
    sr4, sr5,
};

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn groups_and_options_survive_an_export() {
    let pool = common::pool().await;
    let mut saves = common::sr4_saves("").await.into_iter();
    let mut base = saves.find(|s| !s.2.complex_forms.is_empty()).unwrap().2;
    assert_eq!(base.edition, Edition::SR4);
    let option = |name: &str, rating, most| FormOption {
        name: name.to_string(),
        rating,
        most,
        source: "UN".to_string(),
        page: "116".to_string(),
    };
    let options = vec![option("Area", 0, 0), option("Armor Piercing", 2, 3)];
    base.complex_forms[0].options = options.clone();
    base.purchases.group_member = true;
    base.items.push(stack());
    let career = Career::default();
    let xml = export_sr4(
        &base,
        &Default::default(),
        &career,
        &Default::default(),
        &pool,
    )
    .await;
    let xml = xml.unwrap().xml;
    let file = std::env::temp_dir().join(format!("group-{}.chum", std::process::id()));
    std::fs::write(&file, &xml).unwrap();
    let read = sr4::parse_file(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let again = sr4::import_sr4(&read, &pool, "c", "id").await.unwrap();
    assert_eq!(again.complex_forms[0].options, options);
    assert!(again.purchases.group_member);
    check_stack(&again.items);

    let (.., mut base) = common::sr5_saves().await.remove(0);
    base.items.push(stack());
    for member in [true, false] {
        base.purchases.group_member = member;
        let xml = export_sr5(&base, &pool).await.unwrap();
        let read = sr5::parse_str(&xml).unwrap();
        let again = sr5::map::import_sr5(&read, &pool, "c", "id").await;
        let again = again.unwrap();
        assert_eq!(again.purchases.group_member, member);
        check_stack(&again.items);
    }
}

fn stack() -> OwnedItem {
    let focus = |id: &str, name: &str, rating, children| OwnedItem {
        id: id.to_string(),
        kind: "gear/gears".to_string(),
        name: name.to_string(),
        rating,
        data: serde_json::json!({"category": "Foci", "cost": "Rating * 100"}),
        children,
        ..Default::default()
    };
    let second = focus(
        "8b2c0f0e-0000-4000-8000-000000000002",
        "Banishing Focus",
        1,
        vec![],
    );
    let mut first = focus(STACK, "Centering Focus", 2, vec![second]);
    first.bonded = true;
    first
}

const STACK: &str = "8b2c0f0e-0000-4000-8000-000000000001";

fn check_stack(items: &[OwnedItem]) {
    let first = items.iter().find(|i| i.id == STACK).unwrap();
    let second = &first.children[0];
    assert_eq!(
        (first.name.as_str(), first.rating, first.bonded),
        ("Centering Focus", 2, true)
    );
    assert_eq!(
        (second.name.as_str(), second.rating),
        ("Banishing Focus", 1)
    );
    assert!(!items.iter().any(|i| i.name.starts_with("Stacked Focus")));
}
