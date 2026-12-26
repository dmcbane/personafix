import { useState } from "react";
import type { LedgerEvent, Sr6Magic } from "../../store/types";
import { Button, Count, FIELD, Text } from "../magic/parts";
import { dramsOf, spendReagents } from "./drams";

/** What drams do that no roll here asks for (p. 153). */
const USES: Record<string, (drams: number) => string> = {
  "Boosted defense": (n) => `protects everyone within ${2 + n} m`,
  "Temporary lodge": (n) => `a lodge of Force ${n} after ${n} hours, until the next sunrise or sunset`,
  "Something else": () => "",
};

export default function Reagents({ magic, busy, apply }: { magic: Sr6Magic; busy: boolean; apply: (events: LedgerEvent[]) => void }) {
  const [use, setUse] = useState(Object.keys(USES)[0]);
  const [drams, setDrams] = useState(1);
  const most = dramsOf(magic);
  return (
    <div className="border-t border-cyber-border pt-3">
      <h3 className="text-cyber-blue font-mono text-xs font-semibold mb-2">Reagents ({most} drams)</h3>
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label="Use of reagents" value={use} onChange={(e) => setUse(e.target.value)} className={FIELD}>
          {Object.keys(USES).map((u) => <option key={u}>{u}</option>)}
        </select>
        <Count label="Drams" value={drams} min={1} max={Math.max(1, most)} onChange={setDrams} />
        <Button label="Use reagents" disabled={busy || drams > most} onClick={() => apply(spendReagents(magic, drams))}>Use them</Button>
        <Text>{[USES[use](drams), "p. 153"].filter(Boolean).join(" · ")}</Text>
      </div>
    </div>
  );
}
