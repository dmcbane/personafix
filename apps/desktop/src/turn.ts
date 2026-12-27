// What an SR5 character did in this Combat Turn: Initiative paid, and dice that wait for a defense.
// Pages are those of the SR5 core rulebook. Nothing of it is saved; a new turn starts anew.
import type { CombatAction, Way } from "./store/types";

export interface Boost {
  name: string;
  against: "Anything" | "Melee" | "Matrix";
  whole_turn: boolean;
  way: Way;
}

export interface Turn {
  /** Taken from the Initiative Score. */
  paid: number;
  boosts: Boost[];
  /** Names of the actions, for those that can be done only once. */
  done: string[];
  /** How it was before the last action, and the Edge that it took. */
  before: { turn: Turn; edge: number } | null;
}

export const NEW_TURN: Turn = { paid: 0, boosts: [], done: [], before: null };
/** Uses a technique that wasn't learned, once in a turn (Run & Gun p. 126). */
export const LUCKY_MOVE = "Lucky Move";

/** What is left of the score in this pass: each pass before took 10 (p. 159). */
export const scoreNow = (rolled: number, turn: Turn, pass: number) => rolled - turn.paid - (pass - 1) * 10;

export const edgeOf = (action: CombatAction) => action.edge + (action.untrained ? 1 : 0);

/** Only with enough of the score left (p. 167). `score` is null at tables that don't roll it here. */
export function canDo(turn: Turn, score: number | null, edge: number, action: CombatAction): boolean {
  if (action.lacking || edgeOf(action) > edge) return false;
  if (score !== null && action.initiative > 0 && score < action.initiative) return false;
  if (action.once && turn.done.includes(action.name)) return false;
  if (action.untrained && turn.done.includes(LUCKY_MOVE)) return false;
  // The dice are there already.
  return !turn.boosts.some((b) => b.name === action.name);
}

export function act(turn: Turn, action: CombatAction, way?: Way): Turn {
  const { adds } = action;
  return {
    paid: turn.paid + action.initiative,
    boosts: adds && way ? [...turn.boosts, { name: action.name, ...adds, way }] : turn.boosts,
    done: [...turn.done, action.name, ...(action.untrained ? [LUCKY_MOVE] : [])],
    before: { turn, edge: edgeOf(action) },
  };
}

export const pay = (turn: Turn, paid: number): Turn => ({ ...turn, paid: turn.paid + paid, before: { turn, edge: 0 } });

/** Dice added to a defense, and the lowest limit they bring. Full Defense goes with one of Parry, Block
 *  and Dodge (p. 188), so of those the best counts. */
export function defense(turn: Turn, melee: boolean): { dice: number; limit: Way | null } {
  const whole = turn.boosts.filter((b) => b.against === "Anything");
  const active = melee ? turn.boosts.filter((b) => b.against === "Melee") : [];
  active.sort((a, b) => b.way.dice - a.way.dice);
  const used = [...whole, ...active.slice(0, 1)].map((b) => b.way);
  const limits = used.filter((w) => w.limit_name !== "").sort((a, b) => a.limit - b.limit);
  return { dice: used.reduce((sum, w) => sum + w.dice, 0), limit: limits[0] ?? null };
}

/** A defense in close combat uses up what was for one test (p. 191-192). */
export function defended(turn: Turn): Turn {
  const boosts = turn.boosts.filter((b) => b.whole_turn || b.against !== "Melee");
  return boosts.length === turn.boosts.length ? turn : { ...turn, boosts, before: null };
}
