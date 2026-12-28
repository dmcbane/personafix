import { useState } from "react";
import type { ComputedCharacter, LedgerEvent, Sr5MatrixState } from "../store/types";
import { CONVERGENCE, mark, marked, noiseLeft, rebooted } from "../matrix5";
import { anything, t } from "../lang";
import { Button, Text } from "./magic/parts";
import { pageShown } from "./sr6/ui";
import { useScene } from "../store/scene";

const FIELD = "bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-xs text-cyber-text";

interface Online {
  saved: ComputedCharacter;
  change: (state: Sr5MatrixState) => void;
  /** Rolls that many dice, adds them up and returns the sum. */
  sum: (dice: number, label: string) => number;
}

/** Noise, the Overwatch Score and marks (SR5 core p. 230-232 and 236). */
export default function Matrix5({ saved, change, sum }: Online) {
  const [target, setTarget] = useState("");
  const state = saved.condition.sr5_matrix;
  const sources = saved.matrix.noise_reduction;
  const { noise: around } = useScene();
  const reduction = sources.reduce((all, n) => all + n.value, 0);
  const later = (part: Partial<Sr5MatrixState>) => change({ ...state, ...part });
  const score = (n: number) => later({ overwatch: Math.max(0, state.overwatch + n) });
  const add = () => {
    later({ marks: mark(state.marks, target) });
    setTarget("");
  };
  const some = (name: string, label: string, n: number, set: (n: number) => void) => (
    <span className="flex items-center gap-1">
      {label} <span className="text-cyber-text font-bold">{n}/3</span>
      <Button label={t("{name}: one mark less ({label})", { name, label })} disabled={n < 1} onClick={() => set(n - 1)}>−</Button>
      <Button label={t("{name}: one mark more ({label})", { name, label })} disabled={n > 2} onClick={() => set(n + 1)}>+</Button>
    </span>
  );
  return (
    <div className="space-y-2" data-online>
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex items-center gap-2">
          {t("Noise")}
          <input
            type="number"
            min={0}
            max={99}
            value={state.noise}
            onChange={(e) => later({ noise: Math.min(99, Math.max(0, Math.round(Number(e.target.value)))) })}
            className={`${FIELD} w-16`}
          />
        </label>
        {around > 0 && <span className="text-cyber-yellow">+ {around} ({t("Surroundings")})</span>}
        {reduction > 0 && (
          <span>
            − {reduction} = {noiseLeft(state.noise + around, reduction)} ({sources.map((n) => `${anything(n.source)} ${n.value}`).join(", ")})
          </span>
        )}
        <Text>{t("takes dice from actions, not from defenses; nothing when connected by cable")} ({pageShown(231)})</Text>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {t("Overwatch Score")}
        <span data-overwatch className={state.overwatch >= CONVERGENCE ? "text-cyber-red font-bold" : "text-cyber-text font-bold"}>
          {state.overwatch}/{CONVERGENCE}
        </span>
        {[-1, 1, 3].map((by) => (
          <Button key={by} label={t("Overwatch Score {by}", { by: `${by > 0 ? "+" : ""}${by}` })} onClick={() => score(by)}>{by > 0 && "+"}{by}</Button>
        ))}
        <Button onClick={() => score(sum(2, t("Overwatch Score")))}>{t("15 minutes: +2D6")}</Button>
        <Button onClick={() => change(rebooted(state))}>{t("Reboot")}</Button>
        <Text>{t("the hits against your illegal actions")} ({pageShown(231)})</Text>
      </div>
      {state.overwatch >= CONVERGENCE && (
        <p className="text-cyber-red">{t("Convergence: resist 12 boxes of Matrix damage; the device reboots, you are thrown out and your place is reported.")}</p>
      )}
      {state.marks.map((m) => (
        <div key={m.name} className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <span className="text-cyber-text">{m.name}</span>
          {some(m.name, t("Your marks"), m.own, (own) => later({ marks: marked(state.marks, m.name, { own }) }))}
          {some(m.name, t("Marks on you"), m.theirs, (theirs) => later({ marks: marked(state.marks, m.name, { theirs }) }))}
        </div>
      ))}
      <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); add(); }}>
        <input
          aria-label={t("What is marked")}
          placeholder={t("What is marked")}
          value={target}
          onChange={(e) => setTarget(e.target.value)}
          className={`${FIELD} w-48`}
        />
        <Button disabled={!target.trim()} onClick={add}>{t("Add a mark")}</Button>
      </form>
    </div>
  );
}

interface Set {
  saved: ComputedCharacter;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
}

/** Dice of drones follow from it, so the sheet has to be worked out anew. */
const settle = ({ saved, apply }: Set, part: Partial<Sr5MatrixState>) =>
  apply([{ ConditionChanged: { now: { ...saved.condition, sr5_matrix: { ...saved.condition.sr5_matrix, ...part } } } }]);

/** How consoles divide their rating between Sharing and Noise Reduction (SR5 core p. 267). */
export function Consoles(p: Set) {
  const { sharing } = p.saved.condition.sr5_matrix;
  return p.saved.matrix.consoles.map((c) => (
    <label key={c.item_id} className="flex flex-wrap items-center gap-2 text-xs font-mono text-cyber-text-dim">
      <span className="text-cyber-text">{anything(c.name)}</span>
      {t("Sharing")}
      <select
        aria-label={t("Sharing of {name}", { name: anything(c.name) })}
        value={c.sharing}
        disabled={p.busy}
        onChange={(e) => settle(p, { sharing: { ...sharing, [c.item_id]: Number(e.target.value) } })}
        className={FIELD}
      >
        {Array.from({ length: c.rating + 1 }, (_, n) => <option key={n} value={n}>{n}</option>)}
      </select>
      {t("Noise reduction")} {c.noise_reduction} · {t("{n} autosofts, {drones} of {most} drones", { n: c.running, drones: c.drones, most: c.most_drones })}
    </label>
  ));
}

/** The console that a drone is slaved to, and uses the autosofts of. */
export function Slaving({ vehicle, name, ...p }: Set & { vehicle: { item_id: string; console: string }; name: string }) {
  const { consoles } = p.saved.matrix;
  if (consoles.length === 0) return null;
  const { slaved } = p.saved.condition.sr5_matrix;
  return (
    <label className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
      {t("Slaved to")}
      <select
        aria-label={t("Console of {name}", { name })}
        value={vehicle.console}
        disabled={p.busy}
        onChange={(e) => settle(p, { slaved: { ...slaved, [vehicle.item_id]: e.target.value } })}
        className={FIELD}
      >
        <option value="">{t("nothing")}</option>
        {consoles.map((c) => <option key={c.item_id} value={c.item_id}>{anything(c.name)}</option>)}
      </select>
    </label>
  );
}
