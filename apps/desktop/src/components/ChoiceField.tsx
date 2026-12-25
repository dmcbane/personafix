import { useId } from "react";

/** What can be picked for a quality, power or item that asks. */
export interface Pick {
  options: string[];
  /** Anything else can be written too. */
  open: boolean;
  /** Several picks, written after each other, instead of one of `options`. */
  parts: string[][];
}

export default function ChoiceField({
  pick,
  value,
  onChange,
}: {
  pick: Pick;
  value: string;
  onChange: (value: string) => void;
}) {
  const list = useId();
  const field =
    "bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text w-48";
  if (pick.parts.length > 0) {
    const chosen = value.split(", ");
    const set = (part: number, to: string) =>
      onChange(pick.parts.map((_, i) => (i === part ? to : chosen[i] ?? "")).join(", "));
    return (
      <span className="flex flex-wrap items-center gap-2">
        For which ones?
        {pick.parts.map((options, i) => (
          <select
            key={i}
            aria-label={`Choice ${i + 1}`}
            value={chosen[i] ?? ""}
            onChange={(e) => set(i, e.target.value)}
            className={field.replace("w-48", "max-w-48")}
          >
            <option value="">Choose…</option>
            {options.map((o) => <option key={o} value={o}>{o}</option>)}
          </select>
        ))}
      </span>
    );
  }
  return (
    <label className="flex items-center gap-2">
      For which one?
      {pick.open ? (
        <>
          <input
            type="text"
            list={list}
            value={value}
            onChange={(e) => onChange(e.target.value)}
            placeholder="Your choice…"
            className={field}
          />
          <datalist id={list}>
            {pick.options.map((o) => <option key={o} value={o} />)}
          </datalist>
        </>
      ) : (
        <select value={value} onChange={(e) => onChange(e.target.value)} className={field}>
          <option value="">Choose…</option>
          {pick.options.map((o) => <option key={o} value={o}>{o}</option>)}
        </select>
      )}
    </label>
  );
}

/** Whether a choice that can only come from the list is still to be made. */
export const undecided = (pick: Pick | null | undefined, choice: string) =>
  !!pick && !pick.open && (choice === "" || choice.split(", ").filter(Boolean).length < pick.parts.length);
