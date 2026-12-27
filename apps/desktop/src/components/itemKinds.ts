import { k, name, t } from "../lang";
import type { OwnedItem } from "../store/types";

/** Catalogue kinds, as the player knows them. Shown with `t(…)`. */
export const KINDS: Record<string, string> = {
  "weapons/weapons": k("Weapons"),
  "weapons/accessories": k("Accessories"),
  "weapons/mods": k("Weapon mods"),
  "weapons/underbarrel": k("Underbarrel weapons"),
  "armor/armors": k("Armor"),
  "armor/mods": k("Armor mods"),
  "gear/gears": k("Gear"),
  "vehicles/vehicles": k("Vehicles"),
  "vehicles/mods": k("Vehicle mods"),
  "vehicles/weaponmounts": k("Weapon mounts"),
  "vehicles/weaponmountmods": k("Mount mods"),
  "cyberware/cyberwares": k("Cyberware"),
  "bioware/biowares": k("Bioware"),
  "lifestyles/lifestyles": k("Lifestyles"),
  "drugs/drugs": k("Drugs"),
  "weapons/ammunitionprices": k("Ammunition"),
  "gear/sensorfunctions": k("Sensor functions"),
  "cyberware/suites": k("Suites"),
  "bioware/suites": k("Bioware suites"),
};

const PLACES = [k("Barrel"), k("Stock"), k("Top"), k("Under"), k("Side"), k("Internal")];

/** Where on a weapon something goes, such as "Top/Under", for showing. */
export const placeShown = (mount: string) => mount.split("/").map((m) => (PLACES.includes(m) ? t(m) : m)).join("/");

/** A category of a kind of items, for showing. */
export function categoryShown(kind: string, category: string): string {
  const [file, container] = kind.split("/");
  const own = container === "weaponmounts" ? "weaponmountcategories" : container === "mods" ? "modcategories" : "categories";
  return name([`${file}/${own}`, `${file}/categories`, ""], category);
}

/** An entry of a shop's list, for showing. Its label has what tells it from others of its name. */
export function listingShown(kind: string, { name: english, label, category }: { name: string; label: string; category: string }): string {
  const shown = name(kind === "weapons/underbarrel" ? "weapons/weapons" : kind, english);
  if (label === `${english} (${category})`) return `${shown} (${categoryShown(kind, category)})`;
  return label.startsWith(english) ? shown + label.slice(english.length) : label;
}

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
    ? !/^(cyberware|bioware|vehicles|weapons\/(accessories|mods)|armor\/mods)/.test(kind)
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
  "weapons/weapons": ["weapons/accessories", "weapons/mods"],
  "weapons/accessories": ["gear/gears"],
  "weapons/mods": ["weapons/weapons", "weapons/mods"],
  "armor/armors": ["armor/mods", "armor/armors", "gear/gears"],
  "gear/gears": ["gear/gears", "gear/sensorfunctions"],
  "cyberware/cyberwares": ["cyberware/cyberwares", "weapons/weapons", "gear/gears"],
  "bioware/biowares": ["cyberware/cyberwares"],
  "vehicles/vehicles": ["vehicles/mods", "gear/gears"],
  "vehicles/mods": ["weapons/weapons"],
};
const USUAL_SR6 = ["armor/mods", "vehicles/mods"];

/** What the data says about an SR6 item that matters here. */
interface Rules {
  holds?: string[];
  mounts?: string[];
  addsMounts?: string[];
  modSlots?: number;
}
const rulesOf = (item: OwnedItem) => (item.data.rules ?? {}) as Rules;

/** An SR6 weapon has places for accessories, and slots for modifications. */
function weaponParts(item: OwnedItem): string[] {
  const { holds = [], mounts, modSlots } = rulesOf(item);
  const places = mounts?.length !== 0 || item.children.some((c) => rulesOf(c).addsMounts?.length);
  // Of a weapon bought before the data had them, the slots aren't known.
  const slots = modSlots === undefined ? mounts?.length !== 0 : modSlots > 0;
  const some = slots || holds.length > 0;
  return [...(places || some ? ["weapons/accessories"] : []), ...(some ? ["weapons/mods"] : [])];
}

/** A mount is its size; the rest of what makes it up is fitted in it, and named by its choice. */
export function isMountOption(item: OwnedItem): boolean {
  return item.kind === "vehicles/weaponmounts" && !["Size", ""].includes(String(item.data.category ?? ""));
}

/** What can go in this item. */
export function partKinds(item: OwnedItem, edition: string): string[] {
  if (edition === "SR6") {
    if (item.kind === "weapons/weapons") return weaponParts(item);
    const { holds = [] } = rulesOf(item);
    return (PARTS_SR6[item.kind] ?? []).filter((kind) => USUAL_SR6.includes(kind) || holds.length > 0 || typeof item.data.pilotRating === "number");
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
