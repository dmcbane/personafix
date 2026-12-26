//! When a bonus counts, in words. The game data has some written out, others are keys such as
//! `LimitCondition_SkillsActiveSwimming`.

use crate::model::said::{Said, k, name, word};
use crate::say;

const LISTED: [&str; 158] = [
    k("all tests"),
    k("once"),
    k("Combat maneuvers"),
    k("Contractual"),
    k("Crack File"),
    k("Creating Foci"),
    k("Crowds of ten or more people"),
    k("Hiding in a crowd"),
    k("Hot-Sim"),
    k("Jumping"),
    k("Matters of life or death"),
    k("Meeting people the first time"),
    k("Not Urban"),
    k("Not against IC"),
    k("People who can smell you"),
    k("Physical Combat"),
    k("Polar"),
    k("Rural"),
    k("Stolen"),
    k("Threading Complex Forms in Hot-Sim"),
    k("Unknown Areas"),
    k("When in hosts"),
    k("When not looking your best"),
    k("With corporate personnel"),
    k("With non-combat personnel"),
    k("academic"),
    k("attrib skill INT"),
    k("attrib skill LOG"),
    k("attuned location"),
    k("avoid ultrasound"),
    k("bunker gear visible"),
    k("calm at emergency"),
    k("climate arctic"),
    k("climate chosen"),
    k("climate desert"),
    k("climate opposite"),
    k("climbing tests"),
    k("corporation members"),
    k("corporation visible"),
    k("cyberware balance tail"),
    k("cyberware cyberfins"),
    k("cyberware foot anchor"),
    k("cyberware hydraulic jacks"),
    k("cyberware monkey foot"),
    k("cyberware raptor foot"),
    k("cyberware snake fingers"),
    k("detect lies"),
    k("dim light matching pattern"),
    k("directing four vehicles"),
    k("directing vehicle"),
    k("disguise impersonation"),
    k("escape artist"),
    k("escape artist grapple loose"),
    k("escape restraints"),
    k("examine close active"),
    k("exclude fans gangers"),
    k("exclude intimidation"),
    k("exclude intimidation visible"),
    k("face not disguised"),
    k("favor target"),
    k("find food"),
    k("fine manipulation active"),
    k("first aid medicine"),
    k("gang visible"),
    k("gear autopicker"),
    k("gravity non earth"),
    k("gymnastics climbing"),
    k("harvest reagents"),
    k("hiding"),
    k("high speed"),
    k("identify by image"),
    k("identify sound"),
    k("in use"),
    k("intimidation"),
    k("intimidation visible"),
    k("jumped in"),
    k("jumped in per level"),
    k("juryrigging"),
    k("knockdown"),
    k("leadership"),
    k("matrix acquaintances"),
    k("megacorp"),
    k("naked stationary"),
    k("national language ranks"),
    k("navigation"),
    k("no flotation"),
    k("organization members"),
    k("outdoors daytime"),
    k("outside urban"),
    k("per exposed bio tattoo"),
    k("perception"),
    k("perception hearing"),
    k("perception scent"),
    k("perception spatial recognizer"),
    k("perception taste"),
    k("perception touch"),
    k("perception visual"),
    k("performance"),
    k("performance singing"),
    k("performance synthtrument"),
    k("pollutants"),
    k("public under authority"),
    k("public visible"),
    k("quality chatty"),
    k("quality trustworthy"),
    k("rappelling"),
    k("read emotions"),
    k("related"),
    k("scientific technical"),
    k("seduction vs metahumans"),
    k("shield physical penalty"),
    k("skillwires"),
    k("sneaking naked"),
    k("sneaking visible"),
    k("species chosen"),
    k("spirit chosen"),
    k("spirits not man"),
    k("spirits of air"),
    k("spirits of beasts"),
    k("spirits of man"),
    k("spirits of water"),
    k("spirits plant"),
    k("sports fans"),
    k("sports rivals"),
    k("spot silent icons in sight"),
    k("sprawl"),
    k("sprite chosen"),
    k("sprite crack"),
    k("sprite data"),
    k("sprite fault"),
    k("sprite generalist"),
    k("stealth"),
    k("stealth naked"),
    k("swimming"),
    k("terrain chosen"),
    k("terrain cold"),
    k("terrain desert"),
    k("terrain hot"),
    k("test buy sell product"),
    k("test chase"),
    k("test diagnosis"),
    k("test enhanced sense"),
    k("test math"),
    k("test melee combat"),
    k("test scent"),
    k("test sneaking thermal"),
    k("test social opposed"),
    k("test social opposed initiated"),
    k("test speech"),
    k("test vehicle stunt"),
    k("tests endurance"),
    k("tracked targets"),
    k("using scent"),
    k("visible"),
    k("vs animals"),
    k("vs genetic sample source"),
    k("vs metahumans"),
    k("wearer troll"),
];

pub fn said(condition: &str) -> Said {
    let english = words(condition);
    match LISTED.contains(&english.as_str()) {
        true => say!("{when}", when = word(english)),
        // Often a skill, a specialization or a kind of spirit.
        false => say!("{when}", when = name("", english)),
    }
}

fn words(condition: &str) -> String {
    let Some(key) = condition.strip_prefix("LimitCondition_") else {
        return condition.to_string();
    };
    let key = ["SkillsActive", "SkillsKnowledge", "SkillGroup"]
        .iter()
        .find_map(|p| key.strip_prefix(p))
        .unwrap_or(key);
    let mut out = String::new();
    for ch in key.chars() {
        if ch.is_uppercase() && out.chars().last().is_some_and(char::is_lowercase) {
            out.push(' ');
        }
        out.push(ch);
    }
    // Leave abbreviations such as INT alone.
    let lower = |w: &str| match w.chars().nth(1) {
        Some(c) if c.is_uppercase() => w.to_string(),
        _ => w.to_lowercase(),
    };
    out.split(' ').map(lower).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::said::Arg;

    #[test]
    fn conditions_are_words_or_names() {
        let swimming = said("LimitCondition_SkillsActiveSwimming");
        assert_eq!(swimming, "swimming");
        assert_eq!(swimming.args()["when"], word("swimming"));
        assert_eq!(said("LimitCondition_AttribSkillINT"), "attrib skill INT");
        let place = said("Tide Pools");
        assert!(matches!(&place.args()["when"], Arg::Name { name, .. } if name == "Tide Pools"));
    }
}
