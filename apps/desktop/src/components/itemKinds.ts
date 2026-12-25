import type { OwnedItem } from "../store/types";

/** Catalogue kinds, as the player knows them. */
export const KINDS: Record<string, string> = {
  "weapons/weapons": "Weapons",
  "weapons/accessories": "Accessories",
  "weapons/mods": "Weapon mods",
  "weapons/underbarrel": "Underbarrel weapons",
  "armor/armors": "Armor",
  "armor/mods": "Armor mods",
  "gear/gears": "Gear",
  "vehicles/vehicles": "Vehicles",
  "vehicles/mods": "Vehicle mods",
  "vehicles/weaponmounts": "Weapon mounts",
  "vehicles/weaponmountmods": "Mount mods",
  "cyberware/cyberwares": "Cyberware",
  "bioware/biowares": "Bioware",
  "lifestyles/lifestyles": "Lifestyles",
  "drugs/drugs": "Drugs",
  "cyberware/suites": "Suites",
};

/** Only one edition's data has these. */
const EDITION: Record<string, string> = { "drugs/drugs": "SR5", "cyberware/suites": "SR4" };

export const soldIn = (kind: string, edition: string) => !EDITION[kind] || EDITION[kind] === edition;

const PARTS: Record<string, string[]> = {
  "weapons/weapons": ["weapons/accessories", "weapons/mods", "weapons/underbarrel"],
  "weapons/accessories": ["gear/gears"],
  "armor/armors": ["armor/mods", "gear/gears"],
  "gear/gears": ["gear/gears"],
  "cyberware/cyberwares": ["cyberware/cyberwares", "gear/gears"],
  "vehicles/vehicles": ["vehicles/mods", "vehicles/weaponmounts", "gear/gears"],
  "vehicles/weaponmounts": ["weapons/weapons", "vehicles/weaponmountmods"],
  "vehicles/mods": ["weapons/weapons", "cyberware/cyberwares"],
};

/** A mount is its size; the rest of what makes it up is fitted in it, and named by its choice. */
export function isMountOption(item: OwnedItem): boolean {
  return item.kind === "vehicles/weaponmounts" && !["Size", ""].includes(String(item.data.category ?? ""));
}

/** What can go in this item. */
export function partKinds(item: OwnedItem, edition: string): string[] {
  if (isMountOption(item)) return [];
  const armed = /^(Weapon Mount|Mechanical Arm)/.test(item.name) || !!item.data.weaponmountcategories;
  return (PARTS[item.kind] ?? []).filter((kind) => {
    // SR5 only has accessories, and SR4's weapon mounts are vehicle mods.
    if (kind === "weapons/mods") return edition === "SR4";
    if (kind === "vehicles/weaponmounts") return edition === "SR5";
    if (item.kind !== "vehicles/mods") return true;
    return kind === "weapons/weapons" ? armed : !!item.data.subsystems;
  });
}
