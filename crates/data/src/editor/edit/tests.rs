use super::*;
use crate::custom::About;
use crate::editor::tests::data;
use crate::layer::apply;
use tempfile::TempDir;

const ID: &str = "01234567-89ab-cdef-0123-456789abcdef";

struct Table {
    _dirs: (TempDir, TempDir),
    pool: SqlitePool,
    own: Own,
    edition: Edition,
}

async fn table(edition: Edition) -> Table {
    let (dir, pool) = data(edition).await;
    let place = tempfile::tempdir().unwrap();
    let own = Own::new(place.path().join("own"));
    let about = About {
        name: "Ours".to_string(),
        ..Default::default()
    };
    own.make(ID, edition, &about).unwrap();
    Table {
        _dirs: (dir, place),
        pool,
        own,
        edition,
    }
}

impl Table {
    async fn put(&self, kind: &str, data: Value) {
        let (name, id) = identify(kind, &data).unwrap();
        let put = crate::catalog::entry(kind, id, name, data);
        let mut db = self.pool.acquire().await.unwrap();
        apply(&mut db, self.edition, &Change::Put(put))
            .await
            .unwrap();
    }

    async fn check(&self, work: &Work) -> Tried {
        let before = Report::default();
        check(&self.pool, self.edition, &self.own, &before, work)
            .await
            .unwrap()
    }

    async fn stops(&self, work: &Work) -> Vec<String> {
        self.check(work).await.checked.stops
    }

    async fn keep(&self, work: &Work) {
        let tried = self.check(work).await;
        assert_eq!(tried.checked.stops, Vec::<String>::new());
        tried.with.unwrap().draft.keep().unwrap();
    }

    fn entries(&self) -> Vec<Entry> {
        self.own.entries(ID).unwrap().0
    }
}

fn work(changes: Option<&str>, data: Value) -> Work {
    Work {
        folder: ID.to_string(),
        was: None,
        kind: "gear/gears".to_string(),
        changes: changes.map(str::to_string),
        data,
    }
}

#[tokio::test]
async fn the_form_is_learned_from_what_there_is() {
    let t = table(Edition::SR5).await;
    let shape = shape(&t.pool, t.edition, "gear/gears").await.unwrap();
    let fields: Vec<(&str, Holds, usize, usize)> = (shape.fields.iter())
        .map(|f| (f.name.as_str(), f.holds, f.share, f.examples.len()))
        .collect();
    assert_eq!(
        fields,
        [
            ("cost", Holds::Text, 100, 3),
            ("rating", Holds::Text, 100, 2),
            ("avail", Holds::Text, 33, 1),
            ("page", Holds::Text, 33, 1),
            ("source", Holds::Text, 33, 1),
        ]
    );
    let new = blank(&t.pool, t.edition, "gear/gears", "new")
        .await
        .unwrap();
    assert_eq!(
        new,
        json!({"id": "new", "name": "", "cost": "5", "rating": "0"})
    );
    let words = blank(&t.pool, t.edition, "gear/categories", "new").await;
    assert_eq!(words.unwrap(), json!(""));
    let old = one(&t.pool, t.edition, "gear/gears", "g1").await.unwrap();
    let copy = copied(old.unwrap().data, "new");
    assert_eq!(
        (&copy["id"], &copy["name"]),
        (&json!("new"), &json!("Big Rope"))
    );
    assert!(copy.get("source").is_none() && copy.get("bonus").is_some());
}

