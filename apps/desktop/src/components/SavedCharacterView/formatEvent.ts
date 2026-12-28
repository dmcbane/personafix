import type { LedgerEvent } from "../../store/characterStore";
import { traditionLabel } from "../../store/helpers";
import { attributeShown, skillShown, specShown } from "../../store/helpers";
import { reasonShown } from "../../store/reasons";
import type { Standing } from "../../store/types";
import { anything, decimal, k, name, num, t } from "../../lang";

const RED = "text-cyber-red";
const GREEN = "text-cyber-green";
const BLUE = "text-cyber-blue";
const PURPLE = "text-cyber-purple";

export function formatEvent(evt: LedgerEvent): { label: string; detail: string; color: string } {
  if ("KarmaReceived" in evt) return { label: t("{n} Karma", { n: `+${evt.KarmaReceived.amount}` }), detail: reasonShown(evt.KarmaReceived.reason), color: GREEN };
  if ("KarmaSpent" in evt) return { label: t("{n} Karma", { n: `-${evt.KarmaSpent.amount}` }), detail: reasonShown(evt.KarmaSpent.description), color: RED };
  if ("NuyenReceived" in evt) return { label: `+¥${num(evt.NuyenReceived.amount)}`, detail: reasonShown(evt.NuyenReceived.reason), color: GREEN };
  if ("NuyenSpent" in evt) return { label: `-¥${num(evt.NuyenSpent.amount)}`, detail: reasonShown(evt.NuyenSpent.description), color: RED };
  if ("SkillImproved" in evt) {
    const { skill_name, subject, from, to, karma_cost } = evt.SkillImproved;
    return { label: t("Skill: {name}", { name: learned(skill_name, subject) }), detail: raised(from, to, karma_cost), color: BLUE };
  }
  if ("SkillLearned" in evt) {
    const { skill, karma_cost } = evt.SkillLearned;
    const subject = skill.exotic ? skill.specializations[0]?.name : "";
    return { label: t("+ Skill: {name}", { name: learned(skill.name, subject) }), detail: `${skill.rating} (${karma_cost}k)`, color: GREEN };
  }
  if ("SkillGroupImproved" in evt) {
    const { group_name, from, to, karma_cost } = evt.SkillGroupImproved;
    return { label: t("Skill group: {name}", { name: name("skills/skillgroups", group_name) }), detail: raised(from, to, karma_cost), color: BLUE };
  }
  if ("KnowledgeSkillLearned" in evt) {
    const { skill, karma_cost } = evt.KnowledgeSkillLearned;
    return { label: t("+ Knowledge: {name}", { name: skillShown(skill.name) }), detail: `${skill.rating} (${karma_cost}k)`, color: GREEN };
  }
  if ("KnowledgeSkillImproved" in evt) {
    const { skill_name, from, to, karma_cost } = evt.KnowledgeSkillImproved;
    return { label: t("Knowledge: {name}", { name: skillShown(skill_name) }), detail: raised(from, to, karma_cost), color: BLUE };
  }
  if ("SpecializationLearned" in evt) {
    const { specialization, skill_name, karma_cost } = evt.SpecializationLearned;
    return { label: t("Specialization: {name}", { name: specShown(specialization) }), detail: `${skillShown(skill_name)} (${karma_cost}k)`, color: GREEN };
  }
  if ("ExpertiseLearned" in evt) {
    const { specialization, skill_name, karma_cost } = evt.ExpertiseLearned;
    return { label: t("Expertise: {name}", { name: specShown(specialization) }), detail: `${skillShown(skill_name)} (${karma_cost}k)`, color: GREEN };
  }
  if ("AttributeImproved" in evt) {
    const { attribute, from, to, karma_cost } = evt.AttributeImproved;
    if (to < from && attribute === "edge") return { label: t("Burned Edge"), detail: `${from} → ${to}`, color: RED };
    return { label: t("Attr: {name}", { name: attributeShown(attribute) }), detail: raised(from, to, karma_cost), color: BLUE };
  }
  if ("ContactChanged" in evt) return { label: t("Contact updated"), detail: ratings(evt.ContactChanged.new_connection, evt.ContactChanged.new_loyalty), color: BLUE };
  if ("ContactAdded" in evt) return { label: t("Contact: {name}", { name: evt.ContactAdded.name }), detail: ratings(evt.ContactAdded.connection, evt.ContactAdded.loyalty), color: GREEN };
  if ("ContactLost" in evt) return { label: t("Contact lost"), detail: evt.ContactLost.reason, color: RED };
  if ("ContactSaved" in evt) {
    const { contact, karma, reason } = evt.ContactSaved;
    const paid = karma ? ` (${karma}k)` : "";
    const why = reason ? reasonShown(reason) : t("Contact");
    return { label: `${why}: ${contact.name || anything(contact.archetype)}`, detail: ratings(contact.connection, contact.loyalty) + paid, color: GREEN };
  }
  if ("EntryRecorded" in evt) {
    const { date, reason, karma, nuyen } = evt.EntryRecorded.entry;
    const amounts = [karma && t("{n} Karma", { n: plus(karma) }), nuyen && `${plus(nuyen)}¥`].filter(Boolean).join(", ");
    return { label: amounts, detail: [date.slice(0, 10), reasonShown(reason)].filter(Boolean).join(" "), color: karma + nuyen < 0 ? RED : GREEN };
  }
  if ("ReputationChanged" in evt) {
    const { what, by, faction, reason } = evt.ReputationChanged;
    const standing = t(STANDINGS[what]);
    return { label: `${faction ? `${standing} (${faction})` : standing} ${plus(by)}`, detail: reasonShown(reason), color: BLUE };
  }
  if ("StreetCredBurned" in evt) return { label: t("Burned street cred"), detail: `${evt.StreetCredBurned.points}`, color: RED };
  if ("RunCompleted" in evt) return { label: t("Run: {name}", { name: evt.RunCompleted.name }), detail: evt.RunCompleted.notes, color: BLUE };
  if ("WeekSaved" in evt) {
    const { week, year, notes } = evt.WeekSaved.week;
    return { label: t("Week {week} of {year}", { week, year }), detail: notes, color: BLUE };
  }
  if ("WeekRemoved" in evt) {
    const { week, year } = evt.WeekRemoved;
    return { label: `− ${t("Week {week} of {year}", { week, year })}`, detail: "", color: RED };
  }
  if ("Undone" in evt) return { label: t("Taken back"), detail: reasonShown(evt.Undone.what), color: RED };
  if ("SpellLearned" in evt) return { label: t("Learned {name}", { name: name("spells/spells", evt.SpellLearned.spell.name) }), detail: `${evt.SpellLearned.karma_cost}k`, color: PURPLE };
  if ("PowerChanged" in evt) {
    const { power } = evt.PowerChanged;
    return {
      label: name("powers/powers", power.name),
      detail: power.granted ? t("Comes with something else") : power.levels ? t("level {n}", { n: power.rating }) : t("learned"),
      color: PURPLE,
    };
  }
  if ("PowerRemoved" in evt) return { label: `− ${name("powers/powers", evt.PowerRemoved.power_name)}`, detail: "", color: RED };
  if ("PowerPointsChanged" in evt) return { label: t("Power points: {points}", { points: evt.PowerPointsChanged.points }), detail: `${evt.PowerPointsChanged.karma_cost}k`, color: PURPLE };
  if ("GroupMembershipChanged" in evt) return { label: evt.GroupMembershipChanged.member ? t("Joined a group") : t("Left the group"), detail: `${evt.GroupMembershipChanged.karma_cost}k`, color: PURPLE };
  if ("Transhumanized" in evt) return { label: t("Transhumanism grade {new_grade}", { new_grade: evt.Transhumanized.new_grade }), detail: `${evt.Transhumanized.karma_cost}k`, color: PURPLE };
  if ("Awakened" in evt) return { label: `${t("Awakened")}: ${traditionLabel(evt.Awakened.talent)}`, detail: `${evt.Awakened.karma_cost}k`, color: PURPLE };
  if ("Initiated" in evt) return { label: t("Initiated Grade {n}", { n: evt.Initiated.new_grade }), detail: `${evt.Initiated.karma_cost}k`, color: PURPLE };
  if ("Submerged" in evt) return { label: t("Submerged Grade {n}", { n: evt.Submerged.new_grade }), detail: `${evt.Submerged.karma_cost}k`, color: BLUE };
  if ("FormChanged" in evt) {
    const { form, karma_cost } = evt.FormChanged;
    const called = name("complexforms/complexforms", form.name);
    const paid = form.free ? t("free with a grade") : `(${karma_cost}k)`;
    return {
      label: form.rating > 1 ? called : t("Learned {name}", { name: called }),
      detail: form.rating > 0 ? `${t("rating {n}", { n: form.rating })} ${paid}` : paid,
      color: BLUE,
    };
  }
  if ("ItemAcquired" in evt) {
    const { item, nuyen, karma } = evt.ItemAcquired;
    return { label: `+ ${name([item.kind, ""], item.name)}`, detail: [nuyen && `¥${num(nuyen)}`, karma && `${karma}k`].filter(Boolean).join(", ") || t("free"), color: GREEN };
  }
  if ("ItemChanged" in evt) return { label: anything(evt.ItemChanged.item_name), detail: describeChange(evt.ItemChanged.change) + (evt.ItemChanged.karma ? ` (${evt.ItemChanged.karma}k)` : ""), color: BLUE };
  if ("ConditionChanged" in evt) {
    const { physical, stun, edge_spent, edge_gained = 0, edge_bank = 0, matrix, vehicles, animal } = evt.ConditionChanged.now;
    const boxes = (all: Record<string, number>) => Object.values(all).reduce((sum, n) => sum + n, 0);
    const parts = [
      physical > 0 && t("{n} physical", { n: physical }),
      stun > 0 && t("{n} stun", { n: stun }),
      boxes(matrix) > 0 && t("{n} Matrix", { n: boxes(matrix) }),
      boxes(vehicles) > 0 && t("{n} on vehicles", { n: boxes(vehicles) }),
      edge_spent > 0 && t("{n} Edge spent", { n: edge_spent }),
      edge_gained > 0 && t("{n} extra Edge", { n: edge_gained }),
      edge_bank > 0 && t("{n} Edge in the bank", { n: edge_bank }),
      animal && t("in the animal form"),
    ];
    return { label: t("Damage"), detail: parts.filter(Boolean).join(", ") || t("none left"), color: RED };
  }
  if ("HouseRulesChanged" in evt) return { label: t("House rules changed"), detail: evt.HouseRulesChanged.house.name || "", color: "text-cyber-yellow" };
  if ("ItemMoved" in evt) return { label: anything(evt.ItemMoved.item_name), detail: evt.ItemMoved.parent_id ? t("put in something else") : t("taken out"), color: BLUE };
  if ("ItemRemoved" in evt) {
    const { item_name, nuyen, reason } = evt.ItemRemoved;
    return { label: `− ${anything(item_name)}`, detail: nuyen ? `${reasonShown(reason)}, ¥${num(nuyen)}` : reasonShown(reason), color: RED };
  }
  if ("QualityAdded" in evt) return { label: `+ ${name("qualities/qualities", evt.QualityAdded.quality_name)}`, detail: evt.QualityAdded.quality?.free ? t("Comes with something else") : `${evt.QualityAdded.karma_cost}k`, color: GREEN };
  if ("QualityRemoved" in evt) return { label: `− ${name("qualities/qualities", evt.QualityRemoved.quality_name)}`, detail: `${evt.QualityRemoved.karma_cost}k`, color: RED };
  if ("PathStepped" in evt) {
    const { name: step, data, choice, karma, nuyen, gained } = evt.PathStepped.step;
    const parts = [choice && anything(choice), ...gained.map((q) => name("qualities/qualities", q.name)), karma > 0 && `${karma}k`, karma < 0 && t("+{n} karma", { n: -karma }), nuyen > 0 && `¥${num(nuyen)}`];
    return { label: `${anything(String(data.path))}: ${anything(step)}`, detail: parts.filter(Boolean).join(", "), color: PURPLE };
  }
  if ("CyberzombieMade" in evt) return { label: t("Became a cyberzombie"), detail: evt.CyberzombieMade.items.map((i) => name([i.kind, ""], i.name)).join(", "), color: PURPLE };
  if ("EssenceLost" in evt) return { label: t("Essence lost: {n}", { n: num(evt.EssenceLost.amount / 100, 2) }), detail: reasonShown(evt.EssenceLost.reason), color: PURPLE };
  if ("EssenceDrained" in evt) return { label: t("Essence: {n}", { n: num(evt.EssenceDrained.now / 100, 2) }), detail: reasonShown(evt.EssenceDrained.reason), color: PURPLE };
  if ("Fed" in evt) {
    const { step } = evt.Fed;
    if (step === "BoostsOver") return { label: t("Essence boosts are over"), detail: "", color: PURPLE };
    if ("Boosted" in step) return { label: t("Essence into {name}", { name: t(step.Boosted.attribute) }), detail: "", color: PURPLE };
    const { karma } = step.Reconnected;
    return { label: t("Magic reconnected"), detail: karma > 0 ? `${karma}k` : t("with a geas"), color: PURPLE };
  }
  if ("Ally" in evt) {
    const { step } = evt.Ally;
    if ("Lost" in step) return { label: t("Ally spirit lost: {name}", { name: step.Lost.name }), detail: "", color: PURPLE };
    return { label: t("Ally spirit: {name}", { name: step.Bound.ally.name }), detail: `${step.Bound.karma}k`, color: PURPLE };
  }
  if ("Quickening" in evt) {
    const { step } = evt.Quickening;
    const spell = (called: string) => name("spells/spells", called);
    if ("Ended" in step) return { label: t("{name} isn't quickened any longer", { name: spell(step.Ended.name) }), detail: "", color: PURPLE };
    return { label: t("Quickened {name}", { name: spell(step.Quickened.spell.name) }), detail: `${step.Quickened.spell.karma}k`, color: PURPLE };
  }
  if ("Habit" in evt) {
    const { step } = evt.Habit;
    const drug = (called: string) => name(["drugs/drugs", "gear/gears"], called);
    if ("Used" in step) return { label: t("Used {name}", { name: drug(step.Used.substance.name) }), detail: "", color: PURPLE };
    if ("Dropped" in step) return { label: t("{name} isn't followed any longer", { name: drug(step.Dropped.substance) }), detail: "", color: PURPLE };
    if ("Withdrawal" in step) {
      const { substance, on } = step.Withdrawal;
      return { label: on ? t("Withdrawal: {name}", { name: drug(substance) }) : t("Withdrawal is over: {name}", { name: drug(substance) }), detail: "", color: PURPLE };
    }
    if ("StayedClean" in step) {
      const { substance, failed } = step.StayedClean;
      return { label: failed ? t("Couldn't stay clean: {name}", { name: drug(substance) }) : t("Stayed clean: {name}", { name: drug(substance) }), detail: "", color: PURPLE };
    }
    if ("Eased" in step) return { label: t("One level less: {name}", { name: drug(step.Eased.substance) }), detail: `${step.Eased.karma_cost}k`, color: PURPLE };
    if ("Belongs" in step) return { label: t("What {name} belongs to", { name: drug(step.Belongs.substance) }), detail: "", color: PURPLE };
    const { substance, failed, quality, attribute } = step.Tested;
    return {
      label: failed ? t("Hooked on {name}", { name: drug(substance.name) }) : t("Resisted {name}", { name: drug(substance.name) }),
      detail: quality ? name("qualities/qualities", quality.name) : attribute && `${t(attribute)} −1`,
      color: PURPLE,
    };
  }
  return { label: t("Event"), detail: JSON.stringify(evt), color: "text-cyber-text-dim" };
}

