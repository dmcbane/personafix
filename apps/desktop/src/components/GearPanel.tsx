import DraftItems from "./DraftItems";
import ItemShop from "./ItemShop";
import MadeUp from "./MadeUp";
import Homes from "./people/Homes";
import { t } from "../lang";

const KINDS = [
  "weapons/weapons",
  "armor/armors",
  "gear/gears",
  "vehicles/vehicles",
  "lifestyles/lifestyles",
  "drugs/drugs",
];

export default function GearPanel() {
  return (
    <DraftItems>
      <ItemShop title={t("Gear")} kinds={KINDS} />
      <Homes />
      <MadeUp />
    </DraftItems>
  );
}
