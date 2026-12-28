use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::engine::allies::AllyStep;
use crate::engine::feeding::FeedStep;
use crate::engine::habits::HabitStep;
use crate::engine::quickening::QuickenStep;
use crate::engine::sr6_arts::paths::StepTaken;

use crate::model::{
    condition::Condition,
    contacts::Contact,
    house_rules::HouseRules,
    items::{ByHand, Grade, OwnedItem},
    magic::{AdeptPower, ComplexForm, GradeStep, MagicTradition, Spell},
    people::{Entry, Standing, Week},
    qualities::Quality,
    skills::{KnowledgeSkill, Skill},
};

/// All character mutations are ledger events. The current character state
/// is a projection of the base + all events. Events are append-only.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum LedgerEvent {
    /// A shadowrun was completed.
    RunCompleted {
        run_id: String,
        name: String,
        date: String,
        notes: String,
    },
    /// Karma received (from a run, GM award, etc.).
    KarmaReceived {
        amount: i32,
        reason: String,
        run_id: Option<String>,
    },
    /// Karma spent on an improvement.
    KarmaSpent {
        amount: i32,
        description: String,
    },
    /// Nuyen received.
    NuyenReceived {
        amount: i64,
        reason: String,
        run_id: Option<String>,
    },
    /// Nuyen spent.
    NuyenSpent {
        amount: i64,
        description: String,
    },
    /// Gear acquired.
    GearAcquired {
        item_id: String,
        item_name: String,
        cost: i64,
    },
    /// Gear lost or sold.
    GearLost {
        item_id: String,
        item_name: String,
    },
    /// Contact added.
    ContactAdded {
        contact_id: String,
        name: String,
        connection: u8,
        loyalty: u8,
    },
    /// Contact loyalty or connection changed.
    ContactChanged {
        contact_id: String,
        new_connection: u8,
        new_loyalty: u8,
    },
    /// Contact lost (burned, killed, etc.).
    ContactLost {
        contact_id: String,
        reason: String,
    },
    /// Skill improved via karma.
    SkillImproved {
        skill_name: String,
        from: u8,
        to: u8,
        karma_cost: i32,
        /// For a skill the character didn't have before.
        #[serde(default)]
        linked_attribute: Option<String>,
        /// Which exotic skill of that name: what it covers.
        #[serde(default)]
        subject: String,
    },
    /// A new active skill.
    SkillLearned {
        skill: Box<Skill>,
        karma_cost: i32,
    },
    /// All skills of a group improved together, or learned.
    SkillGroupImproved {
        group_name: String,
        /// Names of its skills.
        members: Vec<String>,
        from: u8,
        to: u8,
        karma_cost: i32,
    },
    /// A new knowledge or language skill.
    KnowledgeSkillLearned {
        skill: Box<KnowledgeSkill>,
        karma_cost: i32,
    },
    KnowledgeSkillImproved {
        skill_name: String,
        from: u8,
        to: u8,
        karma_cost: i32,
    },
    SpecializationLearned {
        skill_name: String,
        /// Of a knowledge skill, which can share its name with an active one.
        knowledge: bool,
        specialization: String,
        karma_cost: i32,
    },
    /// SR6: a specialization turned into an expertise.
    ExpertiseLearned {
        skill_name: String,
        specialization: String,
        karma_cost: i32,
    },
    /// Attribute improved via karma.
    AttributeImproved {
        attribute: String,
        from: u8,
        to: u8,
        karma_cost: i32,
    },
    /// Initiation grade increased (mages).
    Initiated {
        new_grade: u8,
        karma_cost: i32,
        #[serde(default)]
        step: GradeStep,
        /// SR5: paid for schooling.
        #[serde(default)]
        nuyen: i64,
    },
    /// SR6: another grade of training to bear augmentations.
    Transhumanized {
        new_grade: u8,
        karma_cost: i32,
    },
    /// SR6: someone mundane gets Magic or Resonance after all.
    Awakened {
        talent: MagicTradition,
        karma_cost: i32,
    },
    /// A spell, ritual or preparation learned.
    SpellLearned {
        spell: Box<Spell>,
        karma_cost: i32,
    },
    /// An adept power taken, or another level of one the character has, by its id.
    PowerChanged {
        power: Box<AdeptPower>,
    },
    /// An adept power given up.
    PowerRemoved {
        power_id: String,
        power_name: String,
    },
    /// A mystic adept has this many power points now.
    PowerPointsChanged {
        points: u8,
        karma_cost: i32,
    },
    /// Submersion grade increased (technomancers).
    Submerged {
        new_grade: u8,
        karma_cost: i32,
        #[serde(default)]
        step: GradeStep,
        /// SR5: paid for schooling.
        #[serde(default)]
        nuyen: i64,
    },
    /// Joined a magical group or a technomancers' network, or left it.
    GroupMembershipChanged {
        member: bool,
        karma_cost: i32,
    },
    /// A complex form learned, or another rating of one the character has, by its id.
    FormChanged {
        form: Box<ComplexForm>,
        karma_cost: i32,
    },
    /// Quality added post-creation.
    QualityAdded {
        quality_id: String,
        quality_name: String,
        karma_cost: i32,
        /// All of it, with the game data its bonuses come from. Older entries only have the name.
        #[serde(default)]
        quality: Option<Box<Quality>>,
    },
    /// Quality removed (bought off).
    QualityRemoved {
        quality_id: String,
        quality_name: String,
        karma_cost: i32,
    },
    /// SR6: a step on a quality path.
    PathStepped {
        step: Box<StepTaken>,
    },
    /// One of the Infected has this much Essence now, in hundredths.
    EssenceDrained {
        now: i32,
        reason: String,
    },
    /// So many hundredths of Essence are gone for good.
    EssenceLost {
        amount: i32,
        reason: String,
    },
    /// SR5: what one of the Infected does with Essence.
    Fed {
        step: FeedStep,
    },
    /// SR4 and SR5: a dose, an Addiction Test or withdrawal.
    Habit {
        step: HabitStep,
    },
    /// SR4 and SR5: a spell that sustains itself for karma.
    Quickening {
        step: QuickenStep,
    },
    /// SR4 and SR5: an ally spirit is called, changed or lost.
    Ally {
        step: AllyStep,
    },
    /// SR4: the character became a cyberzombie, with the powers and lifestyle that belong to it.
    CyberzombieMade {
        items: Vec<OwnedItem>,
    },
    /// An item bought, found or made, with what is in it.
    /// An item, instead of the one with its id if there is one.
    ItemAcquired {
        item: Box<OwnedItem>,
        /// Id of the item it was fitted in. None: carried.
        #[serde(default)]
        parent_id: Option<String>,
        /// What was really paid, whatever it costs by the rules.
        nuyen: i64,
        #[serde(default)]
        karma: i32,
    },
    /// Something about an item changed: worn or not, upgraded, bonded, used up.
    ItemChanged {
        item_id: String,
        item_name: String,
        change: Box<ItemChange>,
        #[serde(default)]
        nuyen: i64,
        #[serde(default)]
        karma: i32,
    },
    /// An item put in another one, or taken out of it, with what is in it.
    ItemMoved {
        item_id: String,
        item_name: String,
        /// Id of the item it goes in. None: carried by itself.
        #[serde(default)]
        parent_id: Option<String>,
    },
    /// An item sold, lost or taken out, with what is in it.
    ItemRemoved {
        item_id: String,
        item_name: String,
        /// What was received for it.
        #[serde(default)]
        nuyen: i64,
        reason: String,
    },
    /// Damage and spent Edge as they are now, all of them, so only the last one counts.
    ConditionChanged {
        now: Box<Condition>,
    },
    /// A new contact, or one that changed, as it is now.
    ContactSaved {
        contact: Box<Contact>,
        karma: i32,
        nuyen: i64,
        reason: String,
    },
    /// Karma or nuyen with the day it was gained or spent, such as in a Chummer file.
    EntryRecorded {
        entry: Entry,
    },
    ReputationChanged {
        what: Standing,
        by: i32,
        /// SR5 and SR6: whom it is with. Empty: everyone.
        faction: String,
        reason: String,
        /// What it cost.
        #[serde(default)]
        karma: i32,
        #[serde(default)]
        nuyen: i64,
        /// SR6: id of a contact who helped, for a point of Loyalty.
        #[serde(default)]
        helper: String,
        /// SR6: heat that reaches a multiple of 10 is heard of by the other factions. Events
        /// from before this was counted don't have it.
        #[serde(default)]
        spreads: bool,
        /// SR5: points given up for a favour of the faction, which there have to be.
        #[serde(default)]
        spent: bool,
    },
    /// SR4 and SR5: street cred given up to be less notorious.
    StreetCredBurned {
        points: i32,
    },
    /// A week of the calendar in the game, as it is now.
    WeekSaved {
        week: Week,
    },
    WeekRemoved {
        year: i32,
        week: u8,
    },
    /// An earlier event no longer counts. Events are never taken out.
    Undone {
        /// How many events came before it.
        position: usize,
        what: String,
    },
    /// The table plays by other house rules or with other books from here on. What was paid
    /// before stays paid.
    HouseRulesChanged {
        house: Box<HouseRules>,
    },
}

