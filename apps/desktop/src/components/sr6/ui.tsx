import { useCharacterStore } from "../../store/characterStore";
import type { CharacterDraft } from "../../store/types";

/** Changes the draft; it is checked after every change. */
export function change(next: (draft: CharacterDraft) => CharacterDraft) {
  const { draft } = useCharacterStore.getState();
  if (draft) useCharacterStore.setState({ draft: next(draft) });
}

export const field =
  "bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text";
export const button =
  "px-3 py-1 text-xs font-mono border border-cyber-border hover:border-cyber-green text-cyber-text hover:text-cyber-green rounded transition-colors disabled:opacity-30";
export const row =
  "flex flex-wrap items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm";

/** A button that is one of several to choose from. */
export const box = (chosen: boolean) =>
  `px-2 py-1.5 rounded text-xs font-mono border transition-all ${
    chosen
      ? "bg-cyber-green-dim border-cyber-green text-cyber-green font-semibold"
      : "bg-cyber-card border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
  }`;

export function Title({ children }: { children: string }) {
  return <h2 className="text-xl font-semibold mb-4 text-cyber-heading">// {children}</h2>;
}

/** Levels bought in one way, such as "2 points". */
export function Stepper({
  name,
  unit,
  value,
  least = 0,
  canRaise,
  onChange,
}: {
  name: string;
  unit: string;
  value: number;
  least?: number;
  canRaise: boolean;
  onChange: (by: 1 | -1) => void;
}) {
  const small =
    "w-5 h-5 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green disabled:opacity-30 text-xs text-cyber-text";
  return (
    <span className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
      <button
        aria-label={`Lower ${name}: ${unit}`}
        disabled={value <= least}
        onClick={() => onChange(-1)}
        className={small}
      >
        -
      </button>
      <span className="whitespace-nowrap">
        <span className={value > 0 ? "text-cyber-green" : ""}>{value}</span> {unit}
      </span>
      <button
        aria-label={`Raise ${name}: ${unit}`}
        disabled={!canRaise}
        onClick={() => onChange(1)}
        className={small}
      >
        +
      </button>
    </span>
  );
}

export function RemoveButton({ name, onClick }: { name: string; onClick: () => void }) {
  return (
    <button aria-label={`Remove ${name}`} onClick={onClick} className="text-cyber-red hover:text-cyber-red/80">
      X
    </button>
  );
}

export function NotYet({ what }: { what: string }) {
  return (
    <p className="text-sm text-cyber-yellow border border-cyber-yellow/40 rounded p-3">
      {what} not available for SR6 yet.
    </p>
  );
}
