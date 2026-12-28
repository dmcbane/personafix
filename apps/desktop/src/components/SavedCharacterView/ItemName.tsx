import { AboutOwned } from "../BookText";
import { type Belongings } from "../../store/types";
import { partsOf } from "./items";
import { anything, t } from "../../lang";

/** An item's name, with what is fitted in it below. */
export default function ItemName({
  item,
  belongings,
}: {
  item: { id: string; name: string };
  belongings: Belongings;
}) {
  const parts = partsOf(belongings, item.id);
  return (
    <span className="flex-1 min-w-0 text-cyber-text">
      {anything(item.name)}
      <AboutOwned id={item.id} />
      {parts.length > 0 && (
        <span className="block text-xs text-cyber-text-dim">{t("with {names}", { names: parts.map(anything).join(", ") })}</span>
      )}
    </span>
  );
}
