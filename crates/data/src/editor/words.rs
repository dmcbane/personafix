//! What players call the kinds of entries and their fields.

use personafix_core::engine::bonus_guide::words::spaced;

/// Kinds that players take things from. The others are lists that the app works with.
const KINDS: [(&str, &str); 58] = [
    ("weapons/weapons", "Weapons"),
    ("weapons/accessories", "Weapon accessories"),
    ("weapons/mods", "Weapon modifications"),
    ("weapons/ammunition", "Ammunition"),
    ("armor/armors", "Armor"),
    ("armor/mods", "Armor modifications"),
    ("gear/gears", "Gear"),
    ("cyberware/cyberwares", "Cyberware"),
    ("cyberware/grades", "Grades of cyberware"),
    ("cyberware/suites", "Cyberware suites"),
    ("bioware/biowares", "Bioware"),
    ("bioware/grades", "Grades of bioware"),
    ("drugs/drugs", "Drugs"),
    ("drugs/grades", "Grades of drugs"),
    ("drugcomponents/drugcomponents", "Parts of drugs"),
    ("programs/programs", "Programs"),
    ("programs/options", "Program options"),
    ("programs/autosofts", "Autosofts"),
    ("vehicles/vehicles", "Vehicles and drones"),
    ("vehicles/mods", "Vehicle modifications"),
    ("vehicles/weaponmounts", "Weapon mounts"),
    ("vehicles/weaponmountmods", "Changes to weapon mounts"),
    ("lifestyles/lifestyles", "Lifestyles"),
    ("lifestyles/qualities", "Lifestyle qualities"),
    ("lifestyles/components", "Lifestyle components"),
    ("qualities/qualities", "Qualities"),
    ("qualities/paths", "Quality paths"),
    ("metatypes/metatypes", "Metatypes"),
    ("metatypes/changelings", "Changelings"),
    ("metatypes/infected", "The Infected"),
    ("metatypes/infectedpowers", "Powers of the Infected"),
    ("skills/skills", "Skills"),
    ("skills/skillgroups", "Skill groups"),
    ("skills/knowledgeskills", "Knowledge skills"),
    ("martialarts/martialarts", "Martial arts"),
    ("martialarts/techniques", "Martial arts techniques"),
    ("martialarts/maneuvers", "Martial arts maneuvers"),
    ("spells/spells", "Spells and rituals"),
    ("powers/powers", "Adept powers"),
    ("powers/enhancements", "Enhancements"),
    ("traditions/traditions", "Traditions"),
    ("traditions/spirits", "Spirits"),
    ("mentors/mentors", "Mentor spirits"),
    ("metamagic/metamagics", "Metamagics"),
    ("metamagic/arts", "Arts"),
    ("complexforms/complexforms", "Complex forms"),
    ("echoes/echoes", "Echoes"),
    ("streams/spirits", "Sprites"),
    ("streams/traditions", "Streams"),
    ("paragons/mentors", "Paragons"),
    ("critterpowers/powers", "Critter powers"),
    ("critters/metatypes", "Critters"),
    ("vessels/metatypes", "Vessels"),
    ("contacts/contacts", "Contacts"),
    ("lifemodules/modules", "Life modules"),
    ("actions/actions", "Actions"),
    ("matrix/actions", "Matrix actions"),
    ("packs/packs", "Kits"),
];

pub(super) fn is_main(kind: &str) -> bool {
    KINDS.iter().any(|(k, _)| *k == kind)
}

pub fn kind(kind: &str) -> String {
    if let Some((_, label)) = KINDS.iter().find(|(k, _)| *k == kind) {
        return label.to_string();
    }
    let (file, list) = kind.split_once('/').unwrap_or((kind, ""));
    match file == list {
        true => first_up(&spaced(file)),
        false => first_up(&format!("{}: {}", spaced(file), spaced(list))),
    }
}

fn first_up(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

const FIELDS: [(&str, &str); 75] = [
    ("accel", "Acceleration"),
    ("accessorymounts", "Mounts for accessories"),
    ("addictiontype", "Addiction"),
    ("addoncategory", "Kinds of parts it takes"),
    ("addweapon", "Comes with the weapon"),
    ("ammocategory", "Kind of ammunition"),
    ("ammoslots", "Slots for ammunition"),
    ("ap", "AP"),
    ("armorRating", "Armor"),
    ("armorcapacity", "Capacity it has or takes"),
    ("attackRatings", "Attack ratings"),
    ("avail", "Availability"),
    ("availabilityText", "Availability as printed"),
    ("b", "Ballistic"),
    ("bannedgrades", "Grades it can't have"),
    ("bodyRating", "Body"),
    ("bondingKarma", "Karma to bond it"),
    ("bp", "Build points"),
    ("canformpersona", "Can form a persona"),
    ("careeronly", "Only in play"),
    ("chargenlimit", "How often for a new character"),
    ("chargenonly", "Only for a new character"),
    ("conceal", "Concealability"),
    ("contributetolimit", "Counts toward the limit"),
    ("costText", "Price as printed"),
    ("cost", "Price"),
    ("costfor", "Units for that price"),
    ("damageText", "Damage as printed"),
    ("damageValue", "Damage value"),
    ("dataprocessing", "Data Processing"),
    ("default", "Can be tried untrained"),
    ("devicerating", "Device Rating"),
    ("doublecareer", "Twice the price in play"),
    ("drainValue", "Drain value"),
    ("dv", "Drain"),
    ("effectInProse", "Some of what it does is only in the book"),
    ("ess", "Essence"),
    ("fadeValue", "Fade value"),
    ("forcegrade", "Grade it always has"),
    ("fv", "Fading"),
    ("handlingThreshold", "Handling"),
    ("handlingThresholdOffRoad", "Handling off the road"),
    ("hide", "Not offered in lists"),
    ("i", "Impact"),
    ("isDrone", "It is a drone"),
    ("isgeneware", "It is genetic work"),
    ("levels", "Has levels"),
    ("limbslot", "Limb"),
    ("limit", "How often it can be taken"),
    ("lp", "Lifestyle points"),
    ("maxlevels", "Highest level"),
    ("maxLevel", "Highest level"),
    ("minLevel", "Lowest level"),
    ("maxrating", "Highest rating"),
    ("metagenic", "Only for changelings"),
    ("metagenetic", "Only for changelings"),
    ("minrating", "Lowest rating"),
    ("modslots", "Slots for modifications"),
    ("onlyprioritygiven", "Only comes with a priority"),
    ("perLevel", "Its price is for each level"),
    ("pilotRating", "Pilot"),
    ("programSlots", "Slots for programs"),
    ("programs", "Programs it runs"),
    ("ratinglabel", "What its rating is called"),
    ("rc", "Recoil compensation"),
    ("rcgroup", "Only one of a group counts"),
    ("requireparent", "Only as a part of something"),
    ("seatCount", "Seats"),
    ("selectside", "The player picks a side"),
    ("sensorRating", "Sensor"),
    ("skillgroup", "Skill group"),
    ("specs", "Specializations"),
    ("useskill", "Skill"),
    ("useskillspec", "Specialization that helps"),
    ("vectors", "Vector"),
];

pub fn field(name: &str) -> String {
    let found = FIELDS.iter().find(|(f, _)| *f == name);
    found.map_or_else(|| first_up(&spaced(name)), |(_, l)| l.to_string())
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
        assert_eq!(field("blastRadius"), "Blast radius");
    }
}
