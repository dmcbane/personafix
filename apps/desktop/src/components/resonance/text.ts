import { initiativeShown } from "../../store/helpers";
import type { DraftComplexForm, FormDice, FormOption, OwnedItem } from "../../store/types";
import { ECHO, FETTER, FORM, PARAGON, SPRITE, STREAM } from "../magic/owner";
import { learnedName } from "../magic/parts";
import { codes, k, name, t, tn } from "../../lang";

// All of it is for showing.

export const optionName = (option: string) => name("programs/options", option);

export const optionLabel = (o: FormOption) => (o.rating > 0 ? `${optionName(o.name)} ${o.rating}` : optionName(o.name));

export const formLabel = (f: DraftComplexForm) => learnedName(FORM, f.name, f.choice);

export const formDetails = (f: DraftComplexForm) =>
  [
    f.category ? name("programs/categories", f.category) : [f.target && codes("range", f.target), f.duration && codes("duration", f.duration)].filter(Boolean).join(" · "),
    f.rating > 0 && t("rating {n}", { n: f.rating }),
    ...(f.options ?? []).map(optionLabel),
  ].filter(Boolean).join(" · ");

/** Dice and fading. */
export function formNumbers(dice?: FormDice): string[] {
  if (!dice) return [];
  const skill = dice.skill && name("skills/skills", dice.skill);
  const pool = skill && (dice.pool === null ? t("needs {skill}", { skill }) : `${skill} ${dice.pool}`);
  if (dice.by_attribute?.length) {
    return [t("{skill} with {dice}", { skill, dice: dice.by_attribute.map(([code, n]) => `${t(code)} ${n}`).join(", ") })];
  }
  return [pool, dice.fading && t("fading {fading}", { fading: codes("formula", dice.fading) })].filter(Boolean);
}

export const initiativeLine = ({ score, dice }: { score: number; dice: number }, edition: string) => initiativeShown(edition, score, dice);

/** The stream, paragon, sprites and echoes, for the sheet. */
export function learnedLines(items: OwnedItem[]): { id: string; name: string; details: string }[] {
  const names: Record<string, string> = { [STREAM]: k("stream"), [PARAGON]: k("paragon"), [ECHO]: k("echo") };
  const kinds = [STREAM, PARAGON, SPRITE, ECHO];
  return kinds.flatMap((kind) =>
    items
      .filter((i) => i.kind === kind)
      .map((i) => {
        const fettered = i.children.some((c) => c.kind === FETTER);
        const sprite = [t("level {n}", { n: i.rating }), tn(i.quantity, "{n} task owed", "{n} tasks owed"), i.bonded && t("registered"), fettered && t("fettered")];
        const details = kind === SPRITE ? sprite.filter(Boolean).join(" · ") : t(names[kind]);
        return { id: i.id, name: learnedName(kind, i.name, i.choice), details };
      }),
  );
}
