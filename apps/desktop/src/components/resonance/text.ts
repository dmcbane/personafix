import type { DraftComplexForm, FormDice, OwnedItem } from "../../store/types";
import { ECHO, FETTER, PARAGON, SPRITE, STREAM } from "../magic/owner";

export const formLabel = (f: DraftComplexForm) => (f.choice ? `${f.name} (${f.choice})` : f.name);

export const formDetails = (f: DraftComplexForm) =>
  [f.category || [f.target, f.duration].filter(Boolean).join(" · "), f.rating > 0 && `rating ${f.rating}`].filter(Boolean).join(" · ");

/** Dice and fading. */
export function formNumbers(dice?: FormDice): string[] {
  if (!dice) return [];
  const pool = dice.skill && (dice.pool === null ? `needs ${dice.skill}` : `${dice.skill} ${dice.pool}`);
  return [pool, dice.fading && `fading ${dice.fading}`].filter(Boolean);
}

/** SR4 acts several times; SR5 adds dice. */
export const initiativeLine = ({ score, dice }: { score: number; dice: number }, edition: string) =>
  edition === "SR4" ? `${score}, ${dice} pass${dice === 1 ? "" : "es"}` : `${score} + ${dice}d6`;

/** The stream, paragon, sprites and echoes, for the sheet. */
export function learnedLines(items: OwnedItem[]): { id: string; name: string; details: string }[] {
  const names: Record<string, string> = { [STREAM]: "stream", [PARAGON]: "paragon", [ECHO]: "echo" };
  const kinds = [STREAM, PARAGON, SPRITE, ECHO];
  return kinds.flatMap((kind) =>
    items
      .filter((i) => i.kind === kind)
      .map((i) => {
        const fettered = i.children.some((c) => c.kind === FETTER);
        const sprite = [`level ${i.rating}`, `${i.quantity} task${i.quantity === 1 ? "" : "s"} owed`, i.bonded && "registered", fettered && "fettered"];
        const details = kind === SPRITE ? sprite.filter(Boolean).join(" · ") : names[kind];
        return { id: i.id, name: i.choice ? `${i.name} (${i.choice})` : i.name, details };
      }),
  );
}
