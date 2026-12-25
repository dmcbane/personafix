import type { WeaponStats } from "../store/types";

/** A weapon's numbers with their labels, leaving out what it doesn't have. */
export function weaponNumbers(w: WeaponStats): [string, string][] {
  const { recoil } = w;
  const deployed = recoil && recoil.deployed !== recoil.normal ? ` (${recoil.deployed})` : "";
  const all: [string, string][] = [
    ["Damage", w.damage],
    ["AP", w.ap],
    ["Accuracy", w.accuracy],
    ["Reach", w.reach === null ? "" : `${w.reach}`],
    ["Mode", w.modes],
    ["Recoil comp.", recoil ? `${recoil.normal}${deployed}` : ""],
    ["Ammo", w.ammo],
    ["Conceal", w.conceal === 0 ? "" : `${w.conceal > 0 ? "+" : ""}${w.conceal}`],
  ];
  return all.filter(([, value]) => value !== "");
}
