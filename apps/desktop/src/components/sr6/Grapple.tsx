import { useState } from "react";
import type { ComputedCharacter, Sr6Grapple } from "../../store/types";
import { Count, Text } from "../magic/parts";
import { stateDice } from "./states";
import { button } from "./ui";
import { t } from "../../lang";

/** Being held takes this many dice from a defense. */
const HELD = 4;

/** Holding someone, or being held (p. 111). The first hold is an attack with bare hands. */
export default function Grapple({ saved, of, wounds, onRoll }: {
  saved: ComputedCharacter;
  of: Sr6Grapple;
  wounds: number;
  onRoll: (pool: number, label: string) => void;
}) {
  const [net, setNet] = useState(1);
  const skilled = wounds + stateDice(saved, ["STR", "Close Combat"]);
  const plain = wounds + stateDice(saved, ["STR"]);
  const test = (label: string, dice: number) => {
    const pool = Math.max(0, dice);
    return <button key={label} disabled={pool === 0} onClick={() => onRoll(pool, `${label} (${pool})`)} className={button}>{label} ({pool})</button>;
  };
  return (
    <details className="bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm">
      <summary className="cursor-pointer text-cyber-text">{t("Grapple (p. 111)")}</summary>
      <div className="mt-2 space-y-2">
        <div className="flex flex-wrap items-center gap-2">
          <Text>{t("After a hit with bare hands:")}</Text>
          <Count label={t("Net hits of the grab")} value={net} max={30} onChange={setNet} />
          {test(t("Get a hold"), of.strength + net + plain)}
          <Text>{t("against Strength")}</Text>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Text>{t("Holding someone:")}</Text>
          {test(t("Keep the hold, hurt or bring down"), of.force + skilled)}
          <Text>{t("Bringing down does {damage}S and the net hits.", { damage: of.tackle })}</Text>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Text>{t("Being grabbed or held:")}</Text>
          {test(t("Against the grab"), of.strength + plain)}
          {test(t("Against being kept"), of.force + skilled - HELD)}
          {test(t("Against being hurt"), of.resist + plain - HELD)}
          {test(t("Against being brought down"), of.stand + plain)}
          {test(t("Break free"), of.force + skilled)}
        </div>
        <Text>{t("Who is held has 4 dice less to defend, and everyone who attacks them gains Edge. All but the first hold are Major Actions.")}</Text>
      </div>
    </details>
  );
}
