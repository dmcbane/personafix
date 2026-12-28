import { useState } from "react";
import type { Overdose } from "../store/types";
import { Button, Text } from "./magic/parts";
import { name, t, tn } from "../lang";

export interface Due { name: string; overdose: Overdose }

/** What the next dose would do. */
export function OverdoseAhead({ of: { boxes, resist, with: others } }: { of: Overdose }) {
  return (
    <p className="mt-1 text-xs text-cyber-yellow">
      {resist > 0
        ? t("The next dose is an overdose on top of {drugs}: {n} Stun against Body + Willpower (SR5 p. 415).", {
          drugs: others.map((o) => name(["drugs/drugs", "gear/gears"], o)).join(", "),
          n: boxes,
        })
        : t("By the guideline of SR4A p. 257 the next dose is one too many: {n} box of damage, if the game master says so.", { n: boxes })}
    </p>
  );
}

/** One that was just taken. The player rolls and says what it does. */
export default function OverdoseDue({ due, roll, hurt, done }: {
  due: Due;
  roll: (dice: number, label: string) => number;
  hurt: (kind: "physical" | "stun", boxes: number) => void;
  done: () => void;
}) {
  const { boxes, resist } = due.overdose;
  const [hits, setHits] = useState(0);
  const [rolled, setRolled] = useState(false);
  const left = Math.max(0, boxes - hits);
  const take = (kind: "physical" | "stun") => {
    hurt(kind, left);
    done();
  };
  return (
    <div className="flex flex-wrap items-center gap-3 border border-cyber-yellow/40 rounded px-3 py-2 text-sm" data-testid="overdose">
      <span className="text-cyber-yellow">{t("Overdose of {name}", { name: due.name })}</span>
      <Text>{tn(left, "{n} box", "{n} boxes")}</Text>
      {resist > 0 && !rolled && (
        <Button onClick={() => { setHits(roll(resist, t("Overdose of {name}", { name: due.name }))); setRolled(true); }}>
          {t("Resist with {n} dice", { n: resist })}
        </Button>
      )}
      {left > 0 && <Button onClick={() => take("stun")}>{t("Take {left} {type}", { left, type: t("Stun") })}</Button>}
      {left > 0 && resist === 0 && <Button onClick={() => take("physical")}>{t("Take {left} {type}", { left, type: t("Physical") })}</Button>}
      <Button onClick={done}>{t("No damage")}</Button>
    </div>
  );
}
