import type { ComputedCharacter } from "../store/types";
import { decimal, rich, t } from "../lang";

/** SR5: the weight that is carried. What it costs is in the numbers already, but for lost dice. */
export default function LoadLine({ saved }: { saved: ComputedCharacter }) {
  const load = saved.pools.load;
  if (!load) return null;
  return (
    <p className="text-xs font-mono text-cyber-text-dim mt-2">
      {rich("Carries {carried} of {carry} kg; can lift {lift} kg", {
        carried: <span className={load.carried > load.carry ? "text-cyber-red" : "text-cyber-text"}>{t("{carried} kg", { carried: decimal(load.carried) })}</span>,
        carry: decimal(load.carry),
        lift: decimal(load.lift),
      })}
      {load.dice > 0 && <span className="text-cyber-red">; {t("{dice} dice from every test", { dice: -load.dice })}</span>}
    </p>
  );
}
