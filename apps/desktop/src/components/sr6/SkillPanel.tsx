import { About } from "../BookText";
import { useState } from "react";
import { useCharacterStore } from "../../store/characterStore";
import { hasRule } from "../../store/houseRules";
import { lifePath } from "../../store/sr6Draft";
import type { KnowledgeSkill, Raise, Skill } from "../../store/types";
import Suggest from "../Suggest";
import { DraftMartialArts } from "./MartialArts";
import { button, change, field, RemoveButton, row, Stepper, Title } from "./ui";
import { anything, k, name as named, said, sorted, t } from "../../lang";

const LEVELS = [k("Basic"), k("Specialist"), k("Expert")];

const skillShown = (skill: string) => named("skills/skills", skill);
const specShown = (spec: string) => named(["skills/specs", ""], spec);

function changeSkill(name: string, next: (skill: Skill) => Skill) {
  change((d) => ({ ...d, skills: d.skills.map((s) => (s.name === name ? next(s) : s)) }));
}

function SkillRow({ skill, raise, life }: { skill: Skill; raise: Raise | undefined; life: boolean }) {
  const [name, setName] = useState("");
  const [paid, setPaid] = useState(life);
  const free = useCharacterStore((s) => hasRule(s.draft?.build, "free_specializations"));
  const karma = skill.karma ?? 0;
  const shown = skillShown(skill.name);
  const canRaise = skill.rating < (raise?.most ?? 0);
  const room = skill.specializations.length === 0 || skill.exotic || free;
  const step = (rating: number, bought: number) =>
    changeSkill(skill.name, (s) => ({ ...s, rating: s.rating + rating, karma: karma + bought }));
  const specialize = () => {
    const added = { name: name.trim(), bonus: 2, karma: paid };
    changeSkill(skill.name, (s) => ({ ...s, specializations: [...s.specializations, added] }));
    setName("");
  };
  return (
    <div className={row}>
      <span className="w-32 text-cyber-text">{shown}<About of={{ kinds: "skills/skills", name: skill.name }} /></span>
      <span className="w-14 font-mono text-xs text-cyber-text-dim">
        {t(skill.linked_attribute)} <span className="text-sm font-bold text-cyber-blue">{skill.rating}</span>
      </span>
      {life ? (
        <span className="text-xs font-mono text-cyber-text-dim">{t("{n} from the life path", { n: skill.rating - karma })}</span>
      ) : <Stepper name={shown} unit={t("points")} value={skill.rating - karma} canRaise={canRaise}
        least={karma > 0 ? 0 : 1} onChange={(by) => step(by, 0)} />}
      <Stepper name={shown} unit={t("karma levels")} value={karma} canRaise={canRaise}
        least={skill.rating > karma ? 0 : 1} onChange={(by) => step(by, by)} />
      {skill.specializations.map((s) => (
        <span key={s.name} className="flex gap-2 text-xs font-mono text-cyber-blue">
          {specShown(s.name)} {s.karma ? t("(+{bonus}, karma)", { bonus: s.bonus }) : `(+${s.bonus})`}
          <RemoveButton
            name={specShown(s.name)}
            onClick={() =>
              changeSkill(skill.name, (own) => ({
                ...own, specializations: own.specializations.filter((x) => x.name !== s.name),
              }))
            }
          />
        </span>
      ))}
      {room && (
        <span className="flex items-center gap-2 w-[32rem] max-w-full">
          <Suggest value={name} onChange={setName} options={raise?.suggestions ?? []}
            placeholder={skill.exotic ? t("Weapon for {name}", { name: shown }) : t("Specialization of {name}", { name: shown })} />
          <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
            <input type="checkbox" checked={paid} disabled={life} onChange={(e) => setPaid(e.target.checked)} />
            {t("for {cost} karma", { cost: raise?.specialization ?? 5 })}
          </label>
          <button
            aria-label={t("Specialize {name}", { name: shown })}
            disabled={!name.trim() || skill.specializations.some((s) => s.name === name.trim())}
            onClick={specialize}
            className={button}
          >
            {t("Add")}
          </button>
        </span>
      )}
      <span className="ml-auto">
        {!(life && skill.rating > karma) && <RemoveButton
          name={shown}
          onClick={() => change((d) => ({ ...d, skills: d.skills.filter((s) => s.name !== skill.name) }))}
        />}
      </span>
    </div>
  );
}