#[tokio::test]
async fn an_entry_is_checked_and_kept() {
    let t = table(Edition::SR5).await;
    let mut new = work(
        None,
        json!({"id": "n1", "name": "", "cost": "3", "rating": "0"}),
    );
    assert_eq!(t.stops(&new).await, ["Give it a name"]);
    new.data["name"] = json!("rope");
    assert!(t.stops(&new).await[0].contains("another rope"));
    new.data["name"] = json!("Net");
    new.data["bonus"] = json!({"composure": "2", "laserveins": "1"});
    let tried = t.check(&new).await;
    assert_eq!(tried.checked.stops, Vec::<String>::new());
    assert_eq!(tried.checked.meaning.does, ["Composure: +2 dice"]);
    assert_eq!(tried.checked.meaning.not.len(), 1);
    assert!(
        tried.checked.price.starts_with("3 nuyen"),
        "{}",
        tried.checked.price
    );
    assert!(t.entries().is_empty());
    t.keep(&new).await;
    // Edited later, its own name is no other one's.
    new.was = Some(t.entries().remove(0));
    new.data["cost"] = json!("Banana * 2");
    let tried = t.check(&new).await;
    assert!(
        tried.checked.notes.iter().any(|n| n.contains("Banana")),
        "{:?}",
        tried.checked
    );
    new.data["cost"] = json!("4");
    t.keep(&new).await;
    assert_eq!(t.entries().len(), 1);
    without(&t.pool, t.edition, &t.own, ID, &t.entries()[0])
        .await
        .unwrap();
    assert!(t.entries().is_empty());
}

#[tokio::test]
async fn an_entry_of_a_book_is_changed() {
    let t = table(Edition::SR5).await;
    let rope = one(&t.pool, t.edition, "gear/gears", "g2")
        .await
        .unwrap()
        .unwrap();
    let mut change = work(Some("g2"), rope.data);
    assert_eq!(t.stops(&change).await, ["Nothing is changed yet"]);
    // It is known by its id, so it can have another name.
    change.data["name"] = json!("Better Rope");
    t.keep(&change).await;
    let kept = t.entries().remove(0);
    assert!(!kept.adds);
    let (old, data) = opened(&t.pool, t.edition, &kept).await.unwrap();
    assert_eq!(
        (old.unwrap().id.as_str(), &data["name"]),
        ("g2", &json!("Better Rope"))
    );
}

#[tokio::test]
async fn sr4_entries_that_share_a_name_are_told_apart() {
    let t = table(Edition::SR4).await;
    let twin = |page: &str, cost: &str| json!({"name": "Twin", "page": page, "cost": cost});
    for (id, data) in [("twin", twin("1", "5")), ("twin~2", twin("2", "5"))] {
        let item = crate::catalog::entry("gear/gears", id.into(), "Twin".into(), data);
        let mut db = t.pool.acquire().await.unwrap();
        apply(&mut db, t.edition, &Change::Put(item)).await.unwrap();
    }
    t.keep(&work(Some("twin~2"), twin("2", "9"))).await;
    let kept = t.entries().remove(0);
    assert_eq!(kept.data["page"]["@isidnode"], "True");
    let (old, data) = opened(&t.pool, t.edition, &kept).await.unwrap();
    assert_eq!((old.unwrap().id.as_str(), data), ("twin~2", twin("2", "9")));
    // The first one needs no mark, but its name.
    let first = t.check(&work(Some("twin"), twin("1", "9"))).await;
    assert_eq!(first.with.unwrap().item.id, "twin");
    let renamed = json!({"name": "Single", "page": "1", "cost": "5"});
    assert!(t.stops(&work(Some("twin"), renamed)).await[0].contains("keeps its name"));
    assert!(t.stops(&work(Some("twin~2"), twin("7", "5"))).await[0].contains("several"));
}

#[tokio::test]
async fn sr6_says_what_it_cannot_read() {
    let t = table(Edition::SR6).await;
    t.put(
        "qualities/qualities",
        json!({"id": "q", "name": "Shy", "karma": "3"}),
    )
    .await;
    let shape = shape(&t.pool, t.edition, "qualities/qualities")
        .await
        .unwrap();
    assert_eq!(shape.fields[0].name, "karma");
    let mut odd = work(
        None,
        json!({"id": "n", "name": "Bold", "category": "Positive", "karma": "3",
            "bonuses": {"flight": 1}}),
    );
    odd.kind = "qualities/qualities".to_string();
    let checked = t.check(&odd).await.checked;
    assert!(
        !checked.stops.is_empty() || !checked.meaning.not.is_empty(),
        "{checked:?}"
    );
}
