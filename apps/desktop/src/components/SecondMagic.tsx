import { useCharacterStore } from "../store/characterStore";
import KarmaStepper from "./KarmaStepper";
import { Stepper, Text } from "./magic/parts";
import { t } from "../lang";

/** The Magic a mystic adept has for powers, at tables that have two. */
export default function SecondMagic({ start, most }: { start: number; most: number }) {
  const purchases = useCharacterStore((s) => s.draft?.purchases);
  const priorities = useCharacterStore((s) => !!s.draft?.priority_selection);
  const setPurchases = useCharacterStore((s) => s.setPurchases);
  const validate = useCharacterStore((s) => s.validate);
  if (!purchases) return null;
  const value = Math.max(start, purchases.power_points ?? start);
  const levels = purchases.attribute_karma ?? {};
  const karma = Math.min(levels.adept_magic ?? 0, value - start);
  const set = (points: number, paid: number) => {
    setPurchases({ power_points: points, attribute_karma: { ...levels, adept_magic: Math.max(0, Math.min(paid, points - start)) } });
    validate();
  };
  return (
    <div className="mt-2 flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2">
      <Text>{t("Magic for powers")}</Text>
      <Stepper name={t("Magic for powers")} value={value} min={start} max={most} onChange={(n) => set(n, karma)} />
      <Text>{start}-{most}</Text>
      {priorities && (
        <KarmaStepper name={t("Magic for powers")} value={karma} canRaise={value < most} onChange={(by) => set(value + by, karma + by)} />
      )}
    </div>
  );
}
