import { AboutOwned } from "./BookText";
import Why from "./place/Why";
import type { ComputedCharacter, LedgerEvent, MatrixDevice, OwnedItem } from "../store/types";
import { useState, type ReactNode } from "react";
import { Button, Check } from "./magic/parts";
import { initiativeShown } from "../store/helpers";
import { matrixDice } from "../matrix5";
import { name as named, said, t, tIn } from "../lang";

const deviceShown = (device: string) => named(["", "gear/gears", "cyberware/cyberwares"], device);
const programShown = (program: string) => named(["programs/programs", "gear/gears"], program);

/** "Matrix Search (Data)" in SR5, "Hacking + Exploit" in SR4. */
const rolledShown = (action: string) =>
  !action.includes(" + ") ? tIn("matrix", action) : action.split(" + ").map((part) => named(["skills/skills", "programs/programs"], part)).join(" + ");

type Change = Extract<LedgerEvent, { ItemChanged: unknown }>["ItemChanged"]["change"];

const FIELD = "bg-cyber-card border border-cyber-border rounded px-2 py-0.5 text-xs text-cyber-text";

function find(items: OwnedItem[], id: string): OwnedItem | undefined {
  for (const item of items) {
    const found = item.id === id ? item : find(item.children, id);
    if (found) return found;
  }
}

type OneProgram = MatrixDevice["programs"][number];

