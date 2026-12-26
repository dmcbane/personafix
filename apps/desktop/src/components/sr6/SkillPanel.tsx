import { useState } from "react";
import { useCharacterStore } from "../../store/characterStore";
import { lifePath } from "../../store/sr6Draft";
import type { KnowledgeSkill, Raise, Skill } from "../../store/types";
import Suggest from "../Suggest";
import { button, change, field, RemoveButton, row, Stepper, Title } from "./ui";

const LEVELS = ["Basic", "Specialist", "Expert"];

function changeSkill(name: string, next: (skill: Skill) => Skill) {
  change((d) => ({ ...d, skills: d.skills.map((s) => (s.name === name ? next(s) : s)) }));
}

function SkillRow({ skill, raise, life }: { skill: Skill; raise: Raise | undefined; life: boolean }) {
  const [name, setName] = useState("");
  const [paid, setPaid] = useState(life);
  const karma = skill.karma ?? 0;
  const canRaise = skill.rating < (raise?.most ?? 0);
  const room = skill.specializations.length === 0 || skill.exotic;
  const step = (rating: number, bought: number) =>
    changeSkill(skill.name, (s) => ({ ...s, rating: s.rating + rating, karma: karma + bought }));
  const specialize = () => {
    const added = { name: name.trim(), bonus: 2, karma: paid };
    changeSkill(skill.name, (s) => ({ ...s, specializations: [...s.specializations, added] }));
    setName("");
  };
  return (
    <div className={row}>
      <span className="w-32 text-cyber-text">{skill.name}</span>
      <span className="w-14 font-mono text-xs text-cyber-text-dim">
        {skill.linked_attribute} <span className="text-sm font-bold text-cyber-blue">{skill.rating}</span>
      </span>
      {life ? (
        <span className="text-xs font-mono text-cyber-text-dim">{skill.rating - karma} from the life path</span>
      ) : <Stepper name={skill.name} unit="points" value={skill.rating - karma} canRaise={canRaise}
        least={karma > 0 ? 0 : 1} onChange={(by) => step(by, 0)} />}
      <Stepper name={skill.name} unit="karma levels" value={karma} canRaise={canRaise}
        least={skill.rating > karma ? 0 : 1} onChange={(by) => step(by, by)} />
      {skill.specializations.map((s) => (
        <span key={s.name} className="flex gap-2 text-xs font-mono text-cyber-blue">
          {s.name} (+{s.bonus}{s.karma ? ", karma" : ""})
          <RemoveButton
            name={s.name}
            onClick={() =>
              changeSkill(skill.name, (k) => ({
                ...k, specializations: k.specializations.filter((x) => x.name !== s.name),
              }))
            }
          />
        </span>
      ))}
      {room && (
        <span className="flex items-center gap-2">
          <Suggest value={name} onChange={setName} options={raise?.suggestions ?? []}
            placeholder={skill.exotic ? `Weapon for ${skill.name}` : `Specialization of ${skill.name}`} />
          <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
            <input type="checkbox" checked={paid} disabled={life} onChange={(e) => setPaid(e.target.checked)} />
            for {raise?.specialization ?? 5} karma
          </label>
          <button
            aria-label={`Specialize ${skill.name}`}
            disabled={!name.trim() || skill.specializations.some((s) => s.name === name.trim())}
            onClick={specialize}
            className={button}
          >
            Add
          </button>
        </span>
      )}
      <span className="ml-auto">
        {!(life && skill.rating > karma) && <RemoveButton
          name={skill.name}
          onClick={() => change((d) => ({ ...d, skills: d.skills.filter((s) => s.name !== skill.name) }))}
        />}
      </span>
    </div>
  );
}

function Knowledge({ known, life }: { known: KnowledgeSkill[]; life: boolean }) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState("Knowledge");
  const taken = known.some((k) => k.name.toLowerCase() === name.trim().toLowerCase());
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
      ...d, knowledge_skills: d.knowledge_skills.map((k) => (k.name === which ? { ...k, ...next } : k)),
    }));
  return (
    <>
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// Knowledge and languages</h3>
      <p className="text-sm text-cyber-text-dim mb-2">
        {life
          ? "Some come with the life path. Each other costs 3 karma, and each further level of a language 2."
          : "As many as your Logic are free, and one native language. Each other costs 3 karma, and each further level of a language 2."}
      </p>
      <div className="space-y-1">
        {known.map((k) => (
          <div key={k.name} className={row}>
            <span className="flex-1 text-cyber-text">{k.name}</span>
            <span className="text-xs font-mono text-cyber-text-dim">{k.native ? "Native language" : k.category}</span>
            {k.category === "Language" && !k.native && (
              <select
                aria-label={`Level of ${k.name}`}
                value={k.rating}
                onChange={(e) => update(k.name, { rating: Number(e.target.value) })}
                className={field}
              >
                {LEVELS.map((level, i) => <option key={level} value={i + 1} disabled={i + 1 < (k.free ?? 0)}>{level}</option>)}
              </select>
            )}
            {!k.granted && <RemoveButton
              name={k.name}
              onClick={() =>
                change((d) => ({ ...d, knowledge_skills: d.knowledge_skills.filter((x) => x.name !== k.name) }))
              }
            />}
          </div>
        ))}
      </div>
      <div className="flex gap-2 mt-2">
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="Knowledge or language" className={field} />
        <select aria-label="Kind of knowledge" value={kind} onChange={(e) => setKind(e.target.value)} className={field}>
          <option value="Knowledge">Knowledge</option>
          <option value="Language">Language</option>
          {!life && <option value="Native">Native language</option>}
        </select>
        <button aria-label="Add knowledge" disabled={!name.trim() || taken} onClick={add} className={button}>Add</button>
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
      <Title>Skills</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        {life ? "The life path gives ranks. A specialization costs 5 karma. " : "A rank or a specialization costs a skill point. "}
        With karma, a rank costs 5 times the new rank.
      </p>
      <div className="space-y-1">
        {draft.skills.map((s) => (
          <SkillRow key={s.name} skill={s} raise={all.find((r) => r.name === s.name)} life={life} />
        ))}
      </div>
      <div className="flex gap-2 mt-2">
        <select aria-label="Skill to add" value={picked ? name : ""} onChange={(e) => setName(e.target.value)} className={field}>
          <option value="">Choose a skill…</option>
          {others.map((r) => (
            <option key={r.name} value={r.name} disabled={!!r.blocked}>
              {r.name} ({r.blocked || r.attribute})
            </option>
          ))}
        </select>
        <button aria-label="Add skill" disabled={!picked} onClick={add} className={button}>Add</button>
      </div>
      <Knowledge known={draft.knowledge_skills} life={life} />
    </div>
  );
}
