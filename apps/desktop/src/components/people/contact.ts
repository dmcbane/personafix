import type { Contact, Edition, GroupReach, OwnedItem } from "../../store/types";

export const REACH: { key: keyof GroupReach; label: string; sr4: number[] }[] = [
  { key: "members", label: "Members", sr4: [0, 1, 2, 4, 6] },
  { key: "area", label: "Area", sr4: [0, 1, 2, 4, 6] },
  { key: "resources", label: "Resources", sr4: [] },
  { key: "magic", label: "Magic", sr4: [0, 1, 4, 6] },
  { key: "matrix", label: "Matrix", sr4: [0, 1, 2, 4] },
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
  fixed_loyalty: 0,
  favors: 0,
});

export const reachTotal = (reach: GroupReach) => Object.values(reach).reduce((sum, n) => sum + n, 0);

/** The highest Connection and Loyalty by the rules. */
export const most = (edition: Edition): [number, number] =>
  ({ SR4: [6, 6], SR5: [12, 6], SR6: [12, 12] })[edition] as [number, number];

export const nameOf = (c: Contact) => c.name || c.archetype || "Unnamed contact";

/** What there is to say about a contact beside its ratings, in one line. */
export function describe(c: Contact): string {
  const kind = [c.enemy && "Enemy", c.pet && "Pet", c.group && "Group", c.family && "Family", c.blackmail && "Blackmail"];
  const favors = c.favors > 0 ? `owes you ${c.favors}` : c.favors < 0 && `you owe ${-c.favors}`;
  const reach = c.group_rating > 0 && `Group ${c.group_rating}`;
  return [c.name && c.archetype, ...kind, reach, c.relation, c.metatype, c.gender, c.age, c.location, c.group_name, favors]
    .filter(Boolean)
    .join(" · ");
}

/** The rest: what a player looks up before a meeting. */
export const details = (c: Contact): [string, string][] =>
  (
    [
      ["Paid in", c.payment],
      ["Hobby or vice", c.hobby],
      ["Personal life", c.personal_life],
      ["File", c.file],
      ["Notes", c.notes],
    ] as [string, string][]
  ).filter(([, text]) => text);

/** SR6 rents by the month; the others keep the number with the lifestyle. */
export const monthsPaid = (edition: Edition, item: OwnedItem, months: number): Partial<OwnedItem> =>
  edition === "SR6" ? { quantity: months } : { data: { ...item.data, months: String(months) } };
