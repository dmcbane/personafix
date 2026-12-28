pub mod condition;
mod critter;
pub mod details;
pub mod error;
pub mod export;
pub mod items;
mod made_up;
mod magic;
pub mod people;
mod resonance;
pub mod sr4;
pub mod sr5;
mod stacks;
pub mod tabletop;

/// Adds what couldn't be brought over to the character's notes.
pub(crate) fn with_left_out(notes: &str, left_out: &[String]) -> String {
    if left_out.is_empty() {
        return notes.to_string();
    }
    let gap = if notes.is_empty() { "" } else { "\n\n" };
    format!("{notes}{gap}{LEFT_OUT}{}", left_out.join("\n- "))
}

const LEFT_OUT: &str = "Not imported from Chummer:\n- ";

/// The player's own notes, without what an import added to them.
pub(crate) fn own_notes(notes: &str) -> String {
    let Some((before, after)) = notes.split_once(LEFT_OUT) else {
        return notes.to_string();
    };
    let own = after.lines().skip(1).skip_while(|l| l.starts_with("- "));
    let own = own.collect::<Vec<_>>().join("\n");
    [before.trim_end(), own.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_left_out_is_noted_once() {
        let left_out = ["a".to_string(), "b".to_string()];
        let noted = with_left_out("Mine", &left_out);
        assert_eq!(noted, "Mine\n\nNot imported from Chummer:\n- a\n- b");
        assert_eq!(own_notes(&noted), "Mine");
        assert_eq!(own_notes(&format!("{noted}\n\nLater")), "Mine\n\nLater");
        assert_eq!(own_notes(&with_left_out("", &left_out)), "");
        assert_eq!(with_left_out("Mine", &[]), "Mine");
    }
}
