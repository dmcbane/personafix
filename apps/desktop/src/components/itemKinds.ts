/** Catalogue kinds, as the player knows them. */
export const KINDS: Record<string, string> = {
  "weapons/weapons": "Weapons",
  "weapons/accessories": "Accessories",
  "weapons/mods": "Weapon mods",
  "armor/armors": "Armor",
  "armor/mods": "Armor mods",
  "gear/gears": "Gear",
  "vehicles/vehicles": "Vehicles",
  "vehicles/mods": "Vehicle mods",
  "cyberware/cyberwares": "Cyberware",
  "bioware/biowares": "Bioware",
  "lifestyles/lifestyles": "Lifestyles",
};

const PARTS: Record<string, string[]> = {
  "weapons/weapons": ["weapons/accessories", "weapons/mods"],
  "weapons/accessories": ["gear/gears"],
  "armor/armors": ["armor/mods", "gear/gears"],
  "gear/gears": ["gear/gears"],
  "cyberware/cyberwares": ["cyberware/cyberwares", "gear/gears"],
  "vehicles/vehicles": ["vehicles/mods", "gear/gears"],
  "vehicles/mods": ["weapons/weapons", "cyberware/cyberwares"],
};

/** What can go in an item of this kind. */
export function partKinds(kind: string, edition: string): string[] {
  // SR5 only has accessories.
  return (PARTS[kind] ?? []).filter((k) => k !== "weapons/mods" || edition === "SR4");
}