function Knowledge({ known, life }: { known: KnowledgeSkill[]; life: boolean }) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState("Knowledge");
  const taken = known.some((one) => one.name.toLowerCase() === name.trim().toLowerCase());
  const add = () => {
    const skill: KnowledgeSkill = {
      name: name.trim(),
      category: kind === "Knowledge" ? kind : "Language",
      rating: 1,
      specializations: [],
      native: kind === "Native",
    };
    change((d) => ({ ...d, knowledge_skills: [...d.knowledge_skills, skill] }));
    setName("");
  };
  const update = (which: string, next: Partial<KnowledgeSkill>) =>
    change((d) => ({
      ...d, knowledge_skills: d.knowledge_skills.map((one) => (one.name === which ? { ...one, ...next } : one)),
    }));
  return (
    <>
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// {t("Knowledge and languages")}</h3>
      <p className="text-sm text-cyber-text-dim mb-2">
        {life
          ? t("Some come with the life path. Each other costs 3 karma, and each further level of a language 2.")
          : t("As many as your Logic are free, and one native language. Each other costs 3 karma, and each further level of a language 2.")}
      </p>
      <div className="space-y-1">
        {known.map((one) => (
          <div key={one.name} className={row}>
            <span className="flex-1 text-cyber-text">{anything(one.name)}</span>
            <span className="text-xs font-mono text-cyber-text-dim">{one.native ? t("Native language") : t(one.category)}</span>
            {one.category === "Language" && !one.native && !one.brought_by && (
              <select
                aria-label={t("Level of {name}", { name: anything(one.name) })}
                value={one.rating}
                onChange={(e) => update(one.name, { rating: Number(e.target.value) })}
                className={field}
              >
                {LEVELS.map((level, i) => <option key={level} value={i + 1} disabled={i + 1 < (one.free ?? 0)}>{t(level)}</option>)}
              </select>
            )}
            {one.brought_by && <span className="text-xs font-mono text-cyber-text-dim">{t("comes with a quality")}</span>}
            {!one.granted && !one.brought_by && <RemoveButton
              name={anything(one.name)}
              onClick={() =>
                change((d) => ({ ...d, knowledge_skills: d.knowledge_skills.filter((x) => x.name !== one.name) }))
              }
            />}
          </div>
        ))}
      </div>
      <div className="flex gap-2 mt-2">
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Knowledge or language")} className={field} />
        <select aria-label={t("Kind of knowledge")} value={kind} onChange={(e) => setKind(e.target.value)} className={field}>
          <option value="Knowledge">{t("Knowledge")}</option>
          <option value="Language">{t("Language")}</option>
          {!life && <option value="Native">{t("Native language")}</option>}
        </select>
        <button aria-label={t("Add knowledge")} disabled={!name.trim() || taken} onClick={add} className={button}>{t("Add")}</button>
      </div>
    </>
  );
}

export default function SkillPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const learning = useCharacterStore((s) => s.learning);
  const [name, setName] = useState("");
  if (!draft) return null;
  const life = !!lifePath(draft.build);
  const all = learning?.skills ?? [];
  const others = all.filter((r) => !draft.skills.some((s) => s.name === r.name));
  const picked = others.find((r) => r.name === name);
  const add = () => {
    if (!picked) return;
    const skill: Skill = {
      id: picked.name, name: picked.name, linked_attribute: picked.attribute, group: null, rating: 1,
      specializations: [], category: picked.category, exotic: picked.exotic, karma: life ? 1 : 0,
    };
    change((d) => ({ ...d, skills: [...d.skills, skill] }));
    setName("");
  };
  return (
    <div>
      <Title>{t("Skills")}</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        {life ? t("The life path gives ranks. A specialization costs 5 karma.") : t("A rank or a specialization costs a skill point.")}
        {" "}{t("With karma, a rank costs 5 times the new rank.")}
      </p>
      <div className="space-y-1">
        {draft.skills.map((s) => (
          <SkillRow key={s.name} skill={s} raise={all.find((r) => r.name === s.name)} life={life} />
        ))}
      </div>
      <div className="flex gap-2 mt-2">
        <select aria-label={t("Skill to add")} value={picked ? name : ""} onChange={(e) => setName(e.target.value)} className={field}>
          <option value="">{t("Choose a skill…")}</option>
          {sorted(others, (r) => skillShown(r.name)).map((r) => (
            <option key={r.name} value={r.name} disabled={!!r.blocked.english}>
              {skillShown(r.name)} ({said(r.blocked) || t(r.attribute)})
            </option>
          ))}
        </select>
        <button aria-label={t("Add skill")} disabled={!picked} onClick={add} className={button}>{t("Add")}</button>
      </div>
      <Knowledge known={draft.knowledge_skills} life={life} />
      <DraftMartialArts />
    </div>
  );
}