/** SR4: programs that nobody updates get worse (Unwired p. 109). */
function Pirated({ programs, busy, change }: { programs: OneProgram[]; busy: boolean; change: (program: OneProgram, pirated: boolean) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <div>
      <button onClick={() => setOpen(!open)} className="hover:text-cyber-text">{open ? "▲" : "▼"} {t("Pirated programs")}</button>
      {open && (
        <div className="space-y-1 mt-1">
          <p>{t("Pirated copies lose a point of their rating every month if they are for hacking, and every other month if not, until they are patched (Unwired p. 109). The calendar counts.")}</p>
          {programs.map((p) => {
            const name = programShown(p.name);
            return (
              <div key={p.item_id} className="flex flex-wrap gap-3 items-center">
                <Check label={t("{name} is pirated", { name })} checked={p.pirated} disabled={busy} onChange={(on) => change(p, on)}>{name}</Check>
                <span>{p.lost > 0 ? t("rating {left} of {rating}", { left: p.rating - p.lost, rating: p.rating }) : t("rating {n}", { n: p.rating })}</span>
                {p.lost > 0 && <Button label={t("Patch {name}", { name })} disabled={busy} onClick={() => change(p, true)}>{t("Patch")}</Button>}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

/** The device in use, and what can be done in the Matrix with it. */
export default function MatrixCard({
  saved,
  wounds = 0,
  lucky = false,
  busy,
  apply,
  onRoll,
  damage,
  onDamage,
  noise = 0,
  defending = 0,
  children,
}: {
  saved: ComputedCharacter;
  /** Dice lost to wounds, as a negative number. */
  wounds?: number;
  /** Edge goes into the next roll, so no dice are no reason not to try. */
  lucky?: boolean;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string) => void;
  /** Boxes of Matrix damage by device. */
  damage?: Record<string, number>;
  /** Marks damage. Without it, only the number of boxes is shown. */
  onDamage?: (id: string, boxes: number) => void;
  /** SR5: what is left of noise. */
  noise?: number;
  /** SR5: dice added to defenses for this turn. */
  defending?: number;
  /** What is going on in the Matrix now. */
  children?: ReactNode;
}) {
  const { matrix, base } = saved;
  const sr4 = base.edition === "SR4";
  const device = matrix.devices.find((d) => d.active);
  const changed = (id: string, name: string, change: Change): LedgerEvent => ({
    ItemChanged: { item_id: id, item_name: name, change, nuyen: 0, karma: 0 },
  });
  const set = (d: MatrixDevice, change: Change) => apply([changed(d.item_id, d.name, change)]);
  const use = (id: string) => {
    const events = matrix.devices
      .filter((d) => d.item_id === id || d.active)
      .map((d) => changed(d.item_id, d.name, { active: d.item_id === id }));
    if (events.length > 0) apply(events);
  };
  const swap = (d: MatrixDevice, a: number, b: number) => {
    const own = find(base.items, d.item_id)?.array ?? [];
    const array = own.length === 4 ? [...own] : [0, 1, 2, 3];
    [array[a], array[b]] = [array[b], array[a]];
    set(d, { array });
  };
  const filled = device ? damage?.[device.item_id] ?? 0 : 0;

  return (
    <div className="space-y-2 text-xs font-mono text-cyber-text-dim">
      <label className="flex items-center gap-2">
        {t("Using")}
        <select
          aria-label={t("Matrix device in use")}
          value={device?.item_id ?? ""}
          disabled={busy}
          onChange={(e) => use(e.target.value)}
          className={FIELD}
        >
          {(!device || saved.resonance.persona) && (
            <option value="">{saved.resonance.persona ? t("Living persona") : t("No device")}</option>
          )}
          {matrix.devices.map((d) => (
            <option key={d.item_id} value={d.item_id}>{deviceShown(d.name)}</option>
          ))}
        </select>
      </label>
      {device && (
        <>
          <div className="flex flex-wrap gap-x-4 gap-y-1 items-center">
            {device.attributes.map((a, i) => (
              <span key={a.name} className="flex items-center gap-1">
                <span>
                  {t(a.name)} <span className="text-cyber-blue font-bold">{a.value}</span>
                </span>
                {device.can_swap && (
                  <select
                    aria-label={t("Swap {name}", { name: t(a.name) })}
                    value=""
                    disabled={busy}
                    onChange={(e) => swap(device, i, Number(e.target.value))}
                    className={`${FIELD} w-28`}
                  >
                    <option value="">{t("swap")}</option>
                    {device.attributes.map((b, j) => j !== i && <option key={b.name} value={j}>{t("with {name}", { name: t(b.name) })}</option>)}
                  </select>
                )}
              </span>
            ))}
            {device.device_rating > 0 && (
              <span>
                {t("Device rating")} <span className="text-cyber-blue font-bold">{device.device_rating}</span>
              </span>
            )}
            {device.overclocked !== null && (
              <label className="flex items-center gap-1">
                {t("Overclocked")}
                <select
                  value={device.overclocked}
                  disabled={busy}
                  onChange={(e) => set(device, { overclocked: e.target.value })}
                  className={FIELD}
                >
                  <option value="">{t("Nothing")}</option>
                  {device.attributes.map((a) => (
                    <option key={a.name} value={a.name}>{t(a.name)}</option>
                  ))}
                </select>
              </label>
            )}
          </div>
          {onDamage ? (
            <div className="flex flex-wrap items-center gap-1">
              <span className="mr-1">{t("Matrix damage")}</span>
              {Array.from({ length: device.boxes }).map((_, i) => (
                <button
                  key={i}
                  onClick={() => onDamage(device.item_id, filled === i + 1 ? i : i + 1)}
                  aria-label={t("{name}: Matrix damage box {n}", { name: deviceShown(device.name), n: i + 1 })}
                  className={`w-5 h-5 border rounded ${
                    i < filled ? "bg-cyber-red/20 border-cyber-red text-cyber-red" : "border-cyber-border"
                  }`}
                >
                  {i < filled ? "✕" : "○"}
                </button>
              ))}
              <span className="ml-1">
                {filled}/{device.boxes}
                {filled >= device.boxes && ` ${t("destroyed")}`}
              </span>
            </div>
          ) : (
            <p>{t("Matrix damage boxes {n}", { n: device.boxes })}</p>
          )}
          {device.programs.length > 0 && (
            <div className="flex flex-wrap gap-x-4 gap-y-1">
              <span>
                {sr4
                  ? t("Running {n}, slower from {from}", { n: device.running.length, from: device.program_limit + 1 })
                  : t("Running {n}/{most}", { n: device.running.length, most: device.program_limit })}
              </span>
              {device.programs.map((p) => (
                <span key={p.item_id} className="flex items-center">
                <label className="flex items-center gap-1 text-cyber-text">
                  <input
                    type="checkbox"
                    aria-label={t("Run {name}", { name: programShown(p.name) })}
                    checked={p.running}
                    disabled={busy}
                    onChange={(e) => apply([changed(p.item_id, p.name, { equipped: e.target.checked })])}
                  />
                  {programShown(p.name)}
                </label>
                <AboutOwned id={p.item_id} />
                </span>
              ))}
            </div>
          )}
          {sr4 && device.programs.length > 0 && <Pirated programs={device.programs} busy={busy} change={(p, pirated) => apply([changed(p.item_id, p.name, { pirated })])} />}
          {!sr4 && device.running.length > device.program_limit && (
            <p className="text-cyber-yellow">{t("More programs are running than {name} can run.", { name: deviceShown(device.name) })}</p>
          )}
        </>
      )}
      {children}
      <div className="flex flex-wrap gap-x-4">
        {matrix.initiative.map((m) => (
          <span key={m.mode}>
            {t("{mode} initiative", { mode: t(m.mode) })}{" "}
            <span className="text-cyber-blue font-bold">{initiativeShown(base.edition, m.score, m.dice)}</span>
          </span>
        ))}
      </div>
      <Why test="matrix" />
      <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6">
        {matrix.pools.map((p) => {
          const dice = Math.max(lucky ? -Infinity : 0, matrixDice(p, { wounds, noise, defending }));
          const name = rolledShown(p.name);
          return (
            <div key={p.name} className="flex items-center gap-2">
              <span className="flex-1 text-cyber-text">{name}</span>
              {p.limit_name && <span>[{t(p.limit_name)} {p.limit}]</span>}
              <button
                disabled={dice === 0 && !lucky}
                onClick={() => onRoll(dice, `${name} (${dice})`)}
                aria-label={t("Roll {name}", { name })}
                className="text-cyber-green font-bold hover:underline disabled:opacity-50"
              >
                {t("{dice} dice", { dice })}
              </button>
            </div>
          );
        })}
      </div>
      {matrix.notes.map((n) => <p key={n.english} className="text-cyber-yellow">{said(n)}</p>)}
      {matrix.problems.map((p) => (
        <p key={p.english} className="text-cyber-yellow">{t("Not worked out: {problem}", { problem: said(p) })}</p>
      ))}
    </div>
  );
}