/// The parts of an item that changed.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ItemChange {
    pub rating: Option<i32>,
    pub grade: Option<Grade>,
    pub quantity: Option<f64>,
    pub choice: Option<String>,
    pub equipped: Option<bool>,
    pub wireless: Option<bool>,
    pub bonded: Option<bool>,
    pub loaded: Option<String>,
    pub rounds: Option<i32>,
    pub active: Option<bool>,
    pub stored: Option<String>,
    pub array: Option<Vec<usize>>,
    pub overclocked: Option<String>,
    /// Months a lifestyle is paid for.
    pub months: Option<u32>,
    /// What armor has lost: its rating, or ballistic and impact in SR4.
    pub damage: Option<[i32; 2]>,
    /// All of it, as it is now.
    pub by_hand: Option<ByHand>,
    /// It is, or isn't, where an A.I. lives.
    pub home: Option<bool>,
    /// The weapon is held in the hand that isn't the better one.
    pub off_hand: Option<bool>,
    /// SR4: a pirated copy of a program that is up to date now, or a legal one that stays so.
    pub pirated: Option<bool>,
    /// How many doses of the drug work now, once another was taken on top.
    pub doses: Option<u32>,
}

/// Where a drug that works has its doses, if there are several.
pub(crate) const DOSES: &str = "doses";

