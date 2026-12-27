import { anything, k, t } from "../../lang";
import type { Contact, Edition, GroupReach, OwnedItem } from "../../store/types";

/** The labels are shown with `t(…)`. */
export const REACH: { key: keyof GroupReach; label: string; sr4: number[] }[] = [
  { key: "members", label: k("Members"), sr4: [0, 1, 2, 4, 6] },
  { key: "area", label: k("Area"), sr4: [0, 1, 2, 4, 6] },
  { key: "resources", label: k("Resources"), sr4: [] },
  { key: "magic", label: k("Magic"), sr4: [0, 1, 4, 6] },
  { key: "matrix", label: k("Matrix"), sr4: [0, 1, 2, 4] },
];

export const newContact = (connection: number, loyalty: number): Contact => ({
  id: crypto.randomUUID(),
  name: "",
  connection,
  loyalty,
  archetype: "",
  notes: "",
  group_rating: 0,
  enemy: false,
  free: false,
  family: false,
  blackmail: false,
  group: false,
  pet: false,
  metatype: "",
  gender: "",
  age: "",
  relation: "",
  payment: "",
  hobby: "",
  personal_life: "",
  location: "",
  group_name: "",
  file: "",
  reach: { members: 0, area: 0, resources: 0, magic: 0, matrix: 0 },
  brought_by: "",
  raised: 0,
  fixed_loyalty: 0,
  favors: 0,
});

export const reachTotal = (reach: GroupReach) => Object.values(reach).reduce((sum, n) => sum + n, 0);

/** The highest Connection and Loyalty by the rules. */
export const most = (edition: Edition): [number, number] =>
  ({ SR4: [6, 6], SR5: [12, 6], SR6: [12, 12] })[edition] as [number, number];

/** For showing; what is stored needs the English words. */
export const nameOf = (c: Contact) => c.name || (c.archetype && anything(c.archetype)) || t("Unnamed contact");

/** What there is to say about a contact beside its ratings, in one line. */
export function describe(c: Contact): string {
  const kind = [c.enemy && t("Enemy"), c.pet && t("Pet"), c.group && t("Group"), c.family && t("Family"), c.blackmail && t("Blackmail")];
  // A group owes nothing: what it does depends on Loyalty.
  const favors = c.group ? false : c.favors > 0 ? t("owes you {n}", { n: c.favors }) : c.favors < 0 && t("you owe {n}", { n: -c.favors });
  const reach = c.group_rating > 0 && t("Group {n}", { n: c.group_rating });
  const listed = (text: string) => text && anything(text);
  const about = [c.relation, c.metatype, c.gender, c.age].map(listed);
  return [c.name && listed(c.archetype), ...kind, reach, ...about, c.location, c.group_name, favors]
    .filter(Boolean)
    .join(" · ");
}

/** The rest: what a player looks up before a meeting. */
export const details = (c: Contact): [string, string][] =>
  (
    [
      [t("Paid in"), c.payment && anything(c.payment)],
      [t("Hobby or vice"), c.hobby && anything(c.hobby)],
      [t("Personal life"), c.personal_life && anything(c.personal_life)],
      [t("File"), c.file],
      [t("Notes"), c.notes],
    ] as [string, string][]
  ).filter(([, text]) => text);

/** SR6 rents by the month; the others keep the number with the lifestyle. */
export const monthsPaid = (edition: Edition, item: OwnedItem, months: number): Partial<OwnedItem> =>
  edition === "SR6" ? { quantity: months } : { data: { ...item.data, months: String(months) } };
