// SR5's alchemical preparations. Pages are in `test/preparations.test.mjs`.

/** What sets a preparation off, and the drain it adds. */
export const TRIGGERS = { Command: 2, Contact: 1, Time: 2 } as const;
export type Trigger = keyof typeof TRIGGERS;

/** Healing spells only wait for a command. */
export const triggersFor = (category: string): Trigger[] => (category === "Health" ? ["Command"] : ["Command", "Contact", "Time"]);

/** The limit of the test that makes it. `strength`: what the reagents used up count as; none: the Force. */
export const makingLimit = (force: number, strength: number) => (strength > 0 ? Math.floor(strength) : force);

/** 0: it failed. `against`: hits of the preparation's Force. */
export const potency = (hits: number, limit: number, against: number) => Math.max(0, Math.min(hits, limit) - against);

/** Whether the drain is Physical. */
export const physicalDrain = (hits: number, limit: number, magic: number) => Math.min(hits, limit) > magic;

/** What is left of the Potency after so many hours: all of it for twice as many, and then one less for each. */
export const potencyAfter = (first: number, hours: number) => Math.max(0, first - Math.max(0, Math.floor(hours) - 2 * first));
