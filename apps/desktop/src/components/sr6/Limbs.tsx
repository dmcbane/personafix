import { useState } from "react";
import type { ComputedCharacter } from "../../store/types";
import { button, field } from "./ui";

const NATURAL = "a natural limb";

/** Dice more or fewer by the attribute that is rolled. */
export interface Limb {
  name: string;
  AGI: number;
  STR: number;
}

/** Lets the player say which limb does something alone (p. 288). null: the character has no such limb. */
export function useLimb({ sr6, computed_attributes: a }: ComputedCharacter) {
  const [name, setName] = useState("");
  const limbs = sr6?.limbs ?? [];
  // What the pools are made of: the lowest of all limbs.
  const agility = Math.min(a.agility, ...limbs.map((l) => l.agility));
  const strength = Math.min(a.strength, ...limbs.map((l) => l.strength));
  const all: Limb[] = [
    ...limbs.map((l, i) => ({ name: limbs.length > 1 ? `${l.name} ${i + 1}` : l.name, AGI: l.agility - agility, STR: l.strength - strength })),
    { name: NATURAL, AGI: a.agility - agility, STR: a.strength - strength },
  ];
  const limb = all.find((l) => l.name === name) ?? null;
  const list = limbs.length === 0 ? null : (
    <label className="flex flex-wrap items-center gap-2 text-xs font-mono text-cyber-text-dim">
      Done with
      <select aria-label="Limb used" value={name} onChange={(e) => setName(e.target.value)} className={field}>
        <option value="">all limbs: the lowest counts</option>
        {limbs.map((_, i) => <option key={i} value={all[i].name}>{all[i].name} alone</option>)}
        <option value={NATURAL}>{NATURAL} alone</option>
      </select>
      p. 288
    </label>
  );
  return { limb, list };
}

/** Dice more or fewer for a skill, if it is that limb that uses it. */
export const byLimb = (saved: ComputedCharacter, limb: Limb | null) => (skill: string) => {
  const attribute = saved.pools.skills.find((s) => s.name === skill)?.attribute;
  return limb && (attribute === "AGI" || attribute === "STR") ? limb[attribute] : 0;
};

/** Tests with the attribute of the limb. */
export function LimbSkills({ saved, limb, wounds, onRoll }: {
  saved: ComputedCharacter; limb: Limb; wounds: number; onRoll: (pool: number, label: string) => void;
}) {
  const skills = saved.pools.skills.filter((s) => s.pool !== null && ["AGI", "STR"].includes(s.attribute));
  return (
    <div className="flex flex-wrap gap-2">
      {skills.map((s) => {
        const pool = Math.max(0, s.pool! + limb[s.attribute as "AGI" | "STR"] + wounds);
        return (
          <button key={s.name} disabled={pool === 0} aria-label={`Roll ${s.name} with ${limb.name}`} onClick={() => onRoll(pool, `${s.name}, ${limb.name} (${pool})`)} className={button}>
            {s.name} {pool}
          </button>
        );
      })}
    </div>
  );
}
