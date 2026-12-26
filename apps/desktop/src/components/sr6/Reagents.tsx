import { useState } from "react";
import type { LedgerEvent, Sr6Magic } from "../../store/types";
import { Button, Count, FIELD, Text } from "../magic/parts";
import { dramsOf, spendReagents } from "./drams";
import { k, t } from "../../lang";

/** What drams do that no roll here asks for (p. 153). */
const USES: Record<string, (drams: number) => string> = {
  [k("Boosted defense")]: (n) => t("protects everyone within {metres} m", { metres: 2 + n }),
  [k("Temporary lodge")]: (n) => t("a lodge of Force {n} after {n} hours, until the next sunrise or sunset", { n }),
  [k("Something else")]: () => "",
};

export default function Reagents({ magic, busy, apply }: { magic: Sr6Magic; busy: boolean; apply: (events: LedgerEvent[]) => void }) {
  const [use, setUse] = useState(Object.keys(USES)[0]);
  const [drams, setDrams] = useState(1);
  const most = dramsOf(magic);
  return (
    <div className="border-t border-cyber-border pt-3">
      <h3 className="text-cyber-blue font-mono text-xs font-semibold mb-2">{t("Reagents ({n} drams)", { n: most })}</h3>
      <div className="flex flex-wrap items-center gap-3">
        <select aria-label={t("Use of reagents")} value={use} onChange={(e) => setUse(e.target.value)} className={FIELD}>
          {Object.keys(USES).map((u) => <option key={u} value={u}>{t(u)}</option>)}
        </select>
        <Count label={t("Drams")} value={drams} min={1} max={Math.max(1, most)} onChange={setDrams} />
        <Button label={t("Use reagents")} disabled={busy || drams > most} onClick={() => apply(spendReagents(magic, drams))}>{t("Use them")}</Button>
        <Text>{[USES[use](drams), t("p. {page}", { page: 153 })].filter(Boolean).join(" · ")}</Text>
      </div>
    </div>
  );
}
