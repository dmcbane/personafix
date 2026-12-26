import type { ComputedCharacter, Sr6State } from "../../store/types";

/** States that are on. */
export const inStates = ({ sr6, condition }: ComputedCharacter): Sr6State[] =>
  (sr6?.play.states ?? []).filter((s) => (condition.states?.[s.id] ?? 0) > 0);

export const diceNow = (s: Sr6State, step: number) => s.dice + s.step * (step - 1);

/** What the states that are on add to attributes, for a test with these names. */
export function shifted(saved: ComputedCharacter, names: string[]): number {
  const all = inStates(saved).flatMap((s) => s.shifts.map((x) => ({ ...x, by: x.by * saved.condition.states![s.id] })));
  return all.filter((x) => x.names.some((n) => names.includes(n))).reduce((sum, x) => sum + x.by, 0);
}

/** The same for one attribute, by its code. */
export const shiftOf = (saved: ComputedCharacter, code: string) => shifted(saved, [code]);

/** Dice that the states take or give as they are, whatever the attributes. */
export function flatDice(saved: ComputedCharacter, names: string[]): number {
  const fits = (s: Sr6State) =>
    (s.only.length === 0 || s.only.some((o) => names.includes(o))) && !s.except.some((e) => names.includes(e));
  return inStates(saved).filter(fits).reduce((sum, s) => sum + diceNow(s, saved.condition.states![s.id]), 0);
}

/** Dice from the states that are on, for a test with these names: its own, and codes of attributes. */
export const stateDice = (saved: ComputedCharacter, names: string[]) => flatDice(saved, names) + shifted(saved, names);

/** Boxes that a monitor has more or fewer, as its attribute has changed for a while (p. 38). */
export function boxesFrom(saved: ComputedCharacter, code: string, attribute: number): number {
  const now = Math.max(0, attribute + shiftOf(saved, code));
  return Math.ceil(now / 2) - Math.ceil(attribute / 2);
}
