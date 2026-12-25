import { useCharacterStore } from "../../store/characterStore";
import { change, NotYet, Stepper, Title } from "./ui";

/** Until gear can be bought: nuyen only. */
export default function GearPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const nuyen = useCharacterStore((s) => s.budget.find((b) => b.key === "resources")?.available);
  if (!draft) return null;
  const karma = draft.purchases.nuyen_points ?? 0;
  return (
    <div>
      <Title>Gear</Title>
      <NotYet what="Gear is" />
      <div className="flex items-center gap-4 mt-4 text-sm">
        <span>
          Nuyen: <span className="font-mono text-cyber-green">{(nuyen ?? 0).toLocaleString()}¥</span>
        </span>
        <Stepper
          name="nuyen"
          unit="karma turned into nuyen"
          value={karma}
          canRaise
          onChange={(by) =>
            change((d) => ({ ...d, purchases: { ...d.purchases, nuyen_points: karma + by } }))
          }
        />
      </div>
    </div>
  );
}
