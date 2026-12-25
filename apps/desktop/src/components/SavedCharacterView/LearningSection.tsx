import { useState } from "react";
import type { ComputedCharacter, LedgerEvent, Raise } from "../../store/types";
import MartialArtsPanel from "../MartialArtsPanel";
import Suggest from "../Suggest";

const button =
  "text-xs px-2 py-0.5 border border-cyber-border hover:border-cyber-green text-cyber-text hover:text-cyber-green rounded transition-colors disabled:opacity-30";
const heading = "text-xs font-mono text-cyber-text-dim mb-2 mt-4";

const label = (r: Raise) => (r.subject ? `${r.name} (${r.subject})` : r.name);

/** Raises and learns with karma. Prices, limits and what stands in the way come with the character. */
export default function LearningSection({
  saved,
  applying,
  apply,
}: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (event: LedgerEvent) => Promise<void>;
}) {
  const { base } = saved;
  const sr6 = base.edition === "SR6";
  // An SR6 exotic skill is learned like any other, and each weapon is a specialization.
  const learning = sr6
    ? { ...saved.learning, skills: saved.learning.skills.map((r) => ({ ...r, exotic: false })) }
    : saved.learning;
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const shared = { left, applying };
  const named = (r: Raise) => base.skills.find((s) => s.name === r.name)?.specializations ?? [];
  const known = (r: Raise) => base.knowledge_skills.find((k) => k.name === r.name)?.specializations ?? [];
  const specialize = (r: Raise, knowledge: boolean) => (specialization: string) =>
    apply({
      SpecializationLearned: {
        skill_name: r.name, knowledge, specialization, karma_cost: r.specialization ?? 0,
      },
    });

  return (
    <>
      <h3 className={heading}>Attributes</h3>
      <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
        {learning.attributes.map((r) => (
          <div key={r.name} className="bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 flex items-center justify-between">
            <span className="text-xs font-mono text-cyber-blue">{r.attribute} {r.from}</span>
            <RaiseButton
              raise={r}
              {...shared}
              onRaise={() =>
                apply({ AttributeImproved: { attribute: r.name, from: r.from, to: r.from + 1, karma_cost: r.karma } })
              }
            />
          </div>
        ))}
      </div>

      <h3 className={heading}>Skills</h3>
      <Rows>
        {learning.skills
          .filter((r) => r.from > 0)
          .map((r) => (
            <Row
              key={label(r)}
              raise={r}
              has={r.exotic ? [] : named(r).map((s) => s.name)}
              {...shared}
              experts={named(r).filter((s) => s.bonus === 2).map((s) => s.name)}
              onExpert={(specialization) =>
                apply({
                  ExpertiseLearned: { skill_name: r.name, specialization, karma_cost: r.expertise ?? 0 },
                })
              }
              onSpecialize={specialize(r, false)}
              onRaise={() =>
                apply({
                  SkillImproved: {
                    skill_name: r.name, subject: r.subject, linked_attribute: r.attribute,
                    from: r.from, to: r.from + 1, karma_cost: r.karma,
                  },
                })
              }
            />
          ))}
      </Rows>
      <NewSkill
        skills={learning.skills.filter((r) => r.from === 0 && !r.subject)}
        {...shared}
        onLearn={(r, subject) =>
          apply({
            SkillLearned: {
              skill: {
                id: subject ? `${r.name}:${subject}` : r.name,
                name: r.name,
                linked_attribute: r.attribute,
                group: learning.groups.find((g) => g.members.includes(r.name))?.name ?? null,
                rating: 1,
                specializations: subject ? [{ name: subject, bonus: 2 }] : [],
                category: r.category,
                exotic: saved.learning.skills.some((s) => s.name === r.name && s.exotic),
              },
              karma_cost: r.karma,
            },
          })
        }
      />

      {!sr6 && <h3 className={heading}>Skill groups</h3>}
      {!sr6 && <Groups
        groups={learning.groups}
        owned={base.skill_groups.map((g) => g.name)}
        {...shared}
        onRaise={(r) =>
          apply({
            SkillGroupImproved: {
              group_name: r.name, members: r.members, from: r.from, to: r.from + 1, karma_cost: r.karma,
            },
          })
        }
      />}

      <h3 className={heading}>Knowledge and languages</h3>
      <Rows>
        {learning.knowledge.map((r) => (
          <Row
            key={r.name}
            raise={r}
            has={known(r).map((s) => s.name)}
            {...shared}
            onSpecialize={specialize(r, true)}
            onRaise={() =>
              apply({
                KnowledgeSkillImproved: { skill_name: r.name, from: r.from, to: r.from + 1, karma_cost: r.karma },
              })
            }
          />
        ))}
      </Rows>
      <NewKnowledge
        categories={learning.new_knowledge}
        {...shared}
        onLearn={(r, name) =>
          apply({
            KnowledgeSkillLearned: {
              skill: { name, category: r.category, rating: 1, specializations: [], native: false },
              karma_cost: r.karma,
            },
          })
        }
      />

      {!sr6 && <h3 className={heading}>Martial arts</h3>}
      {!sr6 && <MartialArtsPanel
        edition={base.edition}
        items={base.items}
        prices={learning.martial_arts}
        unit="karma"
        left={left}
        busy={applying}
        onAdd={(item, parent_id, karma) => void apply({ ItemAcquired: { item, parent_id, nuyen: 0, karma } })}
        onRate={(art, rating, karma) =>
          void apply({ ItemChanged: { item_id: art.id, item_name: art.name, change: { rating }, nuyen: 0, karma } })
        }
      />}
    </>
  );
}

