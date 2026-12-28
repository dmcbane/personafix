// Hosts and the IC in them. SR4 (nodes): 20th Anniversary p. 236-238. SR5: core p. 246-248. SR6: core
// p. 185-187. A host is part of the fight, and its IC are fighters.
import { copies, isDown, NEW_FIGHTER, wounds } from "./fight.ts";
import type { ComputedCharacter, Edition, Fight, Fighter, Host, Ic } from "./store/types";

const FOUR = ["attack", "sleaze", "data_processing", "firewall"] as const;
/** What the game data calls the attributes. */
const CALLED: Record<string, "rating" | (typeof FOUR)[number]> = {
  Rating: "rating", Attack: "attack", Sleaze: "sleaze", "Data Processing": "data_processing", Firewall: "firewall",
};
export const HIGHEST = 12;

export const hostOf = (edition: Edition, name: string): Host => {
  const plain = { name, rating: 0, attack: 0, sleaze: 0, data_processing: 0, firewall: 0, response: 0, system: 0, alert: "", cutting: 0, restarting: 0, launched: 0, inside: [] };
  if (edition === "SR4") return { ...plain, response: 3, system: 3, firewall: 3 };
  return { ...plain, rating: 3, attack: 3, sleaze: 4, data_processing: 5, firewall: 6 };
};

/** Another rating, with the attributes in the same order. */
export function withRating(host: Host, rating: number): Host {
  const by = rating - host.rating;
  return { ...host, rating, ...Object.fromEntries(FOUR.map((a) => [a, Math.max(0, host[a] + by)])) };
}

/** They aren't the rating and one, two and three more. */
export const attributesOdd = (host: Host) =>
  FOUR.map((a) => host[a] - host.rating).sort((a, b) => a - b).some((more, i) => more !== i);

/** What a piece of IC has from its host. As it is in hot sim, SR5 gives it four dice; a host has no
 *  Intuition, so that its rating counts instead, as a device's does for mental attributes that an icon lacks (p. 237). */
function numbers(edition: Edition, host: Host, ic: Ic): Partial<Fighter> {
  const [initiative, dice, physical_boxes] =
    edition === "SR4" ? [ic.rating + host.response, 3, 8 + Math.ceil(ic.rating / 2)]
      : edition === "SR5" ? [host.data_processing + host.rating, 4, 8 + Math.ceil(host.rating / 2)]
        : [host.data_processing * 2, 3, host.rating * 2];
  return { initiative, dice, physical_boxes, stun_boxes: 0 };
}

/** Changes the host, and what runs in it. */
export const withHost = (edition: Edition, fight: Fight, host: Host): Fight => ({
  ...fight,
  host,
  fighters: fight.fighters.map((f) => (f.ic ? { ...f, ...numbers(edition, host, f.ic) } : f)),
});

/** The host goes, with all that runs in it. */
export const withoutHost = (fight: Fight): Fight => ({ ...fight, host: null, fighters: fight.fighters.filter((f) => !f.ic) });

export const running = (fight: Fight) => fight.fighters.filter((f) => f.ic && !f.out && !isDown(f));

/** Why this kind can't be launched now. SR4 has no such rules. */
export function unable(edition: Edition, fight: Fight, kind: string): "" | "there" | "full" | "launched" | "late" {
  if (edition === "SR4" || !fight.host) return "";
  const there = running(fight);
  if (there.some((f) => f.ic?.kind === kind)) return "there";
  if (there.length >= fight.host.rating) return "full";
  if (fight.round === 0) return "";
  if (fight.host.launched === fight.round) return "launched";
  return fight.pass > 1 || fight.fighters.some((f) => f.acted) ? "late" : "";
}

/** IC joins the fight. In place of one of its kind that has crashed, if there is any. */
export function launch(edition: Edition, fight: Fight, ic: Ic, id: () => string): Fight {
  const { host } = fight;
  if (!host) return fight;
  const crashed = (f: Fighter) => edition !== "SR4" && f.ic?.kind === ic.kind && isDown(f);
  const there = fight.fighters.filter((f) => !crashed(f));
  const one: Fighter = { ...NEW_FIGHTER, ...numbers(edition, host, ic), name: `${ic.kind} IC`, ic };
  return { ...fight, host: { ...host, launched: fight.round }, fighters: [...there, ...copies(one, 1, there, id)] };
}

/** Its dice. `limit` is of SR5, `rating` the Attack Rating of SR6. */
export function attack(edition: Edition, host: Host, ic: Ic): { dice: number; limit: number | null; rating: number | null } {
  if (edition === "SR4") return { dice: ic.rating + ic.program_rating, limit: null, rating: null };
  const limit = CALLED[ic.limit];
  return {
    dice: host.rating * 2,
    limit: edition === "SR5" && limit ? host[limit] : null,
    rating: edition === "SR6" ? host.attack + host.sleaze : null,
  };
}

/** What the game data says, with the numbers of this host. */
export const said = (text: string, host: Host) =>
  text.replace(/\{Icon: ([^}]+)\}/g, (all, name: string) => (CALLED[name] ? String(host[CALLED[name]]) : all));

/** Dice that somebody without a sheet has lost. Damage in the Matrix takes none from IC in SR5 (p. 228);
 *  in SR6 it only does so for devices (p. 174). */
export function wounded(edition: Edition, fighter: Fighter): number {
  if (fighter.ic && edition !== "SR4") return 0;
  return wounds(fighter, edition === "SR6" && fighter.squad !== null ? 2 : 3);
}

/** SR4: the dice of a node for cutting a connection. */
export const cut = (fight: Fight) => {
  const { host } = fight;
  return host ? host.firewall + host.system + (host.alert === "restricted" ? 4 : 0) + running(fight).length : 0;
};
/** SR4: hits that a node needs to restart. */
export const RESTART = 10;

const MENTAL: Record<string, "willpower" | "intuition" | "logic" | "charisma"> = { WIL: "willpower", INT: "intuition", LOG: "logic", CHA: "charisma" };

/** The dice of a character against IC, without wounds. null: there is nothing to go into the Matrix with. */
export function defenseOf({ base, computed_attributes, matrix, sr6 }: ComputedCharacter, defense: string): number | null {
  const of = (all: { name: string; value: number }[] | undefined, name: string) => all?.find((a) => a.name === name)?.value;
  if (base.edition === "SR4") {
    const own = matrix.devices.find((d) => d.active)?.attributes;
    const [response, firewall] = [of(own, "Response"), of(own, "Firewall")];
    return response === undefined || firewall === undefined ? null : response + firewall;
  }
  if (base.edition === "SR5") return matrix.pools.find((p) => p.name === `${defense} Defense`)?.dice ?? null;
  const [mental, ...icon] = defense.split(" ");
  const value = of(sr6?.matrix.persona?.attributes, icon.join(" "));
  return value === undefined || !MENTAL[mental] ? null : value + computed_attributes[MENTAL[mental]];
}
