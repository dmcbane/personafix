import { t } from "../lang";
import type { RollResult } from "../dice";

export { rollPool, type RollResult } from "../dice";

export function DieIcon({ value, wild = false }: { value: number; wild?: boolean }) {
  const isHit = value >= 5;
  const isOne = value === 1;
  const color = isHit
    ? "text-cyber-green bg-cyber-green/10 border-cyber-green/50"
    : isOne
      ? "text-cyber-red bg-cyber-red/10 border-cyber-red/50"
      : "text-cyber-text-dim bg-cyber-surface border-cyber-border";
  return (
    <span
      title={wild ? t("Wild die") : undefined}
      className={`inline-flex items-center justify-center w-7 h-7 rounded text-xs font-bold font-mono border ${color} ${wild ? "outline outline-2 outline-offset-1 outline-cyber-yellow mx-0.5" : ""}`}
    >
      {value}
    </span>
  );
}

/** The dice of a roll, with those that sixes brought after them. */
export function Dice({ of: r }: { of: RollResult }) {
  return (
    <div className="flex flex-wrap items-center gap-1">
      {r.dice.map((d, i) => <DieIcon key={i} value={d} wild={!!r.wild && i === 0} />)}
      {r.again && <span className="text-xs text-cyber-text-dim" title={t("Rolled again for sixes")}>↻</span>}
      {r.again?.map((d, i) => <DieIcon key={`again${i}`} value={d} />)}
    </div>
  );
}
