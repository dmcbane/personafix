/** What wounds bring at a table with optional rules (Companion p. 145). */

export interface Wounds {
  physical: number;
  stun: number;
  states?: Record<string, number>;
}

/** The states after the monitors changed: who bleeds, and who is dying. */
export function afterWounds(
  before: Wounds, after: Wounds, { body, boxes }: { body: number; boxes: number }, rules: { bleeding: boolean; dying: boolean },
): Record<string, number> {
  const states = { ...after.states };
  const taken = after.physical - before.physical;
  if (rules.bleeding) {
    if (taken > body) states.bleeding = 1;
    else if (states.bleeding > 0 && (taken < 0 || after.stun < before.stun)) states.bleeding = 0;
  }
  const beyond = ({ physical }: Wounds) => Math.max(0, physical - boxes);
  const more = beyond(after) - beyond(before);
  if (rules.dying) {
    if (more > 0 && !states["deaths-door"]) states["deaths-door"] = 1;
    else if (more < 0 && states["deaths-door"] > 0) states["deaths-door"] = 0;
  }
  return states;
}
