import { About } from "./BookText";
import { useState } from "react";
import {
  useCharacterStore,
  isPointBuy,
  isSr4Priority,
  KNOWLEDGE_SKILL_CATEGORIES,
  type Skill,
  type KnowledgeSkill,
} from "../store/characterStore";
import KarmaStepper from "./KarmaStepper";
import MartialArtsPanel from "./MartialArtsPanel";
import Suggest from "./Suggest";
import { useGameDataStore } from "../store/gameDataStore";
import { finds, name as named, rich, said, sorted, t, tn, type Said } from "../lang";

const skillShown = (skill: string) => named("skills/skills", skill);
const groupShown = (group: string) => named("skills/skillgroups", group);
const categoryShown = (category: string) => named("skills/categories", category);
const specShown = (spec: string) => named(["skills/specs", ""], spec);
const knowledgeShown = (skill: string) => named(["skills/knowledgeskills", ""], skill);

const FALLBACK_SKILLS = [
  { name: "Pistols", attr: "AGI" },
  { name: "Automatics", attr: "AGI" },
  { name: "Longarms", attr: "AGI" },
  { name: "Blades", attr: "AGI" },
  { name: "Clubs", attr: "AGI" },
  { name: "Unarmed Combat", attr: "AGI" },
  { name: "Dodge", attr: "REA" },
  { name: "Sneaking", attr: "AGI" },
  { name: "Perception", attr: "INT" },
  { name: "Intimidation", attr: "CHA" },
  { name: "Negotiation", attr: "CHA" },
  { name: "Con", attr: "CHA" },
  { name: "Etiquette", attr: "CHA" },
  { name: "First Aid", attr: "LOG" },
  { name: "Electronics", attr: "LOG" },
  { name: "Hacking", attr: "LOG" },
  { name: "Pilot Ground Craft", attr: "REA" },
  { name: "Running", attr: "STR" },
  { name: "Swimming", attr: "BOD" },
  { name: "Gymnastics", attr: "AGI" },
];

/** Some of it is a life module's, so it can't be taken off as a whole. */
function fromModule(skill: Skill): boolean {
  return (skill.free_karma ?? 0) > 0 || skill.specializations.some((s) => s.free);
}

