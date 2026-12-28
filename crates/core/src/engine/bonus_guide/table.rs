//! The bonuses that can be put together from fields. What they do is up to [`super::effects`]; a
//! test holds this table against it.

use serde::Serialize;

use crate::model::said::k;

/// What a field takes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Holds {
    /// A number, or a formula with `Rating` or attributes in it.
    Number,
    Text,
    /// It is there with this value, or it isn't.
    Flag {
        value: &'static str,
    },
    Attribute,
    /// The name of an entry of this kind.
    NameOf {
        kind: &'static str,
    },
    /// Values with what they are called.
    OneOf {
        options: &'static [(&'static str, &'static str)],
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Field {
    /// Where it goes: "name", "power/val", or "" for the bonus itself.
    pub path: &'static str,
    pub label: &'static str,
    pub holds: Holds,
    pub needed: bool,
}

impl Field {
    const fn new(path: &'static str, label: &'static str, holds: Holds) -> Field {
        Field {
            path,
            label,
            holds,
            needed: true,
        }
    }

    const fn maybe(mut self) -> Field {
        self.needed = false;
        self
    }
}

const fn num(path: &'static str, label: &'static str) -> Field {
    Field::new(path, label, Holds::Number)
}
const fn txt(path: &'static str, label: &'static str) -> Field {
    Field::new(path, label, Holds::Text)
}
const fn flag(path: &'static str, label: &'static str, value: &'static str) -> Field {
    Field::new(path, label, Holds::Flag { value }).maybe()
}
const fn attribute(path: &'static str) -> Field {
    Field::new(path, k("Attribute"), Holds::Attribute)
}
const fn of(path: &'static str, label: &'static str, kind: &'static str) -> Field {
    Field::new(path, label, Holds::NameOf { kind })
}
const fn one(
    path: &'static str,
    label: &'static str,
    options: &'static [(&'static str, &'static str)],
) -> Field {
    Field::new(path, label, Holds::OneOf { options })
}

/// What has bonuses of this sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum On {
    /// Whatever a character has, but weapons and vehicles.
    Character,
    /// Only what is built into a vehicle.
    Vehicle,
    Quality,
    Drug,
    /// Weapons and lifestyles have fields of their own instead.
    Nothing,
    /// Life modules have bonuses that nothing else has.
    Module,
}

impl On {
    /// Whether something of this sort can have what is for the other.
    pub fn takes(self, other: On) -> bool {
        match self {
            On::Nothing | On::Module => false,
            On::Character | On::Vehicle => self == other,
            On::Quality | On::Drug => self == other || other == On::Character,
        }
    }
}

/// The editions a row is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum In {
    Both,
    Sr4,
    Sr5,
}

pub struct Row {
    pub within: In,
    pub tag: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    /// What the player picks when taking the thing.
    pub asks: &'static str,
    pub on: On,
    pub fields: &'static [Field],
}

const fn row(
    within: In,
    tag: &'static str,
    group: &'static str,
    label: &'static str,
    fields: &'static [Field],
) -> Row {
    Row {
        within,
        tag,
        group,
        label,
        asks: "",
        on: On::Character,
        fields,
    }
}

impl Row {
    const fn asks(mut self, what: &'static str) -> Row {
        self.asks = what;
        self
    }
    const fn on(mut self, on: On) -> Row {
        self.on = on;
        self
    }
}

const NONE: &[Field] = &[];
const DICE: &[Field] = &[num("", "Dice")];
const NUMBER: &[Field] = &[num("", "Number")];
const PERCENT: &[Field] = &[num("", "Percent of the usual")];
const MORE: &[Field] = &[num("", "Percent more or less")];

const WAYS: &[(&str, &str)] = &[
    ("Ground", k("On the ground")),
    ("Swim", k("Swimming")),
    ("Fly", k("Flying")),
];
const LIMITS: &[(&str, &str)] = &[
    ("Physical", k("Physical")),
    ("Mental", k("Mental")),
    ("Social", k("Social")),
];
const LIMBS: &[(&str, &str)] = &[("arm", k("Arm")), ("leg", k("Leg"))];
const SPEEDS: &[(&str, &str)] = &[
    ("walk", k("Walking")),
    ("run", k("Running")),
    ("sprint", k("Each hit of a sprint, in cm")),
];
const SPELLS: &[(&str, &str)] = &[
    ("Combat", k("Combat")),
    ("Detection", k("Detection")),
    ("Health", k("Health")),
    ("Illusion", k("Illusion")),
    ("Manipulation", k("Manipulation")),
];
const WHEN: &[(&str, &str)] = &[
    ("/character/created = false", k("Only for a new character")),
    ("/character/created", k("Only in play")),
];
const SKILL: &str = "skills/skills";
const SKILL_GROUP: &str = "skills/skillgroups";
const SKILL_CATEGORY: &str = "skills/categories";

const SPEED: &[Field] = &[
    one("category", "How", WAYS),
    num("val", "Meters more or less").maybe(),
    num("percent", "Percent more or less").maybe(),
];
const BY_LEVEL: &[Field] = &[
    num("val", "Karma more or less"),
    num("min", "From level").maybe(),
    num("max", "Up to level").maybe(),
    one("condition", "When", WHEN).maybe(),
];
const CATEGORY_PERCENT: &[Field] = &[
    of("name", "Category", SKILL_CATEGORY),
    num("val", "Percent of the usual"),
    one("condition", "When", WHEN).maybe(),
];

