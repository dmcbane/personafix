// What takes dice in the Matrix of SR5 and what adds some. Pages are those of the SR5 core rulebook.
import type { Marks, Sr5MatrixState, VehiclePool } from "./store/types";
import type { Turn } from "./turn";

/** The demiGOD is there (p. 232). */
export const CONVERGENCE = 40;
/** The most marks on one icon (p. 236). */
export const MOST_MARKS = 3;

/** Reduction adds up and leaves no less than nothing (p. 230-231). */
export const noiseLeft = (noise: number, reduction: number) => Math.max(0, noise - reduction);

/** Dice for a test in the Matrix. Noise takes none from defenses (p. 231), and what Full Matrix Defense
 *  adds is for those only (p. 240). */
export const matrixDice = (pool: { dice: number; defense?: boolean }, less: { wounds: number; noise: number; defending: number }) =>
  pool.dice + less.wounds + (pool.defense ? less.defending : -less.noise);

/** What an interrupt adds to defenses in the Matrix for the rest of the turn. */
export const defending = (turn: Turn) =>
  turn.boosts.filter((b) => b.against === "Matrix").reduce((sum, b) => sum + b.way.dice, 0);

/** A test with a vehicle: it has no wounds of its rigger if it acts by itself, and noise is only between
 *  the two. */
export function vehicleDice(pool: Pick<VehiclePool, "dice" | "by" | "defense">, wounds: number, noise: number): number | null {
  if (pool.dice === null || pool.by === "Itself") return pool.dice;
  return Math.max(0, pool.dice + wounds - (pool.by === "Remote" && !pool.defense ? noise : 0));
}

const within = (n: number) => Math.min(MOST_MARKS, Math.max(0, n));

/** Marks on something, or its marks on the character. Without any it goes from the list. */
export function marked(all: Marks[], name: string, part: Partial<Marks>): Marks[] {
  return all
    .map((m) => (m.name === name ? { ...m, ...part } : m))
    .map((m) => ({ ...m, own: within(m.own), theirs: within(m.theirs) }))
    .filter((m) => m.own + m.theirs > 0);
}

/** A first mark on something new. */
export function mark(all: Marks[], name: string): Marks[] {
  const wanted = name.trim();
  if (!wanted || all.some((m) => m.name === wanted)) return all;
  return [...all, { name: wanted, own: 1, theirs: 0 }];
}

/** The score and all marks are gone, on both sides (p. 242). */
export const rebooted = (state: Sr5MatrixState): Sr5MatrixState => ({ ...state, overwatch: 0, marks: [] });
