import { codes, k, name } from "../lang";
import type { WeaponStats } from "../store/types";

export const weaponShown = (weapon: string) => name(["weapons/weapons", ""], weapon);

/** A weapon's numbers with their labels, leaving out what it doesn't have. The labels are shown with `t(…)`. */
export function weaponNumbers(w: WeaponStats): [string, string][] {
  const { recoil } = w;
  const deployed = recoil && recoil.deployed !== recoil.normal ? ` (${recoil.deployed})` : "";
  const all: [string, string][] = [
    [k("Damage"), codes("damage", w.damage)],
    [k("AP"), codes("damage", w.ap)],
    [k("Accuracy"), w.accuracy],
    [k("Reach"), w.reach === null ? "" : `${w.reach}`],
    [k("Mode"), codes("mode", w.modes)],
    [k("Recoil comp."), recoil ? `${recoil.normal}${deployed}` : ""],
    [k("Ammo"), codes("ammo", w.ammo)],
    [k("Conceal"), w.conceal === 0 ? "" : `${w.conceal > 0 ? "+" : ""}${w.conceal}`],
  ];
  return all.filter(([, value]) => value !== "");
}
