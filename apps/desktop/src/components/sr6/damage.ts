import type { ComputedCharacter, Condition } from "../../store/types";
import { boxesFrom } from "./states";

/** What it does to the monitors to take this many boxes. */
export function hurt(saved: ComputedCharacter, boxes: number, physical: boolean): Partial<Condition> {
  const { condition } = saved;
  const stun = physical ? 0 : Math.min(boxes, Math.max(0, saved.stun_condition_monitor + boxesFrom(saved, "WIL", saved.computed_attributes.willpower) - condition.stun));
  // What a full Stun monitor can't hold becomes Physical (p. 38).
  return { stun: condition.stun + stun, physical: condition.physical + boxes - stun };
}