interface Shared {
  /** Karma left. */
  left: number;
  applying: boolean;
}

function Rows({ children }: { children: React.ReactNode }) {
  return <div className="space-y-1 max-h-64 overflow-y-auto">{children}</div>;
}

function RaiseButton({ raise: r, left, applying, onRaise }: Shared & { raise: Raise; onRaise: () => void }) {
  if (r.blocked) return <span className="text-xs text-cyber-text-dim text-right">{r.blocked}</span>;
  return (
    <button
      onClick={onRaise}
      disabled={applying || r.karma > left}
      aria-label={`Raise ${label(r)} in play`}
      title={r.karma > left ? `Not enough karma: ${r.karma}` : `${r.karma} karma to reach ${r.from + 1}`}
      className={button}
    >
      +{r.karma}k
    </button>
  );
}

function Row({
  raise: r,
  has,
  experts = [],
  onRaise,
  onExpert,
  onSpecialize,
  ...shared
}: Shared & {
  raise: Raise;
  /** Its specializations. */
  has: string[];
  /** Those that can become an expertise. */
  experts?: string[];
  onExpert?: (name: string) => Promise<void>;
  onRaise: () => void;
  onSpecialize: (name: string) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const [asked, setAsked] = useState(false);
  const [name, setName] = useState("");
  const price = r.specialization;
  const warning = r.breaks && (
    <p className="text-xs text-cyber-red">
      This breaks the {r.breaks} group for good: from then on its skills are raised one by one.
    </p>
  );
  return (
    <div className="bg-cyber-surface border border-cyber-border rounded px-2 py-1">
      <div className="flex items-center gap-2">
        <span className="flex-1 text-sm text-cyber-text">
          {label(r)}
          {has.length > 0 && <span className="text-xs font-mono text-cyber-blue/70 ml-2">{has.join(", ")}</span>}
        </span>
        <span className="text-xs font-mono text-cyber-blue">{r.from}</span>
        <RaiseButton raise={r} onRaise={r.breaks ? () => setAsked(true) : onRaise} {...shared} />
        {r.expertise !== null && experts.map((s) => (
          <button
            key={s}
            aria-label={`Expert in ${s}`}
            title={`Make ${s} an expertise, for ${r.expertise} karma`}
            disabled={shared.applying || (r.expertise ?? 0) > shared.left}
            onClick={() => void onExpert?.(s)}
            className={button}
          >
            Expert
          </button>
        ))}
        {price !== null && (
          <button
            aria-label={`Specialize ${r.name} in play`}
            onClick={() => setOpen((o) => !o)}
            className={button}
          >
            Spec
          </button>
        )}
      </div>
      {asked && r.breaks && (
        <div className="flex items-center gap-2 mt-1">
          <div className="flex-1">{warning}</div>
          <button
            disabled={shared.applying || r.karma > shared.left}
            onClick={() => {
              setAsked(false);
              onRaise();
            }}
            className={button}
          >
            Raise {r.name} alone
          </button>
          <button onClick={() => setAsked(false)} className={button}>Keep the group</button>
        </div>
      )}
      {open && price !== null && warning}
      {open && price !== null && (
        <div className="flex gap-2 mt-1">
          <Suggest
            value={name}
            onChange={setName}
            options={r.suggestions.filter((s) => !has.includes(s))}
            placeholder="Specialization…"
          />
          <button
            disabled={shared.applying || !name.trim() || price > shared.left}
            onClick={() => {
              void onSpecialize(name.trim());
              setName("");
              setOpen(false);
            }}
            className={button}
          >
            Learn for {price}k
          </button>
        </div>
      )}
    </div>
  );
}

const picker =
  "flex-1 min-w-0 bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text";

function NewSkill({
  skills,
  left,
  applying,
  onLearn,
}: Shared & { skills: Raise[]; onLearn: (raise: Raise, subject: string) => Promise<void> }) {
  const [name, setName] = useState("");
  const [subject, setSubject] = useState("");
  const skill = skills.find((r) => r.name === name);
  return (
    <div className="flex gap-2 mt-1 flex-wrap">
      <select value={skill ? name : ""} onChange={(e) => setName(e.target.value)} className={picker}>
        <option value="">Learn a new skill…</option>
        {skills.map((r) => (
          <option key={r.name} value={r.name} disabled={!!r.blocked}>
            {r.name} ({r.blocked || `${r.karma}k`})
          </option>
        ))}
      </select>
      {skill?.exotic && (
        <Suggest value={subject} onChange={setSubject} options={skill.suggestions} placeholder="For which one?" />
      )}
      <button
        aria-label="Learn the skill"
        disabled={!skill || applying || skill.karma > left || (skill.exotic && !subject.trim())}
        title={skill && skill.karma > left ? "Not enough karma" : undefined}
        onClick={() => {
          if (!skill) return;
          void onLearn(skill, skill.exotic ? subject.trim() : "");
          setName("");
          setSubject("");
        }}
        className={button}
      >
        Learn
      </button>
    </div>
  );
}

function Groups({
  groups,
  owned,
  onRaise,
  ...shared
}: Shared & { groups: Raise[]; owned: string[]; onRaise: (raise: Raise) => Promise<void> }) {
  const [name, setName] = useState("");
  // Skills learned one by one can also be raised together, once they are equal.
  const mine = groups.filter((g) => g.from > 0 || owned.includes(g.name));
  const others = groups.filter((g) => !mine.includes(g));
  const group = others.find((g) => g.name === name);
  return (
    <>
      <Rows>
        {mine.map((g) => (
          <div key={g.name} className="bg-cyber-surface border border-cyber-border rounded px-2 py-1 flex items-center gap-2">
            <span className="flex-1 text-sm text-cyber-text">
              {g.name} <span className="text-xs text-cyber-text-dim">{g.members.join(", ")}</span>
            </span>
            <span className="text-xs font-mono text-cyber-blue">{g.from}</span>
            <RaiseButton raise={g} onRaise={() => void onRaise(g)} {...shared} />
          </div>
        ))}
      </Rows>
      <div className="flex gap-2 mt-1">
        <select value={group ? name : ""} onChange={(e) => setName(e.target.value)} className={picker}>
          <option value="">Learn a skill group…</option>
          {others.map((g) => (
            <option key={g.name} value={g.name} disabled={!!g.blocked}>
              {g.name} ({g.blocked || `${g.karma}k`})
            </option>
          ))}
        </select>
        <button
          aria-label="Learn the group"
          disabled={!group || shared.applying || group.karma > shared.left}
          title={group && group.karma > shared.left ? "Not enough karma" : undefined}
          onClick={() => group && void onRaise(group)}
          className={button}
        >
          Learn
        </button>
      </div>
    </>
  );
}

function NewKnowledge({
  categories,
  left,
  applying,
  onLearn,
}: Shared & { categories: Raise[]; onLearn: (raise: Raise, name: string) => Promise<void> }) {
  const [category, setCategory] = useState(categories[0]?.category ?? "");
  const [name, setName] = useState("");
  const raise = categories.find((r) => r.category === category);
  if (!raise) return null;
  return (
    <div className="flex gap-2 mt-1 flex-wrap">
      <Suggest value={name} onChange={setName} options={raise.suggestions} placeholder="New knowledge or language…" />
      <select
        aria-label="Kind of knowledge"
        value={category}
        onChange={(e) => setCategory(e.target.value)}
        className="bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text"
      >
        {categories.map((r) => (
          <option key={r.category} value={r.category}>
            {r.category} ({r.karma}k)
          </option>
        ))}
      </select>
      <button
        aria-label="Learn the knowledge"
        disabled={!name.trim() || applying || raise.karma > left}
        title={raise.karma > left ? "Not enough karma" : undefined}
        onClick={() => {
          void onLearn(raise, name.trim());
          setName("");
        }}
        className={button}
      >
        Learn
      </button>
    </div>
  );
}
