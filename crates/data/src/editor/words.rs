//! What players call the kinds of entries and their fields.

use personafix_core::engine::bonus_guide::words::spaced;
use personafix_core::model::said::{Said, k, word, word_in};
use personafix_core::say;

/// Kinds that players take things from. The others are lists that the app works with.
const KINDS: [(&str, &str); 59] = [
    ("weapons/weapons", k("Weapons")),
    ("weapons/accessories", k("Weapon accessories")),
    ("weapons/mods", k("Weapon modifications")),
    ("weapons/ammunition", k("Ammunition")),
    ("armor/armors", k("Armor")),
    ("armor/mods", k("Armor modifications")),
    ("gear/gears", k("Gear")),
    ("cyberware/cyberwares", k("Cyberware")),
    ("cyberware/grades", k("Grades of cyberware")),
    ("cyberware/suites", k("Cyberware suites")),
    ("bioware/biowares", k("Bioware")),
    ("bioware/grades", k("Grades of bioware")),
    ("drugs/drugs", k("Drugs")),
    ("drugs/grades", k("Grades of drugs")),
    ("drugcomponents/drugcomponents", k("Parts of drugs")),
    ("programs/programs", k("Programs")),
    ("programs/options", k("Program options")),
    ("programs/autosofts", k("Autosofts")),
    ("vehicles/vehicles", k("Vehicles and drones")),
    ("vehicles/mods", k("Vehicle modifications")),
    ("vehicles/weaponmounts", k("Weapon mounts")),
    ("vehicles/weaponmountmods", k("Changes to weapon mounts")),
    ("lifestyles/lifestyles", k("Lifestyles")),
    ("lifestyles/qualities", k("Lifestyle qualities")),
    ("lifestyles/components", k("Lifestyle components")),
    ("qualities/qualities", k("Qualities")),
    ("qualities/paths", k("Quality paths")),
    ("qualities/options", k("More choices for qualities")),
    ("metatypes/metatypes", k("Metatypes")),
    ("metatypes/changelings", k("Changelings")),
    ("metatypes/infected", k("The Infected")),
    ("metatypes/infectedpowers", k("Powers of the Infected")),
    ("skills/skills", k("Skills")),
    ("skills/skillgroups", k("Skill groups")),
    ("skills/knowledgeskills", k("Knowledge skills")),
    ("martialarts/martialarts", k("Martial arts")),
    ("martialarts/techniques", k("Martial arts techniques")),
    ("martialarts/maneuvers", k("Martial arts maneuvers")),
    ("spells/spells", k("Spells and rituals")),
    ("powers/powers", k("Adept powers")),
    ("powers/enhancements", k("Enhancements")),
    ("traditions/traditions", k("Traditions")),
    ("traditions/spirits", k("Spirits")),
    ("mentors/mentors", k("Mentor spirits")),
    ("metamagic/metamagics", k("Metamagics")),
    ("metamagic/arts", k("Arts")),
    ("complexforms/complexforms", k("Complex forms")),
    ("echoes/echoes", k("Echoes")),
    ("streams/spirits", k("Sprites")),
    ("streams/traditions", k("Streams")),
    ("paragons/mentors", k("Paragons")),
    ("critterpowers/powers", k("Critter powers")),
    ("critters/metatypes", k("Critters")),
    ("vessels/metatypes", k("Vessels")),
    ("contacts/contacts", k("Contacts")),
    ("lifemodules/modules", k("Life modules")),
    ("actions/actions", k("Actions")),
    ("matrix/actions", k("Matrix actions")),
    ("packs/packs", k("Kits")),
];

pub(super) fn is_main(kind: &str) -> bool {
    KINDS.iter().any(|(k, _)| *k == kind)
}

pub fn kind(kind: &str) -> Said {
    if let Some((_, label)) = KINDS.iter().find(|(k, _)| *k == kind) {
        return Said::of(word(*label));
    }
    let (file, list) = kind.split_once('/').unwrap_or((kind, ""));
    let file_name = word(first_up(&spaced(file)));
    match file == list {
        true => Said::of(file_name),
        false => say!("{file}: {list}", file = file_name, list = spaced(list)),
    }
}

