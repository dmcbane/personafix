// Chases, with hits that were rolled here or at the table. SR4: 20th Anniversary p. 169-171. SR5: core
// p. 201-205. In SR4 all are at one range; in SR5 each pursuer has its own.
import { vehicleDice } from "./matrix5.ts";
import type { Car, Chase, Edition, VehiclePool, VehicleSheet } from "./store/types";

export type Action = "open" | "control" | "breakoff" | "cutoff" | "maneuver" | "ram" | "closer" | "away" | "stunt";
export type Side = "quarry" | "hunters";

/** Short, Medium, Long, Extreme. */
export const FARTHEST = 3;
const LONG = 2;

export const NEW_CAR: Car = {
  id: "", name: "", flees: false, driver: "", vehicle: "", way: "", rig: 0, dice: 0, handling: 0, speed: 0, accel: 1, body: 0,
  range: LONG, bonus: 0, earned: 0, broke: 0, drove: false, tried: false, loose: 0, gone: "",
};
export const NO_CHASE: Chase = { turn: 1, range: LONG, fast: true, terrain: 0, cars: [], tests: [] };

/** The tests with which somebody can drive it. */
export const waysOf = (vehicle: Pick<VehicleSheet, "pools">): VehiclePool[] =>
  vehicle.pools.filter((p) => !p.defense && p.by !== "Itself" && p.dice !== null);

/** What the sheet says about driving a vehicle in one of its ways; without one, by hand if that can be done.
 *  `less`: what wounds and the like take from every test. */
export function driven(edition: Edition, vehicle: Pick<VehicleSheet, "pools" | "stats">, way: string, less: number, noise: number): Partial<Car> {
  const ways = waysOf(vehicle);
  const pool = ways.find((p) => p.name.english === way) ?? ways.find((p) => p.by === "Driver") ?? ways[0];
  const { handling, speed, accel, body } = vehicle.stats;
  // SR5 p. 452: jumped in, the rig is in the limit already, and raises Speed as well.
  const limit = Number(pool?.limit.args?.road ?? handling);
  const rig = edition === "SR5" ? Math.max(0, limit - handling) : 0;
  return { way: pool?.name.english ?? "", rig, dice: pool ? vehicleDice(pool, less, noise) ?? 0 : 0, handling: handling + rig, speed: speed + rig, accel, body };
}

/** SR5 p. 201: whoever is jumped in has lower thresholds. */
export const eased = (car: Pick<Car, "rig">, threshold: number) => (car.rig > 0 ? Math.min(threshold, Math.max(1, threshold - car.rig)) : threshold);

/** Something to say on the screen. */
export interface Told {
  what: string;
  who: string;
  whom?: string;
  n?: number;
  m?: number;
}
export interface Result {
  chase: Chase;
  told: Told[];
}

const there = (c: Chase) => c.cars.filter((x) => x.gone === "");
const mates = (c: Chase, one: Car) => there(c).filter((x) => x.flees === one.flees);
const rivals = (c: Chase, one: Car) => there(c).filter((x) => x.flees !== one.flees);
const alter = (c: Chase, to: (car: Car) => Partial<Car>): Chase => ({ ...c, cars: c.cars.map((x) => ({ ...x, ...to(x) })) });
const alterOne = (c: Chase, id: string, part: Partial<Car>) => alter(c, (x) => (x.id === id ? part : {}));

/** One side has nobody left who takes part. */
export const over = (c: Chase) => c.cars.length > 0 && (["quarry", "hunters"] as Side[]).some((side) => !there(c).some((x) => x.flees === (side === "quarry")));

/** How far a vehicle is from the other side. */
export const rangeOf = (edition: Edition, c: Chase, car: Car) => {
  if (edition === "SR4") return c.range;
  return car.flees ? Math.min(FARTHEST, ...rivals(c, car).map((x) => x.range)) : car.range;
};

/** Dice for a test: `dice` of a vehicle are those of its Vehicle Test, with Handling in SR4. */
export function diceFor(edition: Edition, c: Chase, id: string, action: Action): number {
  const car = c.cars.find((x) => x.id === id);
  if (!car) return 0;
  let dice = car.dice - (car.loose > 0 ? 2 : 0);
  if (edition !== "SR4") return Math.max(0, dice);
  const [own, other] = [mates(c, car), rivals(c, car)];
  if (action === "open") {
    const best = (all: Car[]) => Math.max(0, ...all.map((x) => x.speed));
    dice += 2 * own.length - 2 * other.length + car.bonus + Math.floor(Math.max(0, best(own) - best(other)) / 10);
  } else if (action !== "control") {
    const sum = (all: Car[]) => all.reduce((n, x) => n + x.speed, 0);
    dice -= Math.floor(Math.max(0, sum(other) - sum(own)) / 20);
  }
  return Math.max(0, dice);
}

