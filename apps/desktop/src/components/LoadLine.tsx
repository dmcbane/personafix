import type { ComputedCharacter } from "../store/types";

/** SR5: the weight that is carried. What it costs is in the numbers already, but for lost dice. */
export default function LoadLine({ saved }: { saved: ComputedCharacter }) {
  const load = saved.pools.load;
  if (!load) return null;
  return (
    <p className="text-xs font-mono text-cyber-text-dim mt-2">
      Carries <span className={load.carried > load.carry ? "text-cyber-red" : "text-cyber-text"}>{load.carried} kg</span>
      {" of "}{load.carry} kg; can lift {load.lift} kg
      {load.dice > 0 && <span className="text-cyber-red">; {-load.dice} dice from every test</span>}
    </p>
  );
}
