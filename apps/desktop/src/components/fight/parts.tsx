import { t } from "../../lang";

export const card = "bg-cyber-card border border-cyber-border rounded-lg p-4";
export const small = "text-xs font-mono text-cyber-text-dim";

/** Boxes of one monitor. A click fills up to there, or takes the last one away. */
export function Monitor({ of, label, filled, boxes, onChange }: {
  of: string;
  label: string;
  filled: number;
  boxes: number;
  onChange: (filled: number) => void;
}) {
  if (boxes === 0) return null;
  return (
    <div className="flex flex-wrap items-center gap-0.5">
      <span className={`${small} w-28 whitespace-nowrap`}>{label} {filled}/{boxes}</span>
      {Array.from({ length: Math.max(boxes, filled) }, (_, i) => (
        <button
          key={i}
          aria-label={t("{name}: {monitor} box {n}", { name: of, monitor: label, n: i + 1 })}
          onClick={() => onChange(filled === i + 1 ? i : i + 1)}
          className={`w-4 h-4 rounded-sm border text-[10px] leading-none ${
            i < filled ? "bg-cyber-red/20 border-cyber-red text-cyber-red" : "bg-cyber-surface border-cyber-border"
          }`}
        >
          {i < filled ? "✕" : ""}
        </button>
      ))}
    </div>
  );
}

export function Count({ label, value, least = 0, most = 99, onChange }: {
  label: string;
  value: number;
  least?: number;
  most?: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className={`${small} flex flex-col gap-1`}>
      {label}
      <input
        type="number"
        aria-label={label}
        min={least}
        max={most}
        value={value}
        onChange={(e) => onChange(Math.min(most, Math.max(least, Math.trunc(Number(e.target.value)) || 0)))}
        className="w-20 bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text"
      />
    </label>
  );
}