impl ItemChange {
    pub fn apply(&self, item: &mut OwnedItem) {
        fn set<T: Clone>(to: &mut T, from: &Option<T>) {
            if let Some(value) = from {
                to.clone_from(value);
            }
        }
        set(&mut item.rating, &self.rating);
        set(&mut item.quantity, &self.quantity);
        set(&mut item.choice, &self.choice);
        set(&mut item.equipped, &self.equipped);
        set(&mut item.wireless, &self.wireless);
        set(&mut item.bonded, &self.bonded);
        set(&mut item.loaded, &self.loaded);
        set(&mut item.rounds, &self.rounds);
        set(&mut item.active, &self.active);
        set(&mut item.stored, &self.stored);
        set(&mut item.array, &self.array);
        set(&mut item.overclocked, &self.overclocked);
        set(&mut item.by_hand, &self.by_hand);
        if let (Some(months), Value::Object(data)) = (self.months, &mut item.data) {
            data.insert("months".to_string(), Value::String(months.to_string()));
        }
        if let (Some([rating, impact]), Value::Object(data)) = (self.damage, &mut item.data) {
            let sr4 = data.contains_key("b");
            let fields = if sr4 {
                ["bdamage", "idamage"]
            } else {
                ["damage", ""]
            };
            for (field, lost) in fields.into_iter().zip([rating, impact]) {
                if !field.is_empty() {
                    data.insert(field.to_string(), Value::String(lost.max(0).to_string()));
                }
            }
        }
        if let (Some(home), Value::Object(data)) = (self.home, &mut item.data) {
            let home = if home { "True" } else { "False" };
            data.insert("homenode".to_string(), Value::String(home.to_string()));
        }
        if let (Some(off), Value::Object(data)) = (self.off_hand, &mut item.data) {
            let off = if off { "True" } else { "False" };
            data.insert("offhand".to_string(), Value::String(off.to_string()));
        }
        if let Value::Object(data) = &mut item.data {
            if self.active == Some(false) {
                data.remove(DOSES);
            }
            if let Some(doses) = self.doses {
                data.insert(DOSES.to_string(), Value::String(doses.to_string()));
            }
        }
        if let Some(grade) = &self.grade {
            regrade(item, grade);
        }
    }
}

/// Parts an augmentation came with share its grade.
fn regrade(item: &mut OwnedItem, grade: &Grade) {
    item.grade = Some(grade.clone());
    for part in item.children.iter_mut().filter(|p| p.included) {
        if part.grade.is_some() {
            regrade(part, grade);
        }
    }
}
