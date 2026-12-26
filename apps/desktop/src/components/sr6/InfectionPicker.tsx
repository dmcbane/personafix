import type { Sr6InfectedPicks } from "../../store/types";
import { MENTAL, PHYSICAL } from "../../store/sr6Qualities";
import { attributeShown, field } from "./ui";
import { name, t, within } from "../../lang";

export const noPicks: Sr6InfectedPicks = { physical: ["", ""], mental: ["", ""], power: "", was: null };

export const isPicked = (picks: Sr6InfectedPicks, powers: unknown[]) =>
  [...picks.physical, ...picks.mental].every(Boolean) && (!!picks.power || powers.length === 0);

/** Where the points of an infection go, and the power that is free. */
export default function InfectionPicker({ picks, powers, onChange }: {
  picks: Sr6InfectedPicks;
  powers: { id: string; name: string }[];
  onChange: (picks: Sr6InfectedPicks) => void;
}) {
  const point = (kind: "physical" | "mental", at: number, names: string[]) => (
    <select
      key={kind + at}
      aria-label={kind === "physical" ? t("physical point {n}", { n: at + 1 }) : t("mental point {n}", { n: at + 1 })}
      value={picks[kind][at]}
      onChange={(e) => onChange({ ...picks, [kind]: picks[kind].map((p, i) => (i === at ? e.target.value : p)) })}
      className={`${field} min-w-40`}
    >
      <option value="">{kind === "physical" ? t("physical +1…") : t("mental +1…")}</option>
      {names.map((n) => <option key={n} value={n}>{within(attributeShown(n))} +1</option>)}
    </select>
  );
  return (
    <div className="flex flex-wrap gap-2 mt-2">
      {[0, 1].map((at) => point("physical", at, PHYSICAL))}
      {[0, 1].map((at) => point("mental", at, MENTAL))}
      {powers.length > 0 && (
        <select aria-label={t("Free power")} value={picks.power} onChange={(e) => onChange({ ...picks, power: e.target.value })} className={field}>
          <option value="">{t("Free power…")}</option>
          {powers.map((p) => <option key={p.id} value={p.id}>{name("critterpowers/powers", p.name)}</option>)}
        </select>
      )}
    </div>
  );
}