use In::*;

#[rustfmt::skip]
pub const TABLE: &[Row] = &[
    // -- Attributes --
    row(Both, "specificattribute", "Attributes", "An attribute", &[
        attribute("name"),
        num("val", "Points").maybe(),
        num("min", "Change of the lowest value").maybe(),
        num("max", "Change of the highest value").maybe(),
        num("aug", "Change of the augmented maximum").maybe(),
        flag("affectbase", "Changes the natural value", "yes"),
    ]),
    row(Both, "selectattribute", "Attributes", "An attribute the player picks", &[
        num("val", "Points").maybe(),
        num("min", "Change of the lowest value").maybe(),
        num("max", "Change of the highest value").maybe(),
    ])
    .asks("an attribute"),
    row(Sr5, "replaceattributes", "Attributes", "Other limits of an attribute", &[
        attribute("replaceattribute/name"),
        num("replaceattribute/min", "Lowest value"),
        num("replaceattribute/max", "Highest value"),
        num("replaceattribute/aug", "Highest value with bonuses"),
    ]),
    row(Sr5, "ambidextrous", "Combat", "Uses both hands alike", NONE),
    row(Sr5, "attributemaxclamp", "Attributes", "No bonus above the natural maximum", &[
        attribute(""),
    ]),
    row(Sr5, "attributekarmacost", "Attributes", "Karma to raise an attribute", &[
        attribute("name"),
        num("val", "Karma more or less"),
    ]),
    row(Sr5, "cyberseeker", "Attributes", "Grows with every full cyberlimb", &[attribute("")]),
    row(Sr5, "addlimb", "Attributes", "More limbs than usual", &[
        one("limbslot", "Which", LIMBS),
        num("val", "How many more"),
    ]),
    // -- Skills --
    row(Both, "specificskill", "Skills", "A skill", &[
        of("name", "Skill", SKILL),
        num("bonus", "Dice").maybe(),
        num("max", "Change of the highest rating").maybe(),
        flag("applytorating", "Raises the rating instead of adding dice", "yes"),
        txt("condition", "Only when").maybe(),
    ]),
    row(Both, "selectskill", "Skills", "A skill the player picks", &[
        num("val", "Dice").maybe(),
        num("max", "Change of the highest rating").maybe(),
        flag("applytorating", "Raises the rating instead of adding dice", "yes"),
    ])
    .asks("a skill"),
    row(Both, "skillgroup", "Skills", "A skill group", &[
        of("name", "Group", SKILL_GROUP),
        num("bonus", "Dice"),
        txt("exclude", "But not this skill").maybe(),
        flag("applytorating", "Raises the rating instead of adding dice", "yes"),
        txt("condition", "Only when").maybe(),
    ]),
    row(Sr4, "selectskillgroup", "Skills", "A skill group the player picks", &[
        num("bonus", "Dice"),
        flag("applytorating", "Raises the rating instead of adding dice", "yes"),
    ])
    .asks("a skill group"),
    row(Both, "skillcategory", "Skills", "A category of skills", &[
        of("name", "Category", SKILL_CATEGORY),
        num("bonus", "Dice"),
        txt("exclude", "But not this skill").maybe(),
        txt("condition", "Only when").maybe(),
    ]),
    row(Both, "skillattribute", "Skills", "Skills used with an attribute", &[
        attribute("name"),
        num("bonus", "Dice"),
        txt("exclude", "But not this skill").maybe(),
        txt("condition", "Only when").maybe(),
    ]),
    row(Sr4, "skillarticulation", "Skills", "Physical skills", &[num("bonus", "Dice")]),
    row(Sr5, "skillgrouplevel", "Skills", "Levels of a skill group", &[
        of("name", "Group", SKILL_GROUP),
        num("val", "Levels"),
    ]),
    row(Sr5, "skilldisable", "Skills", "A skill that can't be used", &[of("", "Skill", SKILL)]),
    row(Sr5, "skillgroupdisable", "Skills", "A skill group that can't be used", &[
        of("", "Group", SKILL_GROUP),
    ]),
    row(Sr5, "skillgroupdisablechoice", "Skills", "A group the player picks can't be used", NONE)
        .asks("a skill group"),
    row(Sr5, "blockskillcategorydefaulting", "Skills", "No trying untrained", &[
        of("", "Category", SKILL_CATEGORY),
    ]),
    row(Sr5, "allowskilldefaulting", "Skills", "Trying a skill untrained", &[
        of("", "Skill", SKILL),
    ]),
    row(Sr5, "unlockskills", "Skills", "Skills of magic or Resonance", &[
        one("", "Those of", &[
            ("Magician", k("Magicians")),
            ("Adept", k("Adepts")),
            ("Technomancer", k("Technomancers")),
            ("Sorcery", k("Sorcery")),
            ("Conjuring", k("Conjuring")),
            ("Enchanting", k("Enchanting")),
        ]),
    ]),
    row(Sr5, "swapskillattribute", "Skills", "Another attribute for a skill", &[
        of("limittoskill", "Skill", SKILL),
        attribute("attribute"),
    ]),
    row(Sr5, "swapskillspecattribute", "Skills", "Another attribute for a specialization", &[
        of("limittoskill", "Skill", SKILL),
        txt("spec", "Specialization"),
        attribute("attribute"),
    ]),
    row(Both, "rollwith", "Skills", "Another attribute for a skill, if it is better", &[
        of("skill", "Skill", SKILL),
        attribute("attribute"),
        flag("unaugmented", "Without what raises it", "yes"),
    ]),
    row(Sr4, "swapskillattribute", "Skills", "A mental attribute in place of a physical one", NONE)
        .asks("a physical attribute"),
    row(Sr5, "addskillspecializationoption", "Skills", "One more specialization to pick", &[
        of("skill", "Skill", SKILL),
        txt("spec", "Specialization"),
    ]),
    row(Sr5, "selectexpertise", "Skills", "An expertise the player picks", &[
        of("@limittoskill", "Skill", SKILL),
    ])
    .asks("a specialization"),
    row(Both, "skillwire", "Skills", "Runs skill software", &[num("", "Highest rating")]),
    row(Both, "skillsoftaccess", "Skills", "Reads skill software", &[num("", "Highest rating")]),
    row(Sr5, "activesoft", "Skills", "Software for a skill the player picks", &[
        num("val", "Rating"),
    ])
    .asks("a skill"),
    row(Sr5, "skillsoft", "Skills", "Knowledge from software", &[
        num("val", "Rating"),
        of("@skillcategory", "Category", SKILL_CATEGORY).maybe(),
    ])
    .asks("a knowledge skill"),
    row(Sr5, "hardwires", "Skills", "A skill the player picks has at least a rating", &[
        num("", "Rating"),
        flag("@knowledgeskill", "It is a knowledge skill", "True"),
    ])
    .asks("a skill"),
    row(Sr5, "martialart", "Skills", "A martial art", &[
        of("", "Martial art", "martialarts/martialarts"),
    ]),
    row(Sr5, "actiondicepool", "Skills", "A Matrix action", &[
        of("name", "Action", "actions/actions"),
        num("val", "Dice"),
    ]),
    // -- Learning --
    row(Sr5, "activeskillkarmacost", "Learning", "Karma to raise any skill", BY_LEVEL),
    row(Sr5, "knowledgeskillkarmacost", "Learning", "Karma to raise a knowledge skill", BY_LEVEL),
    row(Sr5, "skillcategorykarmacost", "Learning", "Karma to raise skills of a category", &[
        of("name", "Category", SKILL_CATEGORY),
        num("val", "Karma more or less"),
        num("min", "From level").maybe(),
        num("max", "Up to level").maybe(),
        one("condition", "When", WHEN).maybe(),
    ]),
    row(
        Sr5,
        "skillcategorykarmacostmultiplier",
        "Learning",
        "Percent of the karma for a category",
        CATEGORY_PERCENT,
    ),
    row(
        Sr5,
        "skillcategorypointcostmultiplier",
        "Learning",
        "Percent of the points for a category",
        CATEGORY_PERCENT,
    ),
    row(
        Sr5,
        "skillcategoryspecializationkarmacostmultiplier",
        "Learning",
        "Percent of the karma for specializations",
        CATEGORY_PERCENT,
    ),
    row(
        Sr5,
        "skillgroupcategorykarmacostmultiplier",
        "Learning",
        "Percent of the karma for skill groups",
        CATEGORY_PERCENT,
    ),
    row(Sr5, "skillgroupcategorydisable", "Learning", "No groups with skills of a category", &[
        of("", "Category", SKILL_CATEGORY),
    ]),
    row(Sr5, "knowledgeskillpoints", "Learning", "Free knowledge points", &[
        num("val", "Points"),
    ]),
    row(Sr5, "nativelanguagelimit", "Learning", "More native languages", NUMBER),
    row(Sr4, "adeptlinguistics", "Learning", "First level of each language is free", NONE),
    row(Both, "uneducated", "Learning", "Technical and learned skills cost twice as much", NONE),
    row(Sr4, "uncouth", "Learning", "Social skills cost twice as much", NONE),
    row(Sr4, "infirm", "Learning", "Physical skills cost twice as much", NONE),
    // -- Combat --
    row(Sr4, "armor", "Combat", "Armor", &[num("b", "Ballistic"), num("i", "Impact")]),
    row(Sr5, "armor", "Combat", "Armor", NUMBER),
    row(Both, "firearmor", "Combat", "Armor against fire", NUMBER),
    row(Both, "coldarmor", "Combat", "Armor against cold", NUMBER),
    row(Both, "electricityarmor", "Combat", "Armor against electricity", NUMBER),
    row(Both, "acidarmor", "Combat", "Armor against acid", NUMBER),
    row(Both, "armorencumbrancepenalty", "Combat", "Penalty for heavy armor", NUMBER),
    row(Both, "damageresistance", "Combat", "Resisting damage", DICE),
    row(Both, "dodge", "Combat", "Defending against attacks", DICE),
    row(Both, "initiative", "Combat", "Initiative", NUMBER),
    row(Both, "initiativepass", "Combat", "Initiative passes or dice; the best source counts", NUMBER),
    row(Both, "initiativepassadd", "Combat", "Initiative passes or dice on top of others", NUMBER),
    row(Both, "reach", "Combat", "Reach", NUMBER),
    row(Both, "unarmeddv", "Combat", "Damage of unarmed attacks", NUMBER),
    row(Both, "unarmedap", "Combat", "AP of unarmed attacks", NUMBER),
    row(Sr5, "unarmedreach", "Combat", "Reach of unarmed attacks", NUMBER),
    row(Both, "unarmeddvphysical", "Combat", "Unarmed attacks do Physical damage", NONE),
    row(Both, "weaponcategorydv", "Combat", "Damage of a category of weapons", &[
        of("name", "Category", "weapons/categories"),
        num("bonus", "Damage"),
    ]),
    row(Sr5, "weaponcategorydice", "Combat", "Dice with a category of weapons", &[
        of("name", "Category", "weapons/categories"),
        num("bonus", "Dice"),
    ]),
    row(Sr5, "weaponspecificdice", "Combat", "Dice with one weapon the character owns", DICE)
        .asks("a weapon"),
    row(Sr5, "weaponaccuracy", "Combat", "Accuracy of a weapon", &[
        of("name", "Weapon", "weapons/weapons"),
        num("value", "Accuracy"),
    ]),
    row(Sr5, "weaponskillaccuracy", "Combat", "Accuracy of weapons used with a skill", &[
        of("name", "Skill", SKILL),
        num("value", "Accuracy"),
    ]),
    row(Sr5, "naturalweapon", "Combat", "A natural weapon", &[
        txt("name", "Name"),
        of("useskill", "Skill", SKILL),
        txt("damage", "Damage, such as ({STR}+1)P"),
        txt("ap", "AP"),
        txt("accuracy", "Accuracy, such as 5 or Physical"),
        num("reach", "Reach"),
    ]),
    row(Sr5, "addweapon", "Combat", "Comes with a weapon", &[
        of("name", "Weapon", "weapons/weapons"),
    ]),
    row(Sr4, "smartlink", "Combat", "Works with smartguns", NONE),
    row(Sr5, "smartlink", "Combat", "Works with smartguns", DICE),
    row(Both, "throwstr", "Combat", "Strength for the damage of thrown weapons", NUMBER),
    row(Both, "throwrange", "Combat", "Strength for how far weapons are thrown", NUMBER),
    row(Both, "concealability", "Combat", "Hiding things under it", NUMBER),
    row(Sr4, "softweave", "Combat", "This armor weighs less for the strong", NONE),
    // -- Damage --
    row(Both, "conditionmonitor", "Damage", "Boxes for damage", &[
        num("physical", "Physical boxes").maybe(),
        num("stun", "Stun boxes").maybe(),
        num("overflow", "Boxes beyond the Physical ones").maybe(),
        num("threshold", "Boxes for each die lost, more or less").maybe(),
        num("thresholdoffset", "First boxes that take no dice").maybe(),
        num("sharedthresholdoffset", "The same, for both kinds of damage together").maybe(),
    ]),
    row(Both, "physicalcmrecovery", "Damage", "Recovering from injury", DICE),
    row(Both, "stuncmrecovery", "Damage", "Recovering from stun", DICE),
    row(Sr5, "addesstophysicalcmrecovery", "Damage", "Essence helps against injury", NONE),
    row(Sr5, "addesstostuncmrecovery", "Damage", "Essence helps against stun", NONE),
    // -- Tests --
    row(Both, "composure", "Tests", "Composure", DICE),
    row(Both, "judgeintentions", "Tests", "Judge intentions", DICE),
    row(Sr5, "judgeintentionsoffense", "Tests", "Judge intentions, when judging", DICE),
    row(Sr5, "judgeintentionsdefense", "Tests", "Judge intentions, when judged", DICE),
    row(Both, "memory", "Tests", "Memory", DICE),
    row(Both, "surprise", "Tests", "Surprise", DICE),
    row(Sr5, "defensetest", "Tests", "Defense tests", DICE),
    row(Both, "fearresist", "Tests", "Resist fear", DICE),
    row(Sr5, "intimidationresist", "Tests", "Resist Intimidation", DICE),
    row(Sr5, "fatigueresist", "Tests", "Resist fatigue", DICE),
    row(Sr5, "radiationresist", "Tests", "Resist radiation", DICE),
    row(Sr5, "sonicresist", "Tests", "Resist sound", DICE),
    row(Both, "toxincontactresist", "Tests", "Resist toxins by contact", DICE),
    row(Both, "toxiningestionresist", "Tests", "Resist toxins that are eaten", DICE),
    row(Both, "toxininhalationresist", "Tests", "Resist toxins that are inhaled", DICE),
    row(Both, "toxininjectionresist", "Tests", "Resist toxins that are injected", DICE),
    row(Sr5, "toxincontactimmune", "Tests", "Immune to toxins by contact", NONE),
    row(Sr5, "toxininhalationimmune", "Tests", "Immune to toxins that are inhaled", NONE),
    row(Both, "pathogencontactresist", "Tests", "Resist diseases by contact", DICE),
    row(Both, "pathogeningestionresist", "Tests", "Resist diseases that are eaten", DICE),
    row(Both, "pathogeninhalationresist", "Tests", "Resist diseases that are inhaled", DICE),
    row(Both, "pathogeninjectionresist", "Tests", "Resist diseases that are injected", DICE),
    row(Sr5, "pathogencontactimmune", "Tests", "Immune to diseases by contact", NONE),
    row(Sr5, "pathogeninhalationimmune", "Tests", "Immune to diseases that are inhaled", NONE),
    row(
        Both,
        "physiologicaladdictionfirsttime",
        "Tests",
        "Resist addiction of the body",
        DICE,
    ),
    row(
        Sr5,
        "physiologicaladdictionalreadyaddicted",
        "Tests",
        "Resist addiction of the body, when addicted",
        DICE,
    ),
    row(
        Both,
        "psychologicaladdictionfirsttime",
        "Tests",
        "Resist addiction of the mind",
        DICE,
    ),
    row(
        Sr5,
        "psychologicaladdictionalreadyaddicted",
        "Tests",
        "Resist addiction of the mind, when addicted",
        DICE,
    ),
    row(Both, "decreasebodresist", "Tests", "Resist spells that lower Body", DICE),
    row(Both, "decreaseagiresist", "Tests", "Resist spells that lower Agility", DICE),
    row(Both, "decreaserearesist", "Tests", "Resist spells that lower Reaction", DICE),
    row(Both, "decreasestrresist", "Tests", "Resist spells that lower Strength", DICE),
    row(Both, "decreasecharesist", "Tests", "Resist spells that lower Charisma", DICE),
    row(Both, "decreaseintresist", "Tests", "Resist spells that lower Intuition", DICE),
    row(Both, "decreaselogresist", "Tests", "Resist spells that lower Logic", DICE),
    row(Both, "decreasewilresist", "Tests", "Resist spells that lower Willpower", DICE),
    // -- Limits --
    row(Sr5, "physicallimit", "Limits", "Physical limit", NUMBER),
    row(Sr5, "mentallimit", "Limits", "Mental limit", NUMBER),
    row(Sr5, "sociallimit", "Limits", "Social limit", NUMBER),
    row(Sr5, "limitmodifier", "Limits", "A limit in some situations", &[
        one("limit", "Limit", LIMITS),
        num("value", "Points"),
        txt("condition", "Only when"),
    ]),
    row(Sr5, "selectlimit", "Limits", "A limit the player picks", &[num("val", "Points")])
        .asks("a limit"),
    // -- Movement --
    row(Sr5, "walkmultiplier", "Movement", "Walking", SPEED),
    row(Sr5, "runmultiplier", "Movement", "Running", SPEED),
    row(Sr5, "sprintbonus", "Movement", "Sprinting", &[
        one("category", "How", WAYS),
        num("val", "Centimeters more or less for each hit").maybe(),
        num("percent", "Percent more or less").maybe(),
    ]),
    row(Sr5, "movementreplace", "Movement", "Another speed", &[
        one("category", "How", WAYS),
        one("speed", "Which", SPEEDS),
        num("val", "Meters"),
    ]),
    row(Sr4, "movementpercent", "Movement", "Speed on the ground", MORE),
    row(Sr4, "swimpercent", "Movement", "Speed in water", MORE),
    row(Sr4, "flyspeed", "Movement", "Speed in the air", &[num("", "Meters")]),
    // -- Magic --
    row(Both, "spellcategory", "Magic", "Spells of a category", &[
        of("name", "Category", "spells/categories"),
        num("val", "Dice"),
    ]),
    row(Sr5, "spelldicepool", "Magic", "One spell", &[
        of("name", "Spell", "spells/spells"),
        num("val", "Dice"),
    ]),
    row(Both, "drainresist", "Magic", "Resisting drain", DICE),
    row(Sr5, "drainvalue", "Magic", "Drain of spells", &[
        num("", "Drain more or less"),
        of("@specific", "Only this spell", "spells/spells").maybe(),
    ]),
    row(Sr5, "spellcategorydrain", "Magic", "Drain of a category of spells", &[
        one("category", "Category", SPELLS),
        num("val", "Drain more or less"),
    ]),
    row(Sr5, "spelldescriptordrain", "Magic", "Drain of a sort of spells", &[
        txt("descriptor", "Descriptor, such as Direct"),
        num("val", "Drain more or less"),
    ]),
    row(Sr5, "spellcategorydamage", "Magic", "Damage of a category of spells", &[
        one("category", "Category", SPELLS),
        num("val", "Damage more or less"),
    ]),
    row(Sr5, "spelldescriptordamage", "Magic", "Damage of a sort of spells", &[
        txt("descriptor", "Descriptor, such as Direct"),
        num("val", "Damage more or less"),
    ]),
    row(Both, "spellresistance", "Magic", "Resisting spells", DICE),
    row(Both, "directmanaspellresist", "Magic", "Resist direct mana spells", DICE),
    row(Both, "detectionspellresist", "Magic", "Resist detection spells", DICE),
    row(Both, "manaillusionresist", "Magic", "Resist mana illusions", DICE),
    row(Both, "physicalillusionresist", "Magic", "Resist physical illusions", DICE),
    row(Both, "mentalmanipulationresist", "Magic", "Resist mental manipulation", DICE),
    row(Both, "physicalmanipulationresist", "Magic", "Resist physical manipulation", DICE),
    row(Both, "adeptpowerpoints", "Magic", "Power points", &[num("", "Points")]),
    row(Sr5, "specificpower", "Magic", "Levels of an adept power for free", &[
        of("name", "Power", "powers/powers"),
        num("val", "Levels").maybe(),
    ]),
    row(Sr5, "magicianswaydiscount", "Magic", "Discounted adept powers", NONE),
    row(Both, "quickeningmetamagic", "Magic", "Quickened spells", NONE),
    row(Sr5, "focusbindingkarmacost", "Magic", "Karma to bond a focus", &[
        txt("name", "Kind of focus, such as Qi Focus"),
        num("val", "Karma more or less"),
        txt("extracontains", "Only for").maybe(),
    ]),
    row(Sr5, "newspellkarmacost", "Magic", "Karma to learn a spell", &[
        num("", "Karma more or less"),
        one("@type", "Only", &[
            ("Spells", k("Spells")),
            ("Rituals", k("Rituals")),
            ("Preparations", k("Preparations")),
        ])
        .maybe(),
    ]),
    row(Sr5, "freespells", "Magic", "Free spells by an attribute", &[attribute("@attribute")]),
    row(Sr5, "addspirit", "Magic", "Another kind of spirit", &[
        of("spirit", "Spirit", "traditions/spirits"),
    ]),
    row(Sr5, "limitspiritcategory", "Magic", "Only some kinds of spirits", &[
        of("spirit", "Spirit", "traditions/spirits"),
    ]),
    row(Sr5, "limitspellcategory", "Magic", "Only spells of a category", &[
        one("", "Category", SPELLS),
    ]),
    row(Sr5, "allowspellcategory", "Magic", "A category that can be learned anyway", &[
        of("", "Category", "spells/categories"),
    ]),
    row(Sr5, "blockspelldescriptor", "Magic", "Spells that can't be learned", &[
        txt("", "Descriptor"),
    ]),
    row(Sr5, "addmetamagic", "Magic", "Comes with a metamagic", &[
        of("", "Metamagic", "metamagic/metamagics"),
    ]),
    row(Sr5, "addspell", "Magic", "Comes with a spell", &[of("", "Spell", "spells/spells")]),
    // -- Resonance --
    row(Sr4, "livingpersona", "Resonance", "Living persona", &[
        num("response", "Response").maybe(),
        num("signal", "Signal").maybe(),
        num("system", "System").maybe(),
        num("firewall", "Firewall").maybe(),
        num("biofeedback", "Biofeedback filter").maybe(),
    ]),
    row(Sr5, "livingpersona", "Resonance", "Living persona", &[
        num("attack", "Attack").maybe(),
        num("sleaze", "Sleaze").maybe(),
        num("dataprocessing", "Data Processing").maybe(),
        num("firewall", "Firewall").maybe(),
    ]),
    row(Sr5, "fadingresist", "Resonance", "Resisting fading", DICE),
    row(Sr5, "fadingvalue", "Resonance", "Fading of complex forms", &[
        num("", "Fading more or less"),
        of("@specific", "Only this form", "complexforms/complexforms").maybe(),
    ]),
    row(Both, "selectsprite", "Resonance", "Another kind of sprite", NONE)
        .asks("a kind of sprite"),
    row(Sr5, "allowspritefettering", "Resonance", "Can fetter sprites", NONE),
    row(Sr5, "cyberadeptdaemon", "Resonance", "Submerging gives lost Resonance back", NONE),
    row(Sr5, "penaltyfreesustain", "Resonance", "Sustaining without a penalty", &[
        num("count", "How many"),
        num("force", "Up to force or level").maybe(),
    ]),
    row(Sr5, "addecho", "Resonance", "Comes with an echo", &[of("", "Echo", "echoes/echoes")]),
    // -- Matrix --
    row(Sr5, "selectinherentaiprogram", "Matrix", "A program that an A.I. has without learning it", NONE)
        .asks("a program"),
    row(Both, "matrixinitiative", "Matrix", "Matrix initiative", NUMBER),
    row(
        Sr4,
        "matrixinitiativepass",
        "Matrix",
        "Matrix passes; the best source counts",
        NUMBER,
    ),
    row(Sr4, "matrixinitiativepassadd", "Matrix", "Matrix passes on top of others", NUMBER),
    row(
        Sr5,
        "matrixinitiativedice",
        "Matrix",
        "Matrix initiative dice; the best source counts",
        DICE,
    ),
    row(
        Sr5,
        "matrixinitiativediceadd",
        "Matrix",
        "Matrix initiative dice on top of others",
        DICE,
    ),
    row(Sr5, "overclocker", "Matrix", "One attribute of a cyberdeck can be raised", NONE),
    // -- Essence and implants --
    row(Sr5, "essencemax", "Essence and implants", "Highest Essence", &[
        num("", "Points, negative for less"),
    ]),
    row(Sr5, "essencepenalty", "Essence and implants", "Essence", &[
        num("", "Points, negative to lose some"),
    ]),
    row(
        Sr5,
        "essencepenaltyt100",
        "Essence and implants",
        "Essence in hundredths",
        &[num("", "Hundredths, negative to lose some")],
    ),
    row(
        Sr5,
        "essencepenaltymagonlyt100",
        "Essence and implants",
        "Essence in hundredths, for Magic only",
        &[num("", "Hundredths")],
    ),
    row(
        Both,
        "cyberwareessmultiplier",
        "Essence and implants",
        "Essence that cyberware costs",
        PERCENT,
    ),
    row(
        Both,
        "biowareessmultiplier",
        "Essence and implants",
        "Essence that bioware costs",
        PERCENT,
    ),
    row(
        Sr4,
        "basicbiowareessmultiplier",
        "Essence and implants",
        "Essence that basic bioware costs",
        PERCENT,
    ),
    row(
        Sr5,
        "genetechessmultiplier",
        "Essence and implants",
        "Essence that genetic work costs",
        PERCENT,
    ),
    row(
        Sr5,
        "cyberwaretotalessmultiplier",
        "Essence and implants",
        "All Essence that cyberware costs",
        PERCENT,
    ),
    row(
        Sr4,
        "sensitivesystem",
        "Essence and implants",
        "Cyberware costs twice the Essence",
        NONE,
    ),
    row(Sr4, "cyborgessence", "Essence and implants", "Next to no Essence is left", NONE),
    row(
        Sr5,
        "specialattburnmultiplier",
        "Essence and implants",
        "Magic or Resonance lost with Essence",
        PERCENT,
    ),
    row(
        Sr5,
        "prototypetranshuman",
        "Essence and implants",
        "Essence of bioware that costs nothing",
        &[num("", "Points")],
    ),
    // -- Money and goods --
    row(Both, "nuyenamt", "Money and goods", "Nuyen for a new character", &[num("", "Nuyen")]),
    row(Sr4, "nuyenmaxbp", "Money and goods", "Points that can become nuyen", &[
        num("", "Points at most"),
    ]),
    row(Sr5, "nuyenmaxbp", "Money and goods", "Karma that can become nuyen", &[
        num("", "Karma more or less"),
    ]),
    row(Both, "lifestylecost", "Money and goods", "Price of lifestyles", MORE),
    row(Both, "basiclifestylecost", "Money and goods", "Price of standard lifestyles", MORE),
    row(Both, "income", "Money and goods", "Money every month", &[
        num("", "Nuyen"),
        flag("@job", "Pay for work, which fame raises", "yes"),
    ]),
    row(Both, "wages", "Money and goods", "Pay for work, multiplied", &[num("", "Times")]),
    row(Both, "trustfund", "Money and goods", "A trust fund", &[num("", "Level, 1 to 4")]),
    row(Both, "genetechcostmultiplier", "Money and goods", "Price of genetic work", PERCENT),
    row(Both, "transgenicsgenetechcost", "Money and goods", "Price of transgenics", PERCENT),
    row(Sr4, "restricteditemcount", "Money and goods", "Things harder to get than allowed", &[
        num("", "How many"),
    ]),
    row(Sr5, "restrictedgear", "Money and goods", "Things harder to get than allowed", &[
        num("amount", "How many"),
        num("availability", "Up to availability"),
    ]),
    row(Sr5, "availability", "Money and goods", "Availability of everything", NUMBER),
    row(Both, "contactdiscount", "Money and goods", "10% off from a contact", &[
        one("", "Goods", &[("weapons", k("weapons")), ("armor", k("armor")), ("vehicles", k("vehicles"))]),
    ]),
    row(Sr4, "blackmarketdiscount", "Money and goods", "10% off on the black market", NONE),
    row(Sr5, "blackmarketdiscount", "Money and goods", "10% off a kind of goods", NONE)
        .asks("a kind of goods"),
    row(
        Sr5,
        "specialmodificationlimit",
        "Money and goods",
        "Special modifications of weapons",
        NUMBER,
    ),
    row(Sr5, "drugpositiveattributemodifier", "Money and goods", "Drugs raise more", &[
        num("", "Points"),
        one("@category", "Which", &[("Drugs", k("Drugs")), ("Custom Drugs", k("Custom drugs"))]),
    ]),
    // -- Reputation --
    row(Both, "notoriety", "Reputation", "Notoriety", NUMBER),
    row(Sr5, "publicawareness", "Reputation", "Public awareness", NUMBER),
    row(Sr5, "astralreputation", "Reputation", "Astral reputation", NUMBER),
    row(Sr5, "astralreputationwild", "Reputation", "Reputation with wild spirits", NUMBER),
    row(Sr5, "streetcred", "Reputation", "Street cred", NUMBER),
    row(Sr5, "streetcredmultiplier", "Reputation", "Karma for a point of street cred", NUMBER),
    row(Sr5, "erased", "Reputation", "Hardly anyone can find out about the character", NONE),
    row(Sr5, "contactkarma", "Reputation", "Price of each contact", NUMBER),
    row(Sr5, "contactkarmaminimum", "Reputation", "Lowest price of a contact", NUMBER),
    // -- What comes with it --
    row(Both, "addqualities", "What comes with it", "A quality", &[
        of("addquality", "Quality", "qualities/qualities"),
    ]),
    row(Sr5, "critterpowers", "What comes with it", "A power of critters", &[
        of("power", "Power", "critterpowers/powers"),
    ]),
    row(
        Sr5,
        "limitcritterpowercategory",
        "What comes with it",
        "Only critter powers of a category",
        &[of("", "Category", "critterpowers/categories")],
    ),
    row(Sr5, "disablequality", "What comes with it", "Switches a quality off", &[
        of("", "Quality", "qualities/qualities"),
    ]),
    row(Sr5, "freequality", "What comes with it", "A quality that costs nothing", &[
        of("", "Quality", "qualities/qualities"),
    ]),
    row(
        Sr4,
        "freepositivequalities",
        "What comes with it",
        "Points of positive qualities not counted",
        &[num("", "Points")],
    ),
    row(
        Sr4,
        "freenegativequalities",
        "What comes with it",
        "Points of negative qualities not counted",
        &[num("", "Points")],
    ),
    row(Sr5, "metageniclimit", "What comes with it", "Karma of mutations, each way", &[
        num("", "Karma"),
    ])
    .on(On::Quality),
    row(Both, "lookup", "What comes with it", "A line that says what no number has", &[
        txt("", "What to look up"),
    ]),
    row(Both, "selecttext", "What comes with it", "The player writes what it is for", NONE)
        .asks("anything"),
    // -- Vehicles --
    row(Both, "handling", "Vehicles", "Handling", NUMBER).on(On::Vehicle),
    row(Both, "speed", "Vehicles", "Speed", NUMBER).on(On::Vehicle),
    row(Both, "accel", "Vehicles", "Acceleration", NUMBER).on(On::Vehicle),
    row(Both, "body", "Vehicles", "Body", NUMBER).on(On::Vehicle),
    row(Both, "devicerating", "Vehicles", "Device Rating", NUMBER).on(On::Vehicle),
    row(Sr5, "offroadhandling", "Vehicles", "Handling off the road", NUMBER).on(On::Vehicle),
    row(Sr5, "offroadspeed", "Vehicles", "Speed off the road", NUMBER).on(On::Vehicle),
    row(Sr5, "offroadaccel", "Vehicles", "Acceleration off the road", NUMBER).on(On::Vehicle),
    row(Sr5, "seats", "Vehicles", "Seats", NUMBER).on(On::Vehicle),
    row(Sr5, "sensor", "Vehicles", "Sensor", NUMBER).on(On::Vehicle),
    row(Sr5, "pilot", "Vehicles", "Pilot", NUMBER).on(On::Vehicle),
    // -- Drugs --
    row(Sr5, "attribute", "Drugs", "An attribute", &[
        attribute("name"),
        num("value", "Points"),
    ])
    .on(On::Drug),
    row(Sr5, "limit", "Drugs", "A limit", &[
        one("name", "Limit", LIMITS),
        num("value", "Points"),
    ])
    .on(On::Drug),
    row(Sr5, "quality", "Drugs", "A quality while it lasts", &[
        of("", "Quality", "qualities/qualities"),
    ])
    .on(On::Drug),
];