/** SR5: the most hits that count. */
export function limitFor(edition: Edition, c: Chase, id: string, action: Action): number | null {
  const car = c.cars.find((x) => x.id === id);
  if (edition !== "SR5" || !car) return null;
  return c.fast && !["cutoff", "control"].includes(action) ? car.speed : car.handling;
}

export function able(edition: Edition, c: Chase, id: string, action: Action): boolean {
  const car = there(c).find((x) => x.id === id);
  if (!car || car.drove) return false;
  // SR5 p. 203: nothing else until it is under control.
  if (edition === "SR5" && car.loose > 0) return action === "control";
  const short = edition === "SR4" ? c.range === 0 : car.flees ? rivals(c, car).some((x) => x.range === 0) : car.range === 0;
  switch (action) {
    case "control": return true;
    case "cutoff":
    case "ram": return short;
    case "breakoff": return edition === "SR4" && c.range === LONG;
    case "maneuver": return edition === "SR4";
    case "closer":
    case "away": return edition === "SR5";
    case "stunt": return edition === "SR5" && car.flees;
    default: return false;
  }
}

/** Whom it can ram or cut off. */
export const inReach = (edition: Edition, c: Chase, id: string): Car[] => {
  const car = c.cars.find((x) => x.id === id);
  if (!car) return [];
  return rivals(c, car).filter((x) => (edition === "SR4" ? c.range : car.flees ? x.range : car.range) === 0);
};

/** SR4: who has won the test that opens a turn. Edge, Reaction and Handling break a tie. */
export function winner(c: Chase, hits: Record<string, number>): Side | "tied" {
  const best = (flees: boolean) => Math.max(0, ...there(c).filter((x) => x.flees === flees).map((x) => hits[x.id] ?? 0));
  const by = best(true) - best(false);
  return by === 0 ? "tied" : by > 0 ? "quarry" : "hunters";
}

/** SR4: the winner of that test changes the range. Away from Long, nobody can go on breaking off. */
export function shift(c: Chase, by: number): Chase {
  const range = Math.min(FARTHEST, Math.max(0, c.range + by));
  return { ...alter(c, () => (range === LONG ? {} : { broke: 0 })), range };
}

/** Somebody is out of it, and so are the tests they still had to make. */
const leave = (c: Chase, id: string, gone: Car["gone"]): Chase => ({ ...alterOne(c, id, { gone }), tests: c.tests.filter((x) => x.car !== id) });

export interface Deed {
  car: string;
  action: Action;
  hits: number;
  /** Those of the target, for a cut off or a ram. */
  against: number;
  /** The game master's, with the terrain. */
  threshold: number;
  target: string;
}

