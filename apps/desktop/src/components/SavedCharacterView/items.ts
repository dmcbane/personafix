import { type Belongings, type ComputedCharacter, type DraftAugmentation } from "../../store/types";

export function partsOf(belongings: Belongings, itemId: string): string[] {
  return belongings.parts.find((p) => p.item_id === itemId)?.names ?? [];
}

export function partsText(belongings: Belongings, itemId: string): string {
  const parts = partsOf(belongings, itemId);
  return parts.length > 0 ? ` (with ${parts.join(", ")})` : "";
}

/** "8/6" is ballistic and impact armor, in SR4. */
export function armorText(saved: ComputedCharacter): string {
  const { effective_armor, impact_armor } = saved;
  return impact_armor === null ? `${effective_armor}` : `${effective_armor}/${impact_armor}`;
}

/** What an implant takes at its grade: "0.80". */
export function essenceText(a: DraftAugmentation): string {
  return ((a.essence_cost * (a.grade_percent ?? 100)) / 10_000).toFixed(2);
}
