//! What Chummer let its sample characters fit in their belongings must fit by our count too.

mod common;

use common::{sr4_saves, sr5_saves};
use personafix_core::engine::fit;

#[tokio::test]
#[ignore = "needs vendor/ and game_data.db"]
async fn everything_in_the_samples_fits() {
    let mut wrong = vec![];
    let mut parts = 0;
    let (sr4, sr5) = (sr4_saves("").await, sr5_saves().await);
    for (file, _, base) in sr4.into_iter().chain(sr5) {
        parts += base.items.iter().map(|i| i.children.len()).sum::<usize>();
        for problem in fit::problems(&base.items, base.edition) {
            wrong.push(format!("{file}: {problem}"));
        }
    }
    assert!(parts > 1000, "{parts}");
    // These NPCs are saved with more than fits, by the numbers in their own files.
    let overloaded = wrong.len();
    wrong.retain(|w| !w.starts_with("10 Mercs/"));
    assert_eq!(overloaded - wrong.len(), 14);
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}
