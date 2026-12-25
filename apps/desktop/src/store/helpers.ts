import type { Pools, Situational } from "./types";

export function metatypeLabel(metatype: string, metavariant?: string | null): string {
  return metavariant ? `${metatype} (${metavariant})` : metatype;
}


const signed = (n: number) => (n > 0 ? `+${n}` : `${n}`);

/** Bonuses to add by hand when they apply, e.g. "+2 climbing (Gecko gloves)". */
export function situationalText(list: Situational[]): string {
  return list.map((s) => `${signed(s.value)} ${s.when} (${s.source})`).join("; ");
}

/** Dice lost to damage. Each monitor counts on its own. */
export function woundModifier({ wound_step, wound_offset }: Pools, physical: number, stun: number): number {
  const lost = (filled: number) => Math.floor(Math.max(0, filled - wound_offset) / wound_step);
  return -(lost(physical) + lost(stun)) || 0;
}