/// Bonuses that the engine applies, but that need more than a few fields, or have a better one
/// above. The raw view takes them.
pub const RAW_ONLY: &[(In, &str)] = &[
    (Sr4, "attribute"),         // specificattribute
    (Sr4, "replaceattributes"), // no SR4 entry has it
    (Sr4, "cyberseeker"),
    (Both, "skilllinkedattribute"), // skillattribute
    (Both, "selectattributes"),     // several picks
    (Sr5, "skillarticulation"),     // of SR4
    (Sr5, "initiativedice"),        // initiativepass
    (Sr5, "initiativediceadd"),
    (Sr5, "throwrangestr"), // throwrange
    (Sr5, "selectpowers"),  // lists of powers
    (Sr5, "allowspellrange"),
    (Sr5, "metamagiclimit"), // one for each grade
    (Sr5, "optionalpowers"), // a list to pick from
    (Sr5, "critterpowerlevels"),
    (Sr5, "selectquality"),    // a list to pick from
    (Sr5, "addware"),          // ids of the data
    (Sr5, "addgear"),          // with parts
    (Sr5, "metageneticlimit"), // metageniclimit
    (Both, "addcontact"),      // only read from qualities
    (Sr5, "friendsinhighplaces"),
    (Sr5, "selectarmor"), // of one armor mod
    (Sr5, "reflexrecorderoptimization"),
    (Both, "adapsin"),
    (Both, "selectspell"),    // a list to pick from
    (Sr5, "selecttradition"), // the same
    (Sr5, "burnoutsway"),
    (Sr5, "dealerconnection"),
    (Sr5, "disablebioware"),
    (Sr5, "disablebiowaregrade"),
    (Sr5, "disablecyberwaregrade"),
    (Sr4, "freespiritpowerpoints"),
];
