import { useState } from "react";
import type { LedgerEvent, Sr6Magic } from "../../store/types";
import type { RollResult } from "../DiceRoller";
import { newItem } from "../magic/owner";
import { Button, FIELD, Text } from "../magic/parts";
import { pageShown } from "./ui";
import { name, t, tn } from "../../lang";

/** Foci are among the gear. */
const FOCUS = "gear/gears";

interface Props {
  magic: Sr6Magic;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  act: (pool: number, label: string) => RollResult;
  roll: (pool: number, label: string) => RollResult;
  resist: (what: string, value: number, dice?: number, physical?: boolean | null) => void;
}

/** Drams more, with those there are already. */
const gained = (magic: Sr6Magic, drams: number): LedgerEvent => {
  const own = magic.reagents[0];
  if (own) return { ItemChanged: { item_id: own.id, item_name: own.name, change: { quantity: own.drams + drams }, nuyen: 0, karma: 0 } };
  const item = newItem({ kind: "gear/gears", name: "Reagents", quantity: drams, data: { magic: { reagents: true }, rules: { plain: true } } });
  return { ItemAcquired: { item, parent_id: null, nuyen: 0, karma: 0 } };
};

/** Taking one's own focus apart gives back some of its reagents (p. 153). */
export default function BreakDown({ magic, busy, apply, act, roll, resist }: Props) {
  const [id, setId] = useState("");
  const [result, setResult] = useState("");
  const focus = magic.foci.find((f) => f.id === id);
  const pool = magic.rolls.find((r) => r.name === "Disenchant")?.pool;
  if (pool === undefined || (magic.foci.length === 0 && !result)) return null;
  const tooStrong = !!focus && focus.force > 2 * magic.magic;
  const most = focus ? Math.floor(Math.max(focus.force, focus.karma) / 3) : 0;
  const undo = () => {
    if (!focus) return;
    const shown = name(FOCUS, focus.name);
    const mine = act(pool, t("Break down {name}", { name: shown })).hits;
    const against = roll(focus.force, t("{name}, Force {force}", { name: shown, force: focus.force })).hits;
    if (against > 0) resist(t("breaking down {name}", { name: shown }), against, undefined, focus.force > magic.magic);
    if (mine <= against) return setResult(t("{name} holds.", { name: shown }));
    const drams = Math.min(most, act(pool, t("Reagents from it")).hits);
    apply([
      { ItemRemoved: { item_id: focus.id, item_name: focus.name, nuyen: 0, reason: "Broken down" } },
      ...(drams > 0 ? [gained(magic, drams)] : []),
    ]);
    setResult(t("{name} is gone and leaves {drams} drams of reagents.", { name: shown, drams }));
    setId("");
  };
  return (
    <div className="border-t border-cyber-border pt-3">
      <h3 className="text-cyber-blue font-mono text-xs font-semibold mb-2">{t("Break down a focus")}</h3>
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label={t("Focus to break down")} value={id} onChange={(e) => { setId(e.target.value); setResult(""); }} className={FIELD}>
          <option value="">{t("Choose one of yours…")}</option>
          {magic.foci.map((f) => <option key={f.id} value={f.id}>{t("{name}, Force {force}", { name: name(FOCUS, f.name), force: f.force })}</option>)}
        </select>
        <Button label={t("Break it down")} disabled={busy || !focus || tooStrong} onClick={undo}>{t("Break it down ({pool} dice)", { pool })}</Button>
        {focus && <Text>{[tn(focus.force, "{n} hour", "{n} hours"), t("up to {most} drams of reagents", { most }), pageShown(153)].join(" · ")}</Text>}
      </div>
      {tooStrong && <p className="mt-2 text-xs text-cyber-yellow">{t("Its Force is more than twice your Magic.")}</p>}
      {result && <p className="mt-2 text-xs text-cyber-text">{result}</p>}
    </div>
  );
}
