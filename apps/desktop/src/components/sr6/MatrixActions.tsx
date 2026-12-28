import { About } from "../BookText";
import { useState } from "react";
import type { Sr6Action, Sr6Matrix } from "../../store/types";
import { button, pageShown, testShown } from "./ui";
import { anything, k, name, said, t } from "../../lang";

/** The words of the rules for what an action takes and where it can be done. */
const WORDS = [k("Major"), k("Minor"), k("User"), k("Admin"), k("Outsider")];
const wordShown = (word: string) => (WORDS.includes(word) ? t(word) : anything(word));

const ILLEGAL = k("Illegal actions");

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
      notes: [h.less > 0 && t("link {dice}", { dice: `-${h.less}` }), said(h.note), h.edge && t("{cost} Edge", { cost: 1 }), h.hacking && t("Overwatch +1")].filter(Boolean).join(", "),
    })),
  ];
  // A program that was stopped can't be picked any more.
  const on = extras.filter((e) => picked.includes(e.name));
  const pool = a.pool === null ? null : Math.max(0, a.pool + on.reduce((sum, e) => sum + e.dice, 0) - Math.max(0, ...on.map((e) => e.less)) - less);
  const shown = name("", a.name);
  const defense = [a.defense, a.other_defense].filter(Boolean).map((d) => testShown(d!)).join(t(" or "));
  return (
    <div className="border-t border-cyber-border py-1.5" data-action={a.name}>
      <div className={`flex flex-wrap items-center gap-x-3 gap-y-1 ${small}`}>
        <span className="text-sm text-cyber-text">{shown}<About of={{ kinds: "matrix/actions", name: a.name }} /></span>
        <span>{wordShown(a.time)}{a.every && t(", a roll each {every}", { every: anything(a.every) })}</span>
        <span className="flex-1">{a.access.map(wordShown).join("/")}</span>
        {pool !== null && (
          <button disabled={pool === 0} onClick={() => onRoll(pool, `${shown} (${pool})`)} aria-label={t("Roll {name}", { name: shown })} className={button}>
            {t("{dice} dice", { dice: pool })}
          </button>
        )}
        {pool === null && a.test && <span className="text-cyber-yellow">{t("no dice")}</span>}
      </div>
      <div className={`flex flex-wrap gap-x-3 gap-y-1 ${small}`}>
        {a.test && (
          <span>
            {testShown(a.test)}
            {a.less > 0 && ` ${t("- {dice} for the lower attribute", { dice: a.less })}`}
            {a.threshold !== null && ` (${a.threshold})`}
            {defense && ` ${t("against {what}", { what: defense })}`}
          </span>
        )}
        {a.damage !== null && <span>{t("Damage {damage} + net hits", { damage: a.damage })}</span>}
        {a.summary && <span>{said(a.summary)}</span>}
        {a.needs.length > 0 && <span className="text-cyber-yellow">{t("Needs {what}", { what: a.needs.map(anything).join(", ") })}</span>}
        <span>{pageShown(a.page)}</span>
        {pool !== null && extras.map((e) => (
          <label key={e.name} className="flex items-center gap-1 text-cyber-blue">
            <input
              type="checkbox"
              aria-label={t("{name} with {what}", { name: shown, what: name("programs/programs", e.name) })}
              checked={picked.includes(e.name)}
              onChange={() => setPicked((p) => (p.includes(e.name) ? p.filter((n) => n !== e.name) : [...p, e.name]))}
            />
            {name("programs/programs", e.name)} {[e.dice !== 0 && `${e.dice > 0 ? "+" : ""}${e.dice}`, e.notes].filter(Boolean).join(", ")}
          </label>
        ))}
      </div>
    </div>
  );
}

/** Everything that can be done in the Matrix, and what the persona defends with. */
export default function MatrixActions({ matrix, less, resisting = 0, onRoll }: { matrix: Sr6Matrix; less: number; resisting?: number; onRoll: Roll }) {
  const [open, setOpen] = useState<string>("");
  const lists: [string, Sr6Action[]][] = [
    [k("Legal actions"), matrix.actions.filter((a) => a.legal)],
    [ILLEGAL, matrix.actions.filter((a) => !a.legal)],
  ];
  const toggle = (name: string) => setOpen((o) => (o === name ? "" : name));
  const heading = "text-xs font-mono text-cyber-heading hover:text-cyber-green";
  return (
    <div className="space-y-2">
      {less > 0 && <p className="text-xs text-cyber-yellow">{t("Noise, damage, wounds and sustained forms take {less} dice from every test.", { less })}</p>}
      <div className={`flex flex-wrap gap-x-4 gap-y-1 ${small}`}>
        {matrix.defenses.map((d) => {
          // Resisting damage isn't made worse by it.
          const dice = Math.max(0, d.value - (d.against.length > 0 ? less - resisting : 0));
          return (
            <button
              key={d.name}
              disabled={dice === 0}
              title={d.against.length > 0 ? t("Against {what}", { what: d.against.map((a) => name("", a)).join(", ") }) : said(d.note) || undefined}
              onClick={() => onRoll(dice, `${testShown(d.name)} (${dice})`)}
              className="hover:text-cyber-green disabled:opacity-40"
            >
              {testShown(d.name)} <span className="text-cyber-blue font-bold">{dice}</span>
            </button>
          );
        })}
      </div>
      {lists.map(([title, actions]) => actions.length > 0 && (
        <div key={title}>
          <button aria-label={t(title)} aria-expanded={open === title} onClick={() => toggle(title)} className={heading}>
            {open === title ? "▲" : "▼"} {t(title)} ({actions.length})
          </button>
          {open === title && (
            <>
              {title === ILLEGAL && (
                <p className={small}>{t("Each hit of the defender adds 1 to the Overwatch Score, and so does every hacking program you use.")}</p>
              )}
              {actions.map((a) => <Action key={a.name} action={a} less={less} onRoll={onRoll} />)}
            </>
          )}
        </div>
      ))}
    </div>
  );
}
