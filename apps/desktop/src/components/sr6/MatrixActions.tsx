import { useState } from "react";
import type { Sr6Action, Sr6Matrix } from "../../store/types";
import { button } from "./ui";

type Roll = (pool: number, label: string) => void;

const small = "text-xs font-mono text-cyber-text-dim";

function Action({ action: a, less, onRoll }: { action: Sr6Action; less: number; onRoll: Roll }) {
  const [picked, setPicked] = useState<string[]>([]);
  const extras = [
    ...a.specializations.map((s) => ({ name: s.name, dice: s.bonus, less: 0, notes: "" })),
    ...a.helps.map((h) => ({
      name: h.name,
      dice: h.dice,
      less: h.less,
      notes: [h.less > 0 && `link -${h.less}`, h.note, h.edge && "1 Edge", h.hacking && "Overwatch +1"].filter(Boolean).join(", "),
    })),
  ];
  // A program that was stopped can't be picked any more.
  const on = extras.filter((e) => picked.includes(e.name));
  const pool = a.pool === null ? null : Math.max(0, a.pool + on.reduce((sum, e) => sum + e.dice, 0) - Math.max(0, ...on.map((e) => e.less)) - less);
  const defense = [a.defense, a.other_defense].filter(Boolean).join(" or ");
  return (
    <div className="border-t border-cyber-border py-1.5" data-action={a.name}>
      <div className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${small}`}>
        <span className="text-sm text-cyber-text">{a.name}</span>
        <span>{a.time}{a.every && `, a roll each ${a.every}`}</span>
        <span className="flex-1">{a.access.join("/")}</span>
        {pool !== null && (
          <button disabled={pool === 0} onClick={() => onRoll(pool, `${a.name} (${pool})`)} aria-label={`Roll ${a.name}`} className={button}>
            {pool} dice
          </button>
        )}
        {pool === null && a.test && <span className="text-cyber-yellow">no dice</span>}
      </div>
      <div className={`flex flex-wrap gap-x-3 gap-y-1 ${small}`}>
        {a.test && (
          <span>
            {a.test}
            {a.less > 0 && ` - ${a.less} for the lower attribute`}
            {a.threshold !== null && ` (${a.threshold})`}
            {defense && ` against ${defense}`}
          </span>
        )}
        {a.damage !== null && <span>Damage {a.damage} + net hits</span>}
        {a.summary && <span>{a.summary}</span>}
        {a.needs.length > 0 && <span className="text-cyber-yellow">Needs {a.needs.join(", ")}</span>}
        <span>p. {a.page}</span>
        {pool !== null && extras.map((e) => (
          <label key={e.name} className="flex items-center gap-1 text-cyber-blue">
            <input
              type="checkbox"
              aria-label={`${a.name} with ${e.name}`}
              checked={picked.includes(e.name)}
              onChange={() => setPicked((p) => (p.includes(e.name) ? p.filter((n) => n !== e.name) : [...p, e.name]))}
            />
            {e.name} {[e.dice !== 0 && `${e.dice > 0 ? "+" : ""}${e.dice}`, e.notes].filter(Boolean).join(", ")}
          </label>
        ))}
      </div>
    </div>
  );
}

/** Everything that can be done in the Matrix, and what the persona defends with. */
export default function MatrixActions({ matrix, less, onRoll }: { matrix: Sr6Matrix; less: number; onRoll: Roll }) {
  const [open, setOpen] = useState<string>("");
  const lists: [string, Sr6Action[]][] = [
    ["Legal actions", matrix.actions.filter((a) => a.legal)],
    ["Illegal actions", matrix.actions.filter((a) => !a.legal)],
  ];
  const toggle = (name: string) => setOpen((o) => (o === name ? "" : name));
  const heading = "text-xs font-mono text-cyber-heading hover:text-cyber-green";
  return (
    <div className="space-y-2">
      {less > 0 && <p className="text-xs text-cyber-yellow">Noise, damage, wounds and sustained forms take {less} dice from every test.</p>}
      <div className={`flex flex-wrap gap-x-4 gap-y-1 ${small}`}>
        {matrix.defenses.map((d) => {
          // Resisting damage isn't made worse by it.
          const dice = Math.max(0, d.value - (d.against.length > 0 ? less : 0));
          return (
            <button
              key={d.name}
              disabled={dice === 0}
              title={d.against.length > 0 ? `Against ${d.against.join(", ")}` : d.note || undefined}
              onClick={() => onRoll(dice, `${d.name} (${dice})`)}
              className="hover:text-cyber-green disabled:opacity-40"
            >
              {d.name} <span className="text-cyber-blue font-bold">{dice}</span>
            </button>
          );
        })}
      </div>
      {lists.map(([name, actions]) => actions.length > 0 && (
        <div key={name}>
          <button aria-label={name} aria-expanded={open === name} onClick={() => toggle(name)} className={heading}>
            {open === name ? "▲" : "▼"} {name} ({actions.length})
          </button>
          {open === name && (
            <>
              {name === "Illegal actions" && (
                <p className={small}>Each hit of the defender adds 1 to the Overwatch Score, and so does every hacking program you use.</p>
              )}
              {actions.map((a) => <Action key={a.name} action={a} less={less} onRoll={onRoll} />)}
            </>
          )}
        </div>
      ))}
    </div>
  );
}
