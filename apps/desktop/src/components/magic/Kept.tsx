import type { ComputedCharacter, Sustained } from "../../store/types";
import { FORM } from "./owner";
import { Button, FIELD, learnedName, Line } from "./parts";
import { focusName } from "./Bound";
import { name, t } from "../../lang";

/** Whether a spell or complex form stops when nobody keeps it up. */
export const lasts = (duration: string) => /^S(ustained)?$/i.test(duration.trim());

/** The name is kept with what was picked for it. */
function keptName({ name: english, category }: Sustained): string {
  const kinds = category ? "spells/spells" : FORM;
  const whole = name(kinds, english);
  const [, of, choice] = /^(.+) \((.+)\)$/.exec(english) ?? [];
  return choice && whole === english ? learnedName(kinds, of, choice) : whole;
}

/** Spells and complex forms that are kept up, and what that costs. */
export default function Kept({ saved, sustained, penalty, change }: {
  saved: ComputedCharacter;
  sustained: Sustained[];
  penalty: number;
  change: (sustained: Sustained[]) => void;
}) {
  if (sustained.length === 0) return null;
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
          <Line key={i} name={shown} details={n === 0 ? "" : s.category ? t("Force {n}", { n }) : t("level {n}", { n })}>
            {s.category && free.length > 0 && (
              <select aria-label={t("What keeps up {name}", { name: shown })} value={s.focus} onChange={(e) => set(i, e.target.value)} className={FIELD}>
                <option value="">{t("the caster")}</option>
                {free.map((f) => <option key={f.item_id} value={f.item_id}>{t("{name}, Force {force}", { name: focusName(f.name), force: f.force })}</option>)}
              </select>
            )}
            <Button label={t("Drop {name}", { name: shown })} onClick={() => change(sustained.filter((_, n) => n !== i))}>{t("Drop")}</Button>
          </Line>
        );
      })}
    </div>
  );
}
