import { useCharacterStore } from "../../store/characterStore";
import DraftItems from "../DraftItems";
import ItemShop from "../ItemShop";
import MadeUp from "../MadeUp";
import Homes from "../people/Homes";
import { change, Stepper } from "./ui";

const KINDS = [
  "weapons/weapons",
  "weapons/ammunitionprices",
  "armor/armors",
  "gear/gears",
  "vehicles/vehicles",
  "lifestyles/lifestyles",
  "drugs/drugs",
];

export default function GearPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const nuyen = useCharacterStore((s) => s.budget.find((b) => b.key === "resources"));
  if (!draft) return null;
  const karma = draft.purchases.nuyen_points ?? 0;
  const left = (nuyen?.available ?? 0) - (nuyen?.spent ?? 0);
  return (
    <div>
      <div className="flex items-center gap-4 mb-4 text-sm">
        <span>
          Nuyen left:{" "}
          <span className={`font-mono ${left < 0 ? "text-cyber-red" : "text-cyber-green"}`}>
            {left.toLocaleString()}¥
          </span>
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
      <DraftItems>
        <ItemShop title="Gear" kinds={KINDS} />
        <Homes />
        <MadeUp />
      </DraftItems>
    </div>
  );
}
