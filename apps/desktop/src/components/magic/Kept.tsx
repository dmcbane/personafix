import type { ComputedCharacter, Sustained } from "../../store/types";
import { Button, FIELD, Line } from "./parts";

/** Whether a spell or complex form stops when nobody keeps it up. */
export const lasts = (duration: string) => /^S(ustained)?$/i.test(duration.trim());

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
        // Kept up
        {penalty < 0 && <span className="ml-3 text-xs text-cyber-red">{penalty} dice from every test</span>}
      </h2>
      {sustained.map((s, i) => {
        const free = foci.filter((f) => f.force >= (s.force ?? 0) && !sustained.some((o, n) => n !== i && o.focus === f.item_id));
        return (
          <Line key={i} name={s.name} details={s.force ? `${s.category ? "Force" : "level"} ${s.force}` : ""}>
            {s.category && free.length > 0 && (
              <select aria-label={`What keeps up ${s.name}`} value={s.focus} onChange={(e) => set(i, e.target.value)} className={FIELD}>
                <option value="">the caster</option>
                {free.map((f) => <option key={f.item_id} value={f.item_id}>{f.name}, Force {f.force}</option>)}
              </select>
            )}
            <Button label={`Drop ${s.name}`} onClick={() => change(sustained.filter((_, n) => n !== i))}>Drop</Button>
          </Line>
        );
      })}
    </div>
  );
}
