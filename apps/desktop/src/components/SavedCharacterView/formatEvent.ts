import type { LedgerEvent } from "../../store/characterStore";

export function formatEvent(evt: LedgerEvent): { label: string; detail: string; color: string } {
  if ("KarmaReceived" in evt) return { label: `+${evt.KarmaReceived.amount} Karma`, detail: evt.KarmaReceived.reason, color: "text-cyber-green" };
  if ("KarmaSpent" in evt) return { label: `-${evt.KarmaSpent.amount} Karma`, detail: evt.KarmaSpent.description, color: "text-cyber-red" };
  if ("NuyenReceived" in evt) return { label: `+¥${evt.NuyenReceived.amount.toLocaleString()}`, detail: evt.NuyenReceived.reason, color: "text-cyber-green" };
  if ("NuyenSpent" in evt) return { label: `-¥${evt.NuyenSpent.amount.toLocaleString()}`, detail: evt.NuyenSpent.description, color: "text-cyber-red" };
  if ("SkillImproved" in evt) return { label: `Skill: ${named(evt.SkillImproved.skill_name, evt.SkillImproved.subject)}`, detail: `${evt.SkillImproved.from} → ${evt.SkillImproved.to} (${evt.SkillImproved.karma_cost}k)`, color: "text-cyber-blue" };
  if ("SkillLearned" in evt) {
    const { skill, karma_cost } = evt.SkillLearned;
    const subject = skill.exotic ? skill.specializations[0]?.name : "";
    return { label: `+ Skill: ${named(skill.name, subject)}`, detail: `${skill.rating} (${karma_cost}k)`, color: "text-cyber-green" };
  }
  if ("SkillGroupImproved" in evt) return { label: `Skill group: ${evt.SkillGroupImproved.group_name}`, detail: `${evt.SkillGroupImproved.from} → ${evt.SkillGroupImproved.to} (${evt.SkillGroupImproved.karma_cost}k)`, color: "text-cyber-blue" };
  if ("KnowledgeSkillLearned" in evt) return { label: `+ Knowledge: ${evt.KnowledgeSkillLearned.skill.name}`, detail: `${evt.KnowledgeSkillLearned.skill.rating} (${evt.KnowledgeSkillLearned.karma_cost}k)`, color: "text-cyber-green" };
  if ("KnowledgeSkillImproved" in evt) return { label: `Knowledge: ${evt.KnowledgeSkillImproved.skill_name}`, detail: `${evt.KnowledgeSkillImproved.from} → ${evt.KnowledgeSkillImproved.to} (${evt.KnowledgeSkillImproved.karma_cost}k)`, color: "text-cyber-blue" };
  if ("SpecializationLearned" in evt) return { label: `Specialization: ${evt.SpecializationLearned.specialization}`, detail: `${evt.SpecializationLearned.skill_name} (${evt.SpecializationLearned.karma_cost}k)`, color: "text-cyber-green" };
  if ("ExpertiseLearned" in evt) return { label: `Expertise: ${evt.ExpertiseLearned.specialization}`, detail: `${evt.ExpertiseLearned.skill_name} (${evt.ExpertiseLearned.karma_cost}k)`, color: "text-cyber-green" };
  if ("AttributeImproved" in evt && evt.AttributeImproved.to < evt.AttributeImproved.from && evt.AttributeImproved.attribute === "edge") return { label: "Burned Edge", detail: `${evt.AttributeImproved.from} → ${evt.AttributeImproved.to}`, color: "text-cyber-red" };
  if ("AttributeImproved" in evt) return { label: `Attr: ${evt.AttributeImproved.attribute}`, detail: `${evt.AttributeImproved.from} → ${evt.AttributeImproved.to} (${evt.AttributeImproved.karma_cost}k)`, color: "text-cyber-blue" };
  if ("ContactChanged" in evt) return { label: `Contact updated`, detail: `C${evt.ContactChanged.new_connection}/L${evt.ContactChanged.new_loyalty}`, color: "text-cyber-blue" };
  if ("ContactAdded" in evt) return { label: `Contact: ${evt.ContactAdded.name}`, detail: `C${evt.ContactAdded.connection}/L${evt.ContactAdded.loyalty}`, color: "text-cyber-green" };
  if ("ContactLost" in evt) return { label: `Contact lost`, detail: evt.ContactLost.reason, color: "text-cyber-red" };
  if ("ContactSaved" in evt) {
    const { contact, karma, reason } = evt.ContactSaved;
    const paid = karma ? ` (${karma}k)` : "";
    return { label: `${reason || "Contact"}: ${contact.name || contact.archetype}`, detail: `C${contact.connection}/L${contact.loyalty}${paid}`, color: "text-cyber-green" };
  }
  if ("EntryRecorded" in evt) {
    const { date, reason, karma, nuyen } = evt.EntryRecorded.entry;
    const amounts = [karma && `${plus(karma)} Karma`, nuyen && `${plus(nuyen)}¥`].filter(Boolean).join(", ");
    return { label: amounts, detail: [date.slice(0, 10), reason].filter(Boolean).join(" "), color: karma + nuyen < 0 ? "text-cyber-red" : "text-cyber-green" };
  }
  if ("ReputationChanged" in evt) {
    const { what, by, faction, reason } = evt.ReputationChanged;
    const name = what.replace(/([a-z])([A-Z])/g, "$1 $2");
    return { label: `${named(name, faction)} ${plus(by)}`, detail: reason, color: "text-cyber-blue" };
  }
  if ("StreetCredBurned" in evt) return { label: "Burned street cred", detail: `${evt.StreetCredBurned.points}`, color: "text-cyber-red" };
  if ("WeekSaved" in evt) return { label: `Week ${evt.WeekSaved.week.week} of ${evt.WeekSaved.week.year}`, detail: evt.WeekSaved.week.notes, color: "text-cyber-blue" };
  if ("WeekRemoved" in evt) return { label: `− Week ${evt.WeekRemoved.week} of ${evt.WeekRemoved.year}`, detail: "", color: "text-cyber-red" };
  if ("Undone" in evt) return { label: "Taken back", detail: evt.Undone.what, color: "text-cyber-red" };
  if ("SpellLearned" in evt) return { label: `Learned ${evt.SpellLearned.spell.name}`, detail: `${evt.SpellLearned.karma_cost}k`, color: "text-cyber-purple" };
  if ("PowerChanged" in evt) return { label: evt.PowerChanged.power.name, detail: evt.PowerChanged.power.granted ? "Comes with something else" : evt.PowerChanged.power.levels ? `level ${evt.PowerChanged.power.rating}` : "learned", color: "text-cyber-purple" };
  if ("PowerRemoved" in evt) return { label: `− ${evt.PowerRemoved.power_name}`, detail: "", color: "text-cyber-red" };
  if ("PowerPointsChanged" in evt) return { label: `Power points: ${evt.PowerPointsChanged.points}`, detail: `${evt.PowerPointsChanged.karma_cost}k`, color: "text-cyber-purple" };
  if ("GroupMembershipChanged" in evt) return { label: evt.GroupMembershipChanged.member ? "Joined a group" : "Left the group", detail: `${evt.GroupMembershipChanged.karma_cost}k`, color: "text-cyber-purple" };
  if ("Initiated" in evt) return { label: `Initiated Grade ${evt.Initiated.new_grade}`, detail: `${evt.Initiated.karma_cost}k`, color: "text-cyber-purple" };
  if ("Submerged" in evt) return { label: `Submerged Grade ${evt.Submerged.new_grade}`, detail: `${evt.Submerged.karma_cost}k`, color: "text-cyber-blue" };
  if ("FormChanged" in evt) {
    const { form, karma_cost } = evt.FormChanged;
    const label = form.rating > 1 ? form.name : `Learned ${form.name}`;
    return { label, detail: (form.rating > 0 ? `rating ${form.rating} ` : "") + (form.free ? "free with a grade" : `(${karma_cost}k)`), color: "text-cyber-blue" };
  }
  if ("ItemAcquired" in evt) return { label: `+ ${evt.ItemAcquired.item.name}`, detail: [evt.ItemAcquired.nuyen && `¥${evt.ItemAcquired.nuyen.toLocaleString()}`, evt.ItemAcquired.karma && `${evt.ItemAcquired.karma}k`].filter(Boolean).join(", ") || "free", color: "text-cyber-green" };
  if ("ItemChanged" in evt) return { label: evt.ItemChanged.item_name, detail: describeChange(evt.ItemChanged.change) + (evt.ItemChanged.karma ? ` (${evt.ItemChanged.karma}k)` : ""), color: "text-cyber-blue" };
  if ("ConditionChanged" in evt) {
    const { physical, stun, edge_spent, edge_gained = 0, matrix, vehicles } = evt.ConditionChanged.now;
    const boxes = (all: Record<string, number>) => Object.values(all).reduce((sum, n) => sum + n, 0);
    const parts = [[physical, "physical"], [stun, "stun"], [boxes(matrix), "Matrix"], [boxes(vehicles), "on vehicles"], [edge_spent, "Edge spent"], [edge_gained, "extra Edge"]] as const;
    return { label: "Damage", detail: parts.filter(([n]) => n > 0).map(([n, what]) => `${n} ${what}`).join(", ") || "none left", color: "text-cyber-red" };
  }
  if ("HouseRulesChanged" in evt) return { label: "House rules changed", detail: evt.HouseRulesChanged.house.name || "", color: "text-cyber-yellow" };
  if ("ItemMoved" in evt) return { label: evt.ItemMoved.item_name, detail: evt.ItemMoved.parent_id ? "put in something else" : "taken out", color: "text-cyber-blue" };
  if ("ItemRemoved" in evt) return { label: `− ${evt.ItemRemoved.item_name}`, detail: evt.ItemRemoved.nuyen ? `${evt.ItemRemoved.reason}, ¥${evt.ItemRemoved.nuyen.toLocaleString()}` : evt.ItemRemoved.reason, color: "text-cyber-red" };
  if ("QualityAdded" in evt) return { label: `+ ${evt.QualityAdded.quality_name}`, detail: evt.QualityAdded.quality?.free ? "Comes with something else" : `${evt.QualityAdded.karma_cost}k`, color: "text-cyber-green" };
  if ("QualityRemoved" in evt) return { label: `− ${evt.QualityRemoved.quality_name}`, detail: `${evt.QualityRemoved.karma_cost}k`, color: "text-cyber-red" };
  if ("PathStepped" in evt) {
    const { name, data, choice, karma, nuyen, gained } = evt.PathStepped.step;
    const parts = [choice, ...gained.map((q) => q.name), karma > 0 && `${karma}k`, karma < 0 && `+${-karma} karma`, nuyen > 0 && `¥${nuyen.toLocaleString()}`];
    return { label: `${data.path}: ${name}`, detail: parts.filter(Boolean).join(", "), color: "text-cyber-purple" };
  }
  if ("CyberzombieMade" in evt) return { label: "Became a cyberzombie", detail: evt.CyberzombieMade.items.map((i) => i.name).join(", "), color: "text-cyber-purple" };
  if ("EssenceLost" in evt) return { label: `Essence lost: ${(evt.EssenceLost.amount / 100).toFixed(2)}`, detail: evt.EssenceLost.reason, color: "text-cyber-purple" };
  if ("EssenceDrained" in evt) return { label: `Essence: ${(evt.EssenceDrained.now / 100).toFixed(2)}`, detail: evt.EssenceDrained.reason, color: "text-cyber-purple" };
  return { label: "Event", detail: JSON.stringify(evt), color: "text-cyber-text-dim" };
}

const plus = (n: number) => (n > 0 ? "+" : "−") + Math.abs(n).toLocaleString();

const named = (name: string, subject?: string) => (subject ? `${name} (${subject})` : name);

function describeChange(change: object): string {
  const parts = Object.entries(change).filter(([, v]) => v !== null && v !== undefined);
  return parts
    .map(([key, v]) => {
      if (key === "equipped") return v ? "put on" : "taken off";
      if (key === "loaded") return v ? "loaded" : "unloaded";
      if (key === "active") return v ? "in use" : "no longer in use";
      if (key === "stored") return v ? `left at ${v}` : "carried again";
      if (key === "damage") return `damaged: ${(v as number[]).filter((n, i) => i === 0 || n > 0).join(" / ")}`;
      if (key === "months") return `paid for ${v} months ahead`;
      if (key === "by_hand") return "what is written by hand";
      if (key === "array") return "attributes swapped";
      if (key === "overclocked") return v ? `${v} overclocked` : "not overclocked";
      if (typeof v === "boolean") return v ? key : `not ${key}`;
      return `${key} ${typeof v === "object" ? (v as { name: string }).name : v}`;
    })
    .join(", ");
}