fn first_up(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

const FIELDS: [(&str, &str); 74] = [
    ("accel", k("Acceleration")),
    ("accessorymounts", k("Mounts for accessories")),
    ("addictiontype", k("Addiction")),
    ("addoncategory", k("Kinds of parts it takes")),
    ("addweapon", k("Comes with the weapon")),
    ("ammocategory", k("Kind of ammunition")),
    ("ammoslots", k("Slots for ammunition")),
    ("ap", k("AP")),
    ("armorRating", k("Armor")),
    ("armorcapacity", k("Capacity it has or takes")),
    ("attackRatings", k("Attack ratings")),
    ("avail", k("Availability")),
    ("availabilityText", k("Availability as printed")),
    ("b", k("Ballistic")),
    ("bannedgrades", k("Grades it can't have")),
    ("bondingKarma", k("Karma to bond it")),
    ("bp", k("Build points")),
    ("canformpersona", k("Can form a persona")),
    ("careeronly", k("Only in play")),
    ("chargenlimit", k("How often for a new character")),
    ("chargenonly", k("Only for a new character")),
    ("conceal", k("Concealability")),
    ("contributetolimit", k("Counts toward the limit")),
    ("costText", k("Price as printed")),
    ("cost", k("Price")),
    ("costfor", k("Units for that price")),
    ("damageText", k("Damage as printed")),
    ("damageValue", k("Damage value")),
    ("dataprocessing", k("Data Processing")),
    ("default", k("Can be tried untrained")),
    ("devicerating", k("Device Rating")),
    ("doublecareer", k("Twice the price in play")),
    ("drainValue", k("Drain value")),
    ("dv", k("Drain")),
    (
        "effectInProse",
        k("Some of what it does is only in the book"),
    ),
    ("ess", k("Essence")),
    ("fadeValue", k("Fade value")),
    ("forcegrade", k("Grade it always has")),
    ("fv", k("Fading")),
    ("handlingThreshold", k("Handling")),
    ("handlingThresholdOffRoad", k("Handling off the road")),
    ("hide", k("Not offered in lists")),
    ("i", k("Impact")),
    ("isDrone", k("It is a drone")),
    ("isgeneware", k("It is genetic work")),
    ("levels", k("Has levels")),
    ("limbslot", k("Limb")),
    ("limit", k("How often it can be taken")),
    ("lp", k("Lifestyle points")),
    ("maxlevels", k("Highest level")),
    ("maxLevel", k("Highest level")),
    ("minLevel", k("Lowest level")),
    ("maxrating", k("Highest rating")),
    ("metagenic", k("Only for changelings")),
    ("metagenetic", k("Only for changelings")),
    ("minrating", k("Lowest rating")),
    ("modslots", k("Slots for modifications")),
    ("onlyprioritygiven", k("Only comes with a priority")),
    ("perLevel", k("Its price is for each level")),
    ("pilotRating", k("Pilot")),
    ("programSlots", k("Slots for programs")),
    ("programs", k("Programs it runs")),
    ("ratinglabel", k("What its rating is called")),
    ("rc", k("Recoil compensation")),
    ("rcgroup", k("Only one of a group counts")),
    ("requireparent", k("Only as a part of something")),
    ("seatCount", k("Seats")),
    ("selectside", k("The player picks a side")),
    ("sensorRating", k("Sensor")),
    ("skillgroup", k("Skill group")),
    ("specs", k("Specializations")),
    ("useskill", k("Skill")),
    ("useskillspec", k("Specialization that helps")),
    ("vectors", k("Vector")),
];

pub fn field(name: &str) -> Said {
    if ["body", "bodyRating"].contains(&name) {
        return Said::of(word_in("vehicle", "Body"));
    }
    let found = FIELDS.iter().find(|(f, _)| *f == name);
    let label = found.map_or_else(|| first_up(&spaced(name)), |(_, l)| l.to_string());
    Said::of(word(label))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_fields_have_names() {
        assert_eq!(kind("gear/gears"), "Gear");
        assert_eq!(kind("vehicles/weaponMounts"), "Vehicles: weapon mounts");
        assert_eq!(kind("books/books"), "Books");
        assert_eq!(field("avail"), "Availability");
        assert_eq!(field("bodyRating"), "Body");
        assert_eq!(field("blastRadius"), "Blast radius");
    }
}
