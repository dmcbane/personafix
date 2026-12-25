import DraftItems from "./DraftItems";
import ItemShop from "./ItemShop";

const KINDS = [
  "weapons/weapons",
  "armor/armors",
  "gear/gears",
  "vehicles/vehicles",
  "lifestyles/lifestyles",
];

export default function GearPanel() {
  return (
    <DraftItems>
      <ItemShop title="Gear" kinds={KINDS} />
    </DraftItems>
  );
}
