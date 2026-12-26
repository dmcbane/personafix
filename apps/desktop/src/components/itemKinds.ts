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
  "weapons/ammunitionprices": "Ammunition",
  "gear/sensorfunctions": "Sensor functions",
  "cyberware/suites": "Suites",
  "bioware/suites": "Bioware suites",
};

/** Not every edition's data has these. */
const EDITIONS: Record<string, string[]> = {
  "drugs/drugs": ["SR5", "SR6"],
  "cyberware/suites": ["SR4", "SR5"],
  "bioware/suites": ["SR4", "SR5"],
  "weapons/ammunitionprices": ["SR6"],
};

export const soldIn = (kind: string, edition: string) => EDITIONS[kind]?.includes(edition) ?? true;

/** Whether several of these can be bought at once. */
export const inNumbers = (kind: string, edition: string) =>
  edition === "SR6"
    ? !/^(cyberware|bioware|vehicles|weapons\/accessories|armor\/mods)/.test(kind)
    : ["gear/gears", "drugs/drugs"].includes(kind);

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

/** In SR6 the data says what else each item holds. */
const PARTS_SR6: Record<string, string[]> = {
  "weapons/weapons": ["weapons/accessories"],
  "weapons/accessories": ["gear/gears"],
  "armor/armors": ["armor/mods", "gear/gears"],
  "gear/gears": ["gear/gears", "gear/sensorfunctions"],
  "cyberware/cyberwares": ["cyberware/cyberwares", "weapons/weapons", "gear/gears"],
  "bioware/biowares": ["cyberware/cyberwares"],
  "vehicles/vehicles": ["vehicles/mods", "gear/gears"],
  "vehicles/mods": ["weapons/weapons"],
};
const USUAL_SR6 = ["weapons/accessories", "armor/mods", "vehicles/mods"];

/** A mount is its size; the rest of what makes it up is fitted in it, and named by its choice. */
export function isMountOption(item: OwnedItem): boolean {
  return item.kind === "vehicles/weaponmounts" && !["Size", ""].includes(String(item.data.category ?? ""));
}

/** What can go in this item. */
export function partKinds(item: OwnedItem, edition: string): string[] {
  if (edition === "SR6") {
    const { holds = [], mounts } = (item.data.rules ?? {}) as { holds?: string[]; mounts?: string[] };
    const usual = USUAL_SR6.filter((kind) => kind !== "weapons/accessories" || mounts?.length !== 0);
    return (PARTS_SR6[item.kind] ?? []).filter((kind) => usual.includes(kind) || holds.length > 0);
  }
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