/** The one action that a driver has in a turn. */
export function act(edition: Edition, before: Chase, { car: id, action, hits, against, threshold, target }: Deed): Result {
  const car = there(before).find((x) => x.id === id);
  if (!car) return { chase: before, told: [] };
  const c = alterOne(before, id, { drove: true, tried: action === "breakoff" });
  const say = (what: string, more: Partial<Told> = {}): Told => ({ what, who: car.name, ...more });
  const own = eased(car, threshold);
  const net = hits - own;
  const other = there(c).find((x) => x.id === target);

  if (action === "control") {
    const holds = hits >= own;
    return { chase: holds ? alterOne(c, id, { loose: 0 }) : c, told: [say(holds ? "controlled" : "uncontrolled")] };
  }
  if (action === "breakoff") {
    // One more for each pursuer after the first.
    const needed = threshold + Math.max(0, rivals(c, car).length - 1);
    if (hits < needed) return { chase: alterOne(c, id, { broke: 0 }), told: [say("caught")] };
    const broke = car.broke + 1;
    const next = alterOne(c, id, { broke });
    return broke < 3 ? { chase: next, told: [say("breaking", { n: broke })] } : { chase: leave(next, id, "escaped"), told: [say("escaped")] };
  }
  if (action === "maneuver") {
    const earned = Math.max(0, net);
    return { chase: alterOne(c, id, { earned }), told: [say(earned > 0 ? "maneuvered" : "nothing", { n: earned })] };
  }
  if (action === "cutoff") {
    const by = hits - against;
    if (!other || by === 0 || (edition === "SR5" && by < 0)) return { chase: c, told: [say("nothing")] };
    const loser = by > 0 ? other : car;
    const crash = edition === "SR4"
      ? { car: loser.id, kind: "crash", threshold, dice: -Math.abs(by) }
      : { car: loser.id, kind: "crash", threshold: by, dice: 0 };
    return { chase: { ...c, tests: [...c.tests, crash] }, told: [{ what: "cut", who: loser.name }] };
  }
  if (action === "ram") {
    if (!other || hits <= against) return { chase: c, told: [say("nothing")] };
    if (edition === "SR5") return { chase: c, told: [say("rammed5", { whom: other.name, n: car.body + hits - against, m: Math.ceil(car.body / 2) })] };
    const crash = (who: string, needed: number) => ({ car: who, kind: "crash", threshold: needed, dice: 0 });
    return { chase: { ...c, tests: [...c.tests, crash(id, 2), crash(other.id, 3)] }, told: [say("rammed4", { whom: other.name, n: car.body })] };
  }
  if (action === "stunt") {
    if (net < 0) return { chase: alterOne(c, id, { loose: c.turn }), told: [say("uncontrolled")] };
    const follow = rivals(c, car).map((x) => ({ car: x.id, kind: "follow", threshold, dice: 0 }));
    return { chase: { ...c, tests: [...c.tests, ...follow] }, told: [say("stunt")] };
  }
  if (action !== "closer" && action !== "away") return { chase: before, told: [] };
  const steps = Math.min(car.accel, Math.max(0, net));
  if (steps === 0) return { chase: c, told: [say("nothing")] };
  const by = action === "closer" ? -steps : steps;
  const moved = (x: Car) => (car.flees ? x.flees !== car.flees && x.gone === "" : x.id === id);
  const lost = c.cars.filter((x) => moved(x) && x.range + by > FARTHEST);
  const next = alter(c, (x) => (moved(x) ? { range: Math.min(FARTHEST, Math.max(0, x.range + by)) } : {}));
  // A pursuer that falls back on purpose needs no test to lose them.
  if (!car.flees && lost.length > 0) return { chase: leave(next, id, "lost"), told: [say("lost")] };
  const sight = lost.map((x) => ({ car: x.id, kind: "sight", threshold, dice: 0 }));
  return { chase: { ...next, tests: [...next.tests, ...sight] }, told: [say(action, { n: steps })] };
}

/** One of the tests that an action has brought. */
export function answer(edition: Edition, c: Chase, at: number, hits: number): Result {
  const test = c.tests[at];
  const car = test && c.cars.find((x) => x.id === test.car);
  if (!car) return { chase: c, told: [] };
  const rest = { ...c, tests: c.tests.filter((_, i) => i !== at) };
  const say = (what: string): Told[] => [{ what, who: car.name }];
  if (hits >= eased(car, test.threshold)) return { chase: rest, told: say("passed") };
  if (test.kind === "crash") return { chase: leave(rest, car.id, "crashed"), told: say("crashed") };
  if (test.kind === "follow" && rangeOf(edition, rest, car) < FARTHEST) return { chase: alterOne(rest, car.id, { range: car.range + 1 }), told: say("behind") };
  return { chase: leave(rest, car.id, "lost"), told: say("lost") };
}

/** Whoever didn't drive has lost control. The second time, the vehicle crashes in SR4 (p. 168, 170), and its
 *  Pilot takes over in SR5 (p. 202). */
export function nextTurn(edition: Edition, c: Chase): Chase {
  const next = alter(c, (x) => {
    const fresh = { drove: false, bonus: x.earned, earned: 0, broke: x.tried ? x.broke : 0, tried: false };
    if (x.gone !== "") return fresh;
    if (x.loose > 0 && x.loose < c.turn) return edition === "SR4" ? { ...fresh, gone: "crashed" as const } : { ...fresh, loose: 0 };
    return { ...fresh, loose: x.drove ? x.loose : c.turn };
  });
  return { ...next, turn: c.turn + 1, tests: next.tests.filter((t) => next.cars.some((x) => x.id === t.car && x.gone === "")) };
}
