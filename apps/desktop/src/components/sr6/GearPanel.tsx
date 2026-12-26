import { useCharacterStore } from "../../store/characterStore";
import DraftItems from "../DraftItems";
import ItemShop from "../ItemShop";
import MadeUp from "../MadeUp";
import Homes from "../people/Homes";
import { change, Stepper } from "./ui";
import { num, rich, t, within } from "../../lang";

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
          {rich("Nuyen left: {left}", {
            left: <span className={`font-mono ${left < 0 ? "text-cyber-red" : "text-cyber-green"}`}>{num(left)}¥</span>,
          })}
        </span>
        <Stepper
          name={within(t("Nuyen"))}
          unit={t("karma turned into nuyen")}
          value={karma}
          canRaise
          onChange={(by) =>
            change((d) => ({ ...d, purchases: { ...d.purchases, nuyen_points: karma + by } }))
          }
        />
      </div>
      <DraftItems>
        <ItemShop title={t("Gear")} kinds={KINDS} />
        <Homes />
        <MadeUp />
      </DraftItems>
    </div>
  );
}