const STANDINGS: Record<Standing, string> = {
  StreetCred: k("Street Cred"),
  Notoriety: k("Notoriety"),
  PublicAwareness: k("Public Awareness"),
  Astral: k("Astral"),
  Wild: k("Wild"),
  Reputation: k("Reputation"),
  Heat: k("Heat"),
};

const plus = (n: number) => (n > 0 ? "+" : "−") + num(Math.abs(n));

const learned = (skill: string, subject?: string) => (subject ? `${skillShown(skill)} (${specShown(subject)})` : skillShown(skill));

const raised = (from: number, to: number, karma: number) => `${from} → ${to} (${karma}k)`;

const ratings = (connection: number, loyalty: number) => t("C{connection}/L{loyalty}", { connection, loyalty });

type Change = Extract<LedgerEvent, { ItemChanged: unknown }>["ItemChanged"]["change"];

function describeChange(change: Change): string {
  const { rating, grade, quantity, choice, equipped, wireless, bonded, loaded, rounds, active, stored, array, overclocked, by_hand, months, damage, home, off_hand, pirated, doses } = change;
  const there = <T>(value: T | null | undefined): value is T => value !== null && value !== undefined;
  const either = (value: boolean | null | undefined, yes: string, no: string) => there(value) && (value ? t(yes) : t(no));
  // In the order it was written.
  const said: Record<keyof Change, string | false> = {
    rating: there(rating) && t("rating {n}", { n: rating }),
    grade: there(grade) && t("grade {name}", { name: name(["cyberware/grades", "bioware/grades"], grade.name) }),
    quantity: there(quantity) && t("quantity {n}", { n: decimal(quantity) }),
    choice: there(choice) && t("choice {name}", { name: anything(choice) }),
    equipped: either(equipped, k("put on"), k("taken off")),
    wireless: either(wireless, k("wireless"), k("not wireless")),
    bonded: either(bonded, k("bonded"), k("not bonded")),
    loaded: there(loaded) && (loaded ? t("loaded") : t("unloaded")),
    rounds: there(rounds) && t("rounds {n}", { n: rounds }),
    active: either(active, k("in use"), k("no longer in use")),
    stored: there(stored) && (stored ? t("left at {place}", { place: stored }) : t("carried again")),
    array: there(array) && t("attributes swapped"),
    overclocked: there(overclocked) && (overclocked ? t("{name} overclocked", { name: t(overclocked) }) : t("not overclocked")),
    by_hand: there(by_hand) && t("what is written by hand"),
    months: there(months) && t("paid for {n} months ahead", { n: months }),
    damage: there(damage) && t("damaged: {n}", { n: damage.filter((n, i) => i === 0 || n > 0).join(" / ") }),
    home: either(home, k("home"), k("not home")),
    off_hand: either(off_hand, k("in the off hand"), k("in the better hand")),
    pirated: either(pirated, k("pirated, and patched"), k("a legal copy")),
    doses: !!doses && t("another dose"),
  };
  return Object.keys(change)
    .map((key) => said[key as keyof Change])
    .filter(Boolean)
    .join(", ");
}
