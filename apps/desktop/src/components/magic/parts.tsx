import { About, type Entry } from "../BookText";
import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { anything, finds, name as named, sorted, t } from "../../lang";
import { fmtErr } from "../../utils";

export const FIELD = "bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text";

export function Block({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  return (
    <section className="mb-6">
      <div className="flex items-baseline gap-4 mb-2">
        <h3 className="text-cyber-blue font-mono text-sm font-semibold">{title}</h3>
        {note && <span className="text-xs font-mono text-cyber-text-dim">{note}</span>}
      </div>
      {children}
    </section>
  );
}

/** `about`: what it is in the game data. */
export function Line({ name, details, about, children }: { name: string; details?: string; about?: Entry; children?: ReactNode }) {
  return (
    <div className="flex items-center gap-3 flex-wrap bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm mb-1">
      <div className="flex-1 min-w-40">
        <span className="text-cyber-text">{name}</span>
        <About of={about} />
        {details && <span className="text-cyber-text-dim font-mono text-xs ml-2">{details}</span>}
      </div>
      {children}
    </div>
  );
}

export const Value = ({ children }: { children: ReactNode }) => (
  <span className="font-mono text-xs text-cyber-blue shrink-0">{children}</span>
);

export function Button(props: { onClick: () => void; disabled?: boolean; label?: string; children: ReactNode }) {
  return (
    <button
      onClick={props.onClick}
      disabled={props.disabled}
      aria-label={props.label}
      className="px-3 py-1 text-xs font-mono rounded border border-cyber-green-dim text-cyber-green hover:border-cyber-green disabled:opacity-40 transition-colors"
    >
      {props.children}
    </button>
  );
}

export function Remove({ name, onClick, disabled }: { name: string; onClick: () => void; disabled: boolean }) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      aria-label={t("Remove {name}", { name })}
      className="text-cyber-red hover:text-cyber-red/80 transition-colors"
    >
      X
    </button>
  );
}

export function Check(props: { label?: string; checked: boolean; onChange: (on: boolean) => void; disabled?: boolean; children: ReactNode }) {
  return (
    <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
      <input
        type="checkbox"
        aria-label={props.label}
        checked={props.checked}
        disabled={props.disabled}
        onChange={(e) => props.onChange(e.target.checked)}
      />
      {props.children}
    </label>
  );
}

export function Stepper(props: { name: string; value: number; min: number; max: number; disabled?: boolean; onChange: (n: number) => void }) {
  const { name, value, min, max, disabled, onChange } = props;
  const button =
    "w-6 h-6 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-xs text-cyber-text";
  return (
    <span className="flex items-center gap-1.5 shrink-0">
      <button className={button} aria-label={t("Lower {name}", { name })} disabled={disabled || value <= min} onClick={() => onChange(value - 1)}>
        -
      </button>
      <span className="font-mono w-4 text-center text-cyber-heading">{value}</span>
      <button className={button} aria-label={t("Raise {name}", { name })} disabled={disabled || value >= max} onClick={() => onChange(value + 1)}>
        +
      </button>
    </span>
  );
}

export const Text = ({ children }: { children: ReactNode }) => <span className="text-xs font-mono text-cyber-text-dim">{children}</span>;

export function Count({ label, value, min = 0, max, onChange }: { label: string; value: number; min?: number; max: number; onChange: (n: number) => void }) {
  return (
    <label className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
      {label}
      <Stepper name={label} value={value} min={min} max={max} onChange={onChange} />
    </label>
  );
}

export interface Option {
  /** What tells it from others of that name. */
  value?: string;
  name: string;
  /** Its entry in the game data, if its name here isn't enough. */
  entry?: Omit<Entry, "kinds">;
  /** Its name in the player's language, from `name(…)`. */
  shown?: string;
  details: string;
  /** Why it can't be taken. Empty or left out: it can. */
  blocked?: string;
}

const shownName = (o: Option) => o.shown ?? o.name;

/** A search field and a list to choose from. `what`: in the player's language. `kinds`: what they are in
 * the game data. */
export function Finder(props: { what: string; kinds?: string | string[]; options: Option[]; value: string; onChange: (name: string) => void; children?: ReactNode }) {
  const { what, kinds, options, value, onChange } = props;
  const chosen = options.find((o) => (o.value ?? o.name) === value);
  const [search, setSearch] = useState("");
  const shown = sorted(options.filter((o) => finds(search, o.name, shownName(o))), shownName);
  return (
    <div className="flex gap-2 mb-3 flex-wrap">
      <input
        type="text"
        value={search}
        onChange={(e) => {
          setSearch(e.target.value);
          onChange("");
        }}
        placeholder={t("Search {what}…", { what })}
        className={`${FIELD} w-60`}
      />
      <select aria-label={what} value={value} onChange={(e) => onChange(e.target.value)} className={`${FIELD} flex-1 min-w-48`}>
        <option value="">{t("Choose from {n}…", { n: shown.length })}</option>
        {shown.map((o) => (
          <option key={o.value ?? o.name} value={o.value ?? o.name} disabled={!!o.blocked}>
            {o.details ? `${shownName(o)} (${o.details})` : shownName(o)}
            {o.blocked ? ` — ${o.blocked}` : ""}
          </option>
        ))}
      </select>
      {kinds && chosen && <span className="self-center"><About of={{ kinds, ...(chosen.entry ?? { name: chosen.name }) }} /></span>}
      {props.children}
    </div>
  );
}

/** The answer to a command, asked for again when `args` change. null: nothing to ask. */
export function useAnswer<T>(command: string, args: Record<string, unknown> | null) {
  const [answer, setAnswer] = useState<T | null>(null);
  const [error, setError] = useState("");
  const key = JSON.stringify(args);
  useEffect(() => {
    setAnswer(null);
    setError("");
    if (key === "null") return;
    let current = true;
    invoke<T>(command, JSON.parse(key))
      .then((a) => current && setAnswer(a))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [command, key]);
  return { answer, error };
}

export const Problem = ({ text }: { text: string }) =>
  text ? <p className="text-cyber-red text-xs font-mono mb-3">{text}</p> : null;

/** Names of everything of a kind in the game data. */
export function useNames(edition: string, kind: string) {
  const { answer, error } = useAnswer<{ name: string }[]>("list_items", { edition, kind });
  const names = [...new Set((answer ?? []).map((a) => a.name))];
  return { options: names.map((name) => ({ name, shown: named(kind, name), details: "" })), error };
}

/** What was learned, with what was picked for it. In the player's language, as everything here. */
export const learnedName = (kind: string | string[], english: string, choice?: string) =>
  choice ? `${named(kind, english)} (${anything(choice)})` : named(kind, english);

/** Whether something can be paid for; a draft's karma is checked elsewhere. */
export const canPay = (karma: number | null, cost: number) => karma === null || cost <= karma;
export const forKarma = (karma: number | null, cost: number) => (karma === null || cost === 0 ? "" : ` (${t("{cost} karma", { cost })})`);
