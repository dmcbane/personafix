import { useState } from "react";
import type { ComputedCharacter, LedgerEvent, Quickened, Sustained } from "../../store/types";
import { FORM } from "./owner";
import { Button, FIELD, learnedName, Line } from "./parts";
import { focusName } from "./Bound";
import { name, t } from "../../lang";

/** Whether a spell or complex form stops when nobody keeps it up. */
export const lasts = (duration: string) => /^S(ustained)?$/i.test(duration.trim());

/** The name is kept with what was picked for it. */
function keptName({ name: english, category }: Sustained | Quickened): string {
  const kinds = category ? "spells/spells" : FORM;
  const whole = name(kinds, english);
  const [, of, choice] = /^(.+) \((.+)\)$/.exec(english) ?? [];
  return choice && whole === english ? learnedName(kinds, of, choice) : whole;
}

/** Spells and complex forms that are kept up, and what that costs. */
export default function Kept({ saved, sustained, penalty, change, busy, apply }: {
  saved: ComputedCharacter;
  sustained: Sustained[];
  penalty: number;
  change: (sustained: Sustained[]) => void;
  busy: boolean;
  /** Whether it was written down. */
  apply: (events: LedgerEvent[]) => Promise<boolean>;
}) {
  const quickened = saved.base.purchases?.quickened ?? [];
  if (sustained.length === 0 && quickened.length === 0) return null;
  const quicken = async (at: number, karma: number) => {
    const { name, category, force = 0 } = sustained[at];
    const spell = { id: crypto.randomUUID(), name, category, force, karma };
    if (await apply([{ Quickening: { step: { Quickened: { spell } } } }])) change(sustained.filter((_, n) => n !== at));
  };
  const foci = saved.magic.foci.filter((f) => f.bonded && f.name.includes("Sustaining"));
  const set = (at: number, focus: string) => change(sustained.map((s, i) => (i === at ? { ...s, focus } : s)));
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4">
      <h2 className="text-sm font-semibold text-cyber-heading font-mono mb-3">
        // {t("Kept up")}
        {penalty < 0 && <span className="ml-3 text-xs text-cyber-red">{t("{n} dice from every test", { n: penalty })}</span>}
      </h2>
      {sustained.map((s, i) => {
        const free = foci.filter((f) => f.force >= (s.force ?? 0) && !sustained.some((o, n) => n !== i && o.focus === f.item_id));
        const shown = keptName(s);
        const n = s.force ?? 0;
        return (
          <Line key={i} about={s.category ? { kinds: "spells/spells", name: s.name } : undefined} name={shown} details={n === 0 ? "" : s.category ? t("Force {n}", { n }) : t("level {n}", { n })}>
            {s.category && (
              <select aria-label={t("What keeps up {name}", { name: shown })} value={s.focus} onChange={(e) => set(i, e.target.value)} className={FIELD}>
                <option value="">{t("the caster")}</option>
                <option value="other">{t("something else")}</option>
                {free.map((f) => <option key={f.item_id} value={f.item_id}>{t("{name}, Force {force}", { name: focusName(f.name), force: f.force })}</option>)}
              </select>
            )}
            {s.category && <Quicken name={shown} range={saved.magic.quickening?.[n - 1]} left={saved.total_karma_earned - saved.total_karma_spent} busy={busy} onQuicken={(karma) => void quicken(i, karma)} />}
            <Button label={t("Drop {name}", { name: shown })} onClick={() => change(sustained.filter((_, n) => n !== i))}>{t("Drop")}</Button>
          </Line>
        );
      })}
      {quickened.map((q) => {
        const shown = keptName(q);
        return (
          <Line key={q.id} about={{ kinds: "spells/spells", name: q.name }} name={shown} details={t("quickened, Force {n}, {dice} dice against dispelling", { n: q.force, dice: q.force + saved.magic.magician + q.karma })}>
            <Button label={t("End {name}", { name: shown })} disabled={busy} onClick={() => void apply([{ Quickening: { step: { Ended: { id: q.id, name: q.name } } } }])}>{t("It ended")}</Button>
          </Line>
        );
      })}
    </div>
  );
}

/** Karma for a spell that then sustains itself: SR4A p. 198, SR5 core p. 326. */
function Quicken({ name: shown, range, left, busy, onQuicken }: { name: string; range?: [number, number]; left: number; busy: boolean; onQuicken: (karma: number) => void }) {
  const [least, most] = range ?? [0, 0];
  const [wanted, setWanted] = useState(least);
  if (!range) return null;
  const karma = Math.min(most, Math.max(least, wanted));
  return (
    <span className="flex items-center gap-1">
      <input type="number" aria-label={t("Karma for {name}", { name: shown })} min={least} max={most} value={karma} onChange={(e) => setWanted(Math.round(Number(e.target.value)))} className={`${FIELD} w-14`} />
      <Button label={t("Quicken {name}", { name: shown })} disabled={busy || karma > left} onClick={() => onQuicken(karma)}>{t("Quicken ({karma} karma)", { karma })}</Button>
    </span>
  );
}