export default function SkillPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  const addSkill = useCharacterStore((s) => s.addSkill);
  const removeSkill = useCharacterStore((s) => s.removeSkill);
  const setSkillGroup = useCharacterStore((s) => s.setSkillGroup);
  const updateSkillRating = useCharacterStore((s) => s.updateSkillRating);
  const addSpecialization = useCharacterStore((s) => s.addSpecialization);
  const removeSpecialization = useCharacterStore((s) => s.removeSpecialization);
  const addKnowledgeSkill = useCharacterStore((s) => s.addKnowledgeSkill);
  const removeKnowledgeSkill = useCharacterStore((s) => s.removeKnowledgeSkill);
  const changeSkillKarma = useCharacterStore((s) => s.changeSkillKarma);
  const changeGroupKarma = useCharacterStore((s) => s.changeGroupKarma);
  const changeKnowledgeRating = useCharacterStore((s) => s.changeKnowledgeRating);
  const changeKnowledgeKarma = useCharacterStore((s) => s.changeKnowledgeKarma);
  const setSpecializationKarma = useCharacterStore((s) => s.setSpecializationKarma);
  const setFreeSkill = useCharacterStore((s) => s.setFreeSkill);
  const freeSkillRating = useCharacterStore((s) => s.freeSkillRating);
  const freeSkillNames = useCharacterStore((s) => s.freeSkillNames);
  const freeGroups = useCharacterStore((s) => s.freeGroups);
  const setFreeGroup = useCharacterStore((s) => s.setFreeGroup);
  const validate = useCharacterStore((s) => s.validate);
  const learning = useCharacterStore((s) => s.learning);
  const nativeLanguages = useCharacterStore((s) => s.nativeLanguages);
  const gameSkills = useGameDataStore((s) => s.skills);
  const gameDataLoaded = useGameDataStore((s) => s.loaded);
  const [selectedSkill, setSelectedSkill] = useState("");
  const [subject, setSubject] = useState("");
  const [search, setSearch] = useState("");
  const [attrFilter, setAttrFilter] = useState<string>("all");
  const [specInputs, setSpecInputs] = useState<Record<string, string>>({});
  const [knowledgeName, setKnowledgeName] = useState("");
  const [knowledgeCategory, setKnowledgeCategory] = useState<string>(KNOWLEDGE_SKILL_CATEGORIES[0]);
  const [knowledgeRating, setKnowledgeRating] = useState(1);
  const [knowledgeSpec, setKnowledgeSpec] = useState("");
  const [knowledgeNative, setKnowledgeNative] = useState(false);
  const [selectedGroup, setSelectedGroup] = useState("");

  const rules = useCharacterStore((s) => s.rules);

  if (!draft) return null;

  const maxRating = rules.skill_at_creation ?? 6;
  const facts = (name: string) => learning?.skills.find((r) => r.name === name);
  const maxOf = (name: string) => facts(name)?.most ?? maxRating;
  // Other reasons are about play, where prices and limits differ.
  const barred = (blocked: Said | undefined) =>
    blocked && /^(Needs|Can't)/.test(blocked.english) ? said(blocked) : "";
  const exotic = (name: string) => facts(name)?.exotic ?? name.startsWith("Exotic ");
  const natives = draft.knowledge_skills.filter((k) => k.native).length;

  const pointBuy = isPointBuy(draft);
  const sr5 = draft.edition === "SR5";
  // With priorities, points and karma are spent separately.
  const isSR5 = sr5 && !pointBuy;
  const priority = isSR5 || isSr4Priority(draft);
  const line = (key: string) => budget.find((b) => b.key === key);
  const sr5SkillSpent = line("skills")?.spent ?? 0;
  const sr5SkillAlloc = line("skills")?.available ?? 0;
  const sr5GroupAlloc = line("skill_groups")?.available ?? 0;

  // Use game data if loaded, otherwise fallback
  const skillSource = gameDataLoaded
    ? gameSkills.map((gs) => ({ name: gs.name, attr: gs.linked_attribute, id: gs.id, group: gs.skill_group, category: gs.category }))
    : FALLBACK_SKILLS.map((s) => ({ ...s, group: null, category: "", id: s.name.toLowerCase().replace(/ /g, "_") }));

  // Collect unique attributes for filter buttons
  const uniqueAttrs = [...new Set(skillSource.map((s) => s.attr))].sort();

  const groups = new Map<string, string[]>();
  for (const s of skillSource) {
    if (s.group) groups.set(s.group, [...(groups.get(s.group) ?? []), s.name]);
  }
  const groupRating = new Map(
    draft.skill_groups.flatMap((g) => g.skills.map((name) => [name, g.rating] as const)),
  );
  // The priority's free skills are magical or matrix ones; an adept can choose any.
  const canBeFree = ({ name, category }: Skill) =>
    freeSkillNames ? freeSkillNames.includes(name) :
    draft.magic_tradition === "Adept" ||
    (draft.magic_tradition === "Technomancer"
      ? ["Resonance Active", "Technical Active"].includes(category)
      : category === "Magical Active");
  const maxGroupRating = rules.group_at_creation ?? (sr5 ? 6 : 4);

  const aboveGroup = (rules.skills_above_group ?? (sr5 ? 1 : 0)) !== 0;
  const pointsAboveGroup = (rules.points_above_group ?? 0) !== 0;
  const inGroup = (skill: Skill) => (groupRating.get(skill.name) ?? 0) > 0;
  const onlyKarma = (skill: Skill) => inGroup(skill) && !pointsAboveGroup;
  /** Whether its specializations can't be paid for with points. */
  const karmaSpecialization = (skill: Skill) => {
    const own = skill.rating - (groupRating.get(skill.name) ?? 0) - (skill.free_karma ?? 0);
    const karma = onlyKarma(skill) ? own : Math.min(skill.karma ?? 0, own);
    const learned = karma > 0 && karma >= own && !rules.points_for_specialization;
    return learned || (inGroup(skill) && rules.specialization_breaks_group !== 0);
  };

  const availableSkills = skillSource
    .filter((cs) => aboveGroup || !groupRating.has(cs.name))
    // One exotic skill can be had for several weapons.
    .filter((cs) => exotic(cs.name) || !draft.skills.some((s) => s.name === cs.name))
    .filter((cs) => attrFilter === "all" || cs.attr === attrFilter)
    .filter((cs) =>
      finds(search, cs.name, skillShown(cs.name)),
    );

  const handleAddSkill = () => {
    const skillDef = skillSource.find((s) => s.name === selectedSkill);
    if (!skillDef) return;
    const covers = exotic(skillDef.name) ? subject.trim() : "";
    const id = skillDef.id || skillDef.name.toLowerCase().replace(/ /g, "_");

    const skill: Skill = {
      id: covers ? `${id}:${covers}` : id,
      name: skillDef.name,
      linked_attribute: skillDef.attr,
      group: skillDef.group,
      rating: (groupRating.get(skillDef.name) ?? 0) + 1,
      karma: isSR5 && groupRating.has(skillDef.name) && !pointsAboveGroup ? 1 : 0,
      specializations: covers ? [{ name: covers, bonus: 2 }] : [],
      category: skillDef.category,
      exotic: exotic(skillDef.name),
    };

    addSkill(skill);
    setSelectedSkill("");
    setSubject("");
    validate();
  };

  const handleRatingChange = (skillId: string, rating: number) => {
    updateSkillRating(skillId, rating);
    validate();
  };

  const handleAddKnowledgeSkill = () => {
    if (!knowledgeName.trim()) return;
    const native = knowledgeCategory === "Language" && knowledgeNative && natives < nativeLanguages;
    const skill: KnowledgeSkill = {
      name: knowledgeName.trim(),
      category: knowledgeCategory,
      rating: native ? 0 : knowledgeRating,
      specializations:
        !native && knowledgeSpec.trim() ? [{ name: knowledgeSpec.trim(), bonus: 2 }] : [],
      native,
    };
    addKnowledgeSkill(skill);
    setKnowledgeSpec("");
    setKnowledgeNative(false);
    setKnowledgeName("");
    setKnowledgeRating(1);
  };

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // {t("Skills")}
      </h2>
      <div className="flex gap-4 text-sm text-cyber-text-dim mb-4 font-mono">
        {!priority && (
          <span>
            {rich(pointBuy || draft.build?.method === "Karma" ? "Karma spent: {spent}" : "BP spent: {spent}", {
              spent: <span className="text-cyber-green">{line("skills")?.spent ?? 0}</span>,
            })}
          </span>
        )}
        {priority && (
          <span>
            {t("Skills")}:{" "}
            <span
              className={
                sr5SkillSpent > sr5SkillAlloc ? "text-cyber-red" : "text-cyber-green"
              }
            >
              {sr5SkillSpent}
            </span>
            {" / "}
            {sr5SkillAlloc}
            {sr5GroupAlloc > 0 && (
              <span className="ml-2 text-cyber-text-dim">
                | {t("Groups")}: {line("skill_groups")?.spent ?? 0}/{sr5GroupAlloc}
              </span>
            )}
          </span>
        )}
        <span>
          {t("Available")}:{" "}
          <span className="text-cyber-text">
            {gameDataLoaded ? gameSkills.length : FALLBACK_SKILLS.length}
          </span>
          {gameDataLoaded && (
            <span className="text-cyber-green-dim ml-1">{t("(game data)")}</span>
          )}
        </span>
      </div>

      {/* Attribute filter */}
      <div className="flex gap-1.5 mb-3 flex-wrap">
        <button
          onClick={() => setAttrFilter("all")}
          className={`px-2.5 py-1 rounded text-xs font-mono transition-all ${
            attrFilter === "all"
              ? "bg-cyber-green-dim border border-cyber-green text-cyber-green shadow-glow"
              : "bg-cyber-card border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
          }`}
        >
          {t("All")}
        </button>
        {uniqueAttrs.map((attr) => (
          <button
            key={attr}
            onClick={() => setAttrFilter(attr === attrFilter ? "all" : attr)}
            className={`px-2.5 py-1 rounded text-xs font-mono transition-all ${
              attrFilter === attr
                ? "bg-cyber-blue/20 border border-cyber-blue text-cyber-blue"
                : "bg-cyber-card border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
            }`}
          >
            {t(attr)}
          </button>
        ))}
        {attrFilter !== "all" && (
          <span className="text-cyber-text-dim text-xs font-mono self-center ml-1">
            {tn(availableSkills.length, "{n} skill", "{n} skills")}
          </span>
        )}
      </div>

      {/* Search + Add */}
      <div className="flex gap-2 mb-4">
        <input
          type="text"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder={t("Search skills...")}
          className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm w-52"
        />
        <select
          value={selectedSkill}
          onChange={(e) => setSelectedSkill(e.target.value)}
          className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm flex-1 text-cyber-text"
        >
          <option value="">{t("Add a skill...")}</option>
          {sorted(availableSkills, (s) => skillShown(s.name)).map((s) => (
            <option key={s.name} value={s.name} disabled={!!barred(facts(s.name)?.blocked)}>
              {skillShown(s.name)} ({t(s.attr)}) {barred(facts(s.name)?.blocked)}
            </option>
          ))}
        </select>
        {selectedSkill && exotic(selectedSkill) && (
          <Suggest
            value={subject}
            onChange={setSubject}
            options={facts(selectedSkill)?.suggestions ?? []}
            placeholder={t("For which one?")}
          />
        )}
        <button
          onClick={handleAddSkill}
          disabled={
            !selectedSkill ||
            (exotic(selectedSkill) &&
              (!subject.trim() ||
                draft.skills.some((s) => s.name === selectedSkill && s.specializations[0]?.name === subject.trim())))
          }
          className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono transition-all"
        >
          {t("Add")}
        </button>
      </div>

      {/* Skill list */}
      {draft.skills.length === 0 ? (
        <p className="text-cyber-text-dim text-sm font-mono">
          {t("No skills added yet.")}
        </p>
      ) : (
        <div className="space-y-2">
          {draft.skills.map((skill) => (
            <div
              key={skill.id}
              className="bg-cyber-card border border-cyber-border rounded px-3 py-2"
            >
              <div className="flex items-center gap-3">
                <span className="flex-1 text-sm">
                  {skill.exotic ? `${skillShown(skill.name)} (${specShown(skill.specializations[0]?.name ?? "?")})` : skillShown(skill.name)}
                  <About of={{ kinds: "skills/skills", name: skill.name }} />{" "}
                  <span className="text-cyber-text-dim font-mono">
                    ({t(skill.linked_attribute)})
                  </span>
                </span>
                <button
                  onClick={() =>
                    handleRatingChange(skill.id, skill.rating - 1)
                  }
                  disabled={skill.rating <= (groupRating.get(skill.name) ?? 0) + Math.max(1, skill.free_karma ?? 0)}
                  className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
                >
                  -
                </button>
                <span className="font-mono text-lg w-4 text-center text-cyber-heading">
                  {skill.rating}
                </span>
                <button
                  onClick={() =>
                    handleRatingChange(
                      skill.id,
                      Math.min(maxOf(skill.name), skill.rating + 1),
                    )
                  }
                  disabled={skill.rating >= maxOf(skill.name)}
                  className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
                >
                  +
                </button>
                {isSR5 && onlyKarma(skill) && (
                  <span className="text-xs font-mono text-cyber-purple ml-auto">{t("above its group with karma")}</span>
                )}
                {isSR5 && !onlyKarma(skill) && (
                  <KarmaStepper
                    name={skillShown(skill.name)}
                    value={skill.karma ?? 0}
                    canRaise={skill.rating < maxOf(skill.name)}
                    onChange={(change) => changeSkillKarma(skill.id, change)}
                  />
                )}
                {isSR5 && freeSkillRating > 0 && canBeFree(skill) && (
                  <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
                    <input
                      type="checkbox"
                      aria-label={t("{name} free with priority", { name: skillShown(skill.name) })}
                      checked={(skill.free ?? 0) > 0}
                      onChange={(e) => setFreeSkill(skill.id, e.target.checked ? freeSkillRating : 0)}
                    />
                    {t("free at {n}", { n: freeSkillRating })}
                  </label>
                )}
                <button
                  aria-label={t("Remove {name}", { name: skillShown(skill.name) })}
                  disabled={fromModule(skill)}
                  title={fromModule(skill) ? t("Comes with a life module") : undefined}
                  onClick={() => {
                    removeSkill(skill.id);
                    validate();
                  }}
                  className="disabled:opacity-30 text-cyber-red hover:text-cyber-red/80 text-sm ml-2 transition-colors"
                >
                  X
                </button>
              </div>
              {/* Specialization chips */}
              {!skill.exotic && skill.specializations.length > 0 && (
                <div className="flex flex-wrap gap-1 mt-1.5 ml-1">
                  {skill.specializations.map((sp) => (
                    <span
                      key={sp.name}
                      className="inline-flex items-center gap-1 text-xs font-mono bg-cyber-surface border border-cyber-border rounded px-2 py-0.5 text-cyber-blue"
                    >
                      {specShown(sp.name)} (+{sp.bonus})
                      {isSR5 && !sp.free && (
                        <button
                          onClick={() => setSpecializationKarma(skill.id, sp.name, !sp.karma)}
                          disabled={karmaSpecialization(skill)}
                          className="text-cyber-purple enabled:hover:underline"
                          title={karmaSpecialization(skill) ? t("It can't be paid for with points") : t("Change how it is paid for")}
                        >
                          {sp.karma || karmaSpecialization(skill) ? t("{n} karma", { n: rules.specialization_karma ?? 7 }) : t("1 point")}
                        </button>
                      )}
                      <button
                        disabled={sp.free}
                        onClick={() => removeSpecialization(skill.id, sp.name)}
                        className="disabled:opacity-30 text-cyber-red/70 hover:text-cyber-red ml-0.5"
                        title={t("Remove")}
                      >
                        ×
                      </button>
                    </span>
                  ))}
                </div>
              )}
              {/* Add specialization */}
              {!skill.exotic && skill.specializations.length < 1 && (
                <div className="flex gap-1 mt-1.5 ml-1">
                  <Suggest
                    placeholder={t("Add specialization…")}
                    value={specInputs[skill.id] ?? ""}
                    onChange={(value) => setSpecInputs((prev) => ({ ...prev, [skill.id]: value }))}
                    options={facts(skill.name)?.suggestions ?? []}
                  />
                  <button
                    aria-label={t("Specialize {name}", { name: skillShown(skill.name) })}
                    onClick={() => {
                      if (specInputs[skill.id]?.trim()) {
                        addSpecialization(skill.id, specInputs[skill.id]);
                        setSpecInputs((prev) => ({ ...prev, [skill.id]: "" }));
                      }
                    }}
                    className="text-xs px-2 py-0.5 border border-cyber-border hover:border-cyber-green-dim text-cyber-text-dim hover:text-cyber-text rounded transition-colors"
                  >
                    {t("+Spec")}
                  </button>
                </div>
              )}
            </div>
          ))}
        </div>
      )}

      {/* Skill groups */}
      {groups.size > 0 && (
        <div className="mt-8">
          <h3 className="text-lg font-semibold mb-3 text-cyber-heading">// {t("Skill Groups")}</h3>
          <div className="flex gap-2 mb-3">
            <select
              value={selectedGroup}
              onChange={(e) => setSelectedGroup(e.target.value)}
              className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm flex-1 text-cyber-text"
            >
              <option value="">{t("Add a skill group...")}</option>
              {sorted([...groups].sort(([a], [b]) => a.localeCompare(b)), ([name]) => groupShown(name))
                .filter(([name]) => !draft.skill_groups.some((g) => g.name === name))
                .map(([name, members]) => (
                  <option
                    key={name}
                    value={name}
                    disabled={!!barred(learning?.groups.find((g) => g.name === name)?.blocked)}
                  >
                    {groupShown(name)} ({members.map(skillShown).join(", ")}) {barred(learning?.groups.find((g) => g.name === name)?.blocked)}
                  </option>
                ))}
            </select>
            <button
              onClick={() => {
                setSkillGroup(selectedGroup, groups.get(selectedGroup) ?? [], 1);
                setSelectedGroup("");
              }}
              disabled={!selectedGroup}
              className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono transition-all"
            >
              {t("Add group")}
            </button>
          </div>
          <div className="space-y-1.5">
            {draft.skill_groups.map((g) => (
              <div
                key={g.name}
                className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2"
              >
                <span className="flex-1 text-sm">
                  {groupShown(g.name)}{" "}
                  <span className="text-cyber-text-dim font-mono text-xs">{g.skills.map(skillShown).join(", ")}</span>
                </span>
                <button
                  onClick={() => setSkillGroup(g.name, g.skills, g.rating - 1)}
                  disabled={g.rating <= Math.max(1, g.free ?? 0)}
                  aria-label={t("Lower {name}", { name: groupShown(g.name) })}
                  className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
                >
                  -
                </button>
                <span className="font-mono text-lg w-4 text-center text-cyber-heading">{g.rating}</span>
                <button
                  onClick={() => setSkillGroup(g.name, g.skills, g.rating + 1)}
                  disabled={g.rating >= maxGroupRating}
                  aria-label={t("Raise {name}", { name: groupShown(g.name) })}
                  className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
                >
                  +
                </button>
                {isSR5 && (
                  <KarmaStepper
                    name={groupShown(g.name)}
                    value={g.karma ?? 0}
                    canRaise={g.rating < maxGroupRating}
                    onChange={(change) => changeGroupKarma(g.name, change)}
                  />
                )}
                {isSR5 && (freeGroups?.[0].includes(g.name) || (g.free ?? 0) > 0) && (
                  <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
                    <input
                      type="checkbox"
                      aria-label={t("{name} free with priority", { name: groupShown(g.name) })}
                      checked={(g.free ?? 0) > 0}
                      onChange={(e) => setFreeGroup(g.name, e.target.checked ? freeGroups?.[1] ?? 0 : 0)}
                    />
                    {t("free at {n}", { n: freeGroups?.[0].includes(g.name) ? freeGroups[1] : g.free ?? 0 })}
                  </label>
                )}
                <button
                  disabled={!isSR5 && (g.free ?? 0) > 0}
                  title={!isSR5 && (g.free ?? 0) > 0 ? t("Comes with a life module") : undefined}
                  onClick={() => setSkillGroup(g.name, g.skills, 0)}
                  aria-label={t("Remove {name}", { name: groupShown(g.name) })}
                  className="disabled:opacity-30 text-cyber-red hover:text-cyber-red/80 text-sm ml-2 transition-colors"
                >
                  X
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Knowledge/Language Skills */}
      <div className="mt-8">
        <h3 className="text-lg font-semibold mb-3 text-cyber-heading">
          // {t("Knowledge & Language Skills")}
        </h3>
        <div className="flex gap-2 mb-3 flex-wrap">
          <Suggest
            value={knowledgeName}
            onChange={setKnowledgeName}
            options={learning?.new_knowledge.find((r) => r.category === knowledgeCategory)?.suggestions ?? []}
            placeholder={t("Skill name…")}
          />
          <select
            value={knowledgeCategory}
            onChange={(e) => setKnowledgeCategory(e.target.value)}
            className="bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text focus:border-cyber-green outline-none"
          >
            {KNOWLEDGE_SKILL_CATEGORIES.map((cat) => (
              <option key={cat} value={cat}>{categoryShown(cat)}</option>
            ))}
          </select>
          {knowledgeCategory === "Language" && (
            <label className="flex items-center gap-1 text-sm text-cyber-text-dim">
              <input
                type="checkbox"
                checked={knowledgeNative && natives < nativeLanguages}
                disabled={natives >= nativeLanguages}
                onChange={(e) => setKnowledgeNative(e.target.checked)}
              />
              {t("Native ({n} of {most})", { n: natives, most: nativeLanguages })}
            </label>
          )}
          <input
            type="text"
            value={knowledgeSpec}
            onChange={(e) => setKnowledgeSpec(e.target.value)}
            placeholder={t("Specialization…")}
            className="bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text placeholder-cyber-text-dim focus:border-cyber-green outline-none w-44"
          />
          <div className="flex items-center gap-1">
            <button
              onClick={() => setKnowledgeRating(Math.max(1, knowledgeRating - 1))}
              disabled={knowledgeRating <= 1}
              className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
            >-</button>
            <span className="font-mono text-cyber-heading w-4 text-center">{knowledgeRating}</span>
            <button
              onClick={() => setKnowledgeRating(Math.min(6, knowledgeRating + 1))}
              disabled={knowledgeRating >= 6}
              className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
            >+</button>
          </div>
          <button
            onClick={handleAddKnowledgeSkill}
            disabled={!knowledgeName.trim()}
            className="px-3 py-1 rounded bg-cyber-green/10 border border-cyber-green text-cyber-green text-sm hover:bg-cyber-green/20 disabled:opacity-40 transition-colors"
          >
            + {t("Add")}
          </button>
        </div>

        {draft.knowledge_skills.length === 0 ? (
          <p className="text-cyber-text-dim text-sm italic">{t("No knowledge skills added.")}</p>
        ) : (
          <div className="space-y-1.5">
            {draft.knowledge_skills.map((k) => (
              <div
                key={k.name}
                className="flex items-center justify-between bg-cyber-surface border border-cyber-border rounded px-3 py-1.5"
              >
                <span className="text-cyber-text text-sm">
                  {knowledgeShown(k.name)}{" "}
                  <span className="text-cyber-text-dim font-mono text-xs">({[categoryShown(k.category), ...k.specializations.map((sp) => specShown(sp.name))].join(", ")})</span>
                </span>
                <div className="flex items-center gap-2">
                  {sr5 && !k.native && (
                    <KarmaStepper
                      name={knowledgeShown(k.name)}
                      value={k.karma ?? 0}
                      canRaise={k.rating < maxRating}
                      onChange={(change) => changeKnowledgeKarma(k.name, change)}
                    />
                  )}
                  {!k.native && (
                    <button
                      aria-label={t("Lower {name}", { name: knowledgeShown(k.name) })}
                      disabled={k.rating <= Math.max(1, (k.free ?? 0) + (k.karma ?? 0))}
                      onClick={() => changeKnowledgeRating(k.name, k.rating - 1)}
                      className="w-5 h-5 rounded bg-cyber-surface border border-cyber-border disabled:opacity-30 text-xs"
                    >
                      -
                    </button>
                  )}
                  <span className="font-mono text-cyber-heading">{k.native ? t("Native") : k.rating}</span>
                  {!k.native && (
                    <button
                      aria-label={t("Raise {name}", { name: knowledgeShown(k.name) })}
                      disabled={k.rating >= maxRating}
                      onClick={() => changeKnowledgeRating(k.name, k.rating + 1)}
                      className="w-5 h-5 rounded bg-cyber-surface border border-cyber-border disabled:opacity-30 text-xs"
                    >
                      +
                    </button>
                  )}
                  <button
                    disabled={k.granted}
                    title={k.granted ? t("Comes with a life module") : undefined}
                    onClick={() => removeKnowledgeSkill(k.name)}
                    className="disabled:opacity-30 text-cyber-red hover:text-cyber-red/80 text-sm transition-colors"
                  >X</button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      <DraftMartialArts />
    </div>
  );
}

function DraftMartialArts() {
  const draft = useCharacterStore((s) => s.draft);
  const learning = useCharacterStore((s) => s.learning);
  const addItem = useCharacterStore((s) => s.addItem);
  const updateItem = useCharacterStore((s) => s.updateItem);
  const removeItem = useCharacterStore((s) => s.removeItem);
  if (!draft || !learning) return null;
  const karma = draft.edition !== "SR4" || draft.build?.method === "Karma";
  return (
    <div className="mt-8">
      <h3 className="text-lg font-semibold mb-3 text-cyber-heading">// {t("Martial Arts")}</h3>
      <MartialArtsPanel
        edition={draft.edition}
        items={draft.items}
        prices={learning.martial_arts}
        unit={karma ? t("karma") : t("BP")}
        onAdd={(item, holderId) => addItem(item, holderId)}
        onRate={(item, rating) => updateItem(item.id, { rating })}
        onRemove={(item) => removeItem(item.id)}
      />
    </div>
  );
}
