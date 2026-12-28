// The initiative and the monitors of a character as they are now, with wounds and statuses.
import { boxesFrom, shiftOf, statusInitiative } from "../components/sr6/states";
import { afterWounds } from "../components/sr6/wounds";
import { k } from "../lang/words";
import { sustainPenalty, woundModifier } from "./helpers";
import { hasRule } from "./houseRules";
import type { ComputedCharacter, Condition } from "./types";

/** Where projecting magicians act. */
export const ASTRAL = k("Astral plane");

export interface Place {
  /** "": the physical world. */
  name: string;
  score: number;
  /** Initiative Dice, or passes in SR4. */
  dice: number;
}

/** The character in the form it is in now. What isn't about its body is the same in both: damage,
 * money, people and what it can learn. */
export function inForm(saved: ComputedCharacter): ComputedCharacter {
  const { as_animal, condition } = saved;
  if (!as_animal) return saved;
  if (!condition.animal) return { ...saved, movement: saved.movement.filter((m) => m.form !== "Animal form") };
  return {
    ...as_animal,
    as_animal,
    condition,
    people: saved.people,
    learning: saved.learning,
    nuyen: saved.nuyen,
    total_karma_earned: saved.total_karma_earned,
    total_karma_spent: saved.total_karma_spent,
    initiation_grade: saved.initiation_grade,
    submersion_grade: saved.submersion_grade,
    validation_errors: saved.validation_errors,
  };
}

/** Where else it can act. Another initiative counts in VR: a living persona's, or that of the device in use. */
export function placesOf(saved: ComputedCharacter): Place[] {
  const device = saved.matrix.initiative.filter((i) => i.mode !== "AR").map((i) => ({ ...i, name: i.mode }));
  const vr = saved.sr6?.matrix.modes.filter((m) => m.name !== "AR").map((m) => ({ name: m.name, score: m.initiative, dice: m.dice }));
  const matrix = saved.ai ? [] : vr ?? (saved.matrix.devices.some((d) => d.active) ? device : saved.resonance.persona?.initiatives ?? []);
  const away = saved.sr6?.magic?.astral?.projection;
  const projected = away ? { score: away.initiative, dice: away.initiative_dice } : saved.magic.astral;
  return [...matrix, ...(projected ? [{ ...projected, name: ASTRAL }] : [])];
}

export const placeAt = (saved: ComputedCharacter, name: string): Place =>
  placesOf(saved).find((i) => i.name === name) ?? { name: "", score: saved.initiative, dice: saved.initiative_dice };

/** Boxes of both monitors, as they are now. */
export const monitors = (saved: ComputedCharacter) => ({
  physical: saved.physical_condition_monitor + boxesFrom(saved, "BOD", saved.computed_attributes.body),
  stun: saved.stun_condition_monitor === 0 ? 0 : saved.stun_condition_monitor + boxesFrom(saved, "WIL", saved.computed_attributes.willpower),
});

export const woundsOf = (saved: ComputedCharacter) =>
  woundModifier(saved.pools, saved.condition.physical, saved.condition.stun, saved.sr6?.play.wounds);

/** What takes dice from every test: wounds, sustained magic and the load. */
export const burdenOf = (saved: ComputedCharacter) =>
  woundsOf(saved) + (saved.base.edition === "SR6" ? 0 : sustainPenalty(saved.pools, saved.condition.sustained ?? [])) - (saved.pools.load?.dice ?? 0);

/** Before anything is rolled. */
export function initiativeAt(saved: ComputedCharacter, { name, score }: Place): number {
  const sr6 = saved.base.edition === "SR6";
  const bodily = name === "" ? shiftOf(saved, "REA") + shiftOf(saved, "INT") : 0;
  return Math.max(0, score + (sr6 ? bodily : woundsOf(saved)));
}

/** It counts from now on, also for a score that was rolled before. */
export const slowedBy = (saved: ComputedCharacter) => (saved.base.edition === "SR6" ? statusInitiative(saved) : 0);

/** The condition with a change, and what wounds bring by the optional rules of SR6. */
export function conditionWith(saved: ComputedCharacter, part: Partial<Condition>): Condition {
  const { condition, base } = saved;
  const next = { ...condition, ...part };
  const rules = { bleeding: hasRule(base.build, "bleeding"), dying: hasRule(base.build, "deaths_door") };
  if (!rules.bleeding && !rules.dying) return next;
  return { ...next, states: afterWounds(condition, next, { body: saved.computed_attributes.body, boxes: monitors(saved).physical }, rules) };
}
