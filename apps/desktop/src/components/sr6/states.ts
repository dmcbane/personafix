import type { ComputedCharacter, Sr6Pace, Sr6State, Sr6Status, Sr6StatusDice } from "../../store/types";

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

const fits = ({ only, except }: Pick<Sr6State, "only" | "except">, names: string[]) =>
  (only.length === 0 || only.some((o) => names.includes(o))) && !except.some((e) => names.includes(e));

/** Enough to leave no dice. */
const NONE_LEFT = -1000;

/** Dice that the states take or give as they are, whatever the attributes. */
export function flatDice(saved: ComputedCharacter, names: string[]): number {
  const own = inStates(saved).filter((s) => fits(s, names)).reduce((sum, s) => sum + diceNow(s, saved.condition.states![s.id]), 0);
  const lines = statusLines(saved, names).filter((l) => !l.ask).reduce((sum, l) => sum + (l.failed ? NONE_LEFT : l.now), 0);
  const without = names.includes("Defense") && statuses(saved).some((s) => s.does.no_reaction);
  return own + lines - (without ? saved.computed_attributes.reaction + shiftOf(saved, "REA") : 0);
}

/** Statuses that are on, with their level or number. */
const statuses = (saved: ComputedCharacter): { state: Sr6State; does: Sr6Status; level: number }[] =>
  inStates(saved).flatMap((state) => (state.status ? [{ state, does: state.status, level: saved.condition.states![state.id] }] : []));

interface StatusLine extends Sr6StatusDice {
  key: string;
  label: string;
  /** Dice at the level it has. */
  now: number;
  failed: boolean;
}

/** What the status does to dice at this level. */
export const linesAt = ({ id, label, status }: Sr6State, level: number): StatusLine[] =>
  (status?.dice ?? []).filter((d) => level >= d.from).map((d, i) => (
    { ...d, key: `${id}:${i}`, label, now: d.dice + d.step * (level - 1), failed: d.fails !== null && level >= d.fails }));

/** What the statuses do to the dice of a test with these names. */
export const statusLines = (saved: ComputedCharacter, names: string[]): StatusLine[] =>
  statuses(saved).flatMap(({ state, level }) => linesAt(state, level)).filter((l) => fits(l, names));

/** What the statuses do to the Initiative Score. */
export const statusInitiative = (saved: ComputedCharacter) => statuses(saved).reduce((sum, s) => sum + s.does.initiative, 0);

/** The Defense Rating as it is now. */
export const defenseRating = (saved: ComputedCharacter, rating: number) =>
  Math.max(0, statuses(saved).reduce((sum, s) => sum + s.does.defense_rating * s.level, rating));

/** An Attack Rating as it is now, for a weapon used in this way. What it can't reach stays out of reach. */
export function attackRating(saved: ComputedCharacter, way: string, rating: number | null): number | null {
  const counting = statuses(saved).filter(({ does }) => does.attack_with.length === 0 || does.attack_with.includes(way));
  return rating ? Math.max(0, counting.reduce((sum, s) => sum + s.does.attack_rating, rating)) : rating;
}

/** How far it gets in each way, in metres. The shortest counts, and is halved last. */
export function onFoot(saved: ComputedCharacter): (Sr6Pace & { halved: boolean })[] {
  const does = statuses(saved).map((s) => s.does);
  const halved = does.some((d) => d.halved);
  return saved.sr6!.play.paces.map((pace) => {
    const least = Math.min(pace.walk, ...does.map((d) => d.walk ?? pace.walk));
    return { ...pace, walk: halved ? Math.ceil(least / 2) : least, sprint: Math.min(pace.sprint, ...does.map((d) => d.sprint ?? pace.sprint)), halved };
  });
}

/** What keeps this status from beginning: the name of another, or "". */
export const keptOff = (saved: ComputedCharacter, id: string) =>
  statuses(saved).find(({ does }) => does.keeps_off && does.cancels.includes(id))?.state.label ?? "";

/** The states with this one at a level. Beginning, it ends those that it cancels. */
export function withState(saved: ComputedCharacter, state: Sr6State, level: number): Record<string, number> {
  const now = saved.condition.states ?? {};
  const begins = level > 0 && !now[state.id];
  const ended = begins ? (state.status?.cancels ?? []).filter((id) => now[id] > 0) : [];
  return { ...now, ...Object.fromEntries(ended.map((id) => [id, 0])), [state.id]: level };
}

/** Statuses that do damage at the end of the round. */
export const harming = (saved: ComputedCharacter) => statuses(saved).filter((s) => s.does.damage !== "");

/** Dice from the states that are on, for a test with these names: its own, and codes of attributes. */
export const stateDice = (saved: ComputedCharacter, names: string[]) => flatDice(saved, names) + shifted(saved, names);

/** Boxes that a monitor has more or fewer, as its attribute has changed for a while (p. 38). */
export function boxesFrom(saved: ComputedCharacter, code: string, attribute: number): number {
  const now = Math.max(0, attribute + shiftOf(saved, code));
  return Math.ceil(now / 2) - Math.ceil(attribute / 2);
}
