import type { ComputedCharacter, LedgerEvent } from "../../store/types";
import { button } from "./ui";

/** What qualities do that only the player can see to, and the Essence of the Infected. */
export default function ArtsCard({ saved, busy, apply }: {
  saved: ComputedCharacter;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
}) {
  const arts = saved.sr6?.arts;
  if (!arts || (arts.notes.length === 0 && !arts.infected)) return null;
  const store = arts.infected?.essence;
  const drain = (by: number, reason: string) =>
    store && apply([{ EssenceDrained: { now: Math.min(store[1], Math.max(0, store[0] + by)), reason } }]);
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 text-sm">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">// Qualities in Play</h2>
      {store && arts.infected && (
        <div className="flex flex-wrap items-center gap-3 mb-3">
          <span className="text-cyber-text">
            Essence: <span className="font-mono text-cyber-green">{(store[0] / 100).toFixed(2)}</span> of {store[1] / 100}
          </span>
          <button disabled={busy || store[0] >= store[1]} onClick={() => drain(100, "Drained")} className={button}>Drain a point</button>
          <button disabled={busy || store[0] <= 0} onClick={() => drain(-100, "Lost over time")} className={button}>Lose a point</button>
          <span className="text-xs text-cyber-text-dim">
            A point goes every {arts.infected.months === 1 ? "month" : `${arts.infected.months} months`}.
          </span>
        </div>
      )}
      {arts.notes.map((n, i) => (
        <details key={i} className="mb-1">
          <summary className="cursor-pointer text-cyber-text">
            {n.name} <span className="text-xs text-cyber-text-dim">{n.place}</span>
          </summary>
          <ul className="ml-4 mt-1 list-disc text-xs text-cyber-text-dim">
            {n.lines.map((line) => <li key={line}>{line}</li>)}
          </ul>
        </details>
      ))}
    </div>
  );
}
