import { ALL_AIDS, PLAIN } from "../../surroundings";
import type { Edition, Senses } from "../../store/types";
import { t } from "../../lang";
import { Check } from "../magic/parts";
import { button } from "../sr6/ui";
import { small } from "../fight/parts";

const AIDS: Record<string, () => string> = {
  lowlight: () => t("Low-light vision"),
  thermographic: () => t("Thermographic vision"),
  ultrasound: () => t("Ultrasound"),
  flare: () => t("Flare compensation"),
  sunglasses: () => t("Sunglasses"),
  smartlink: () => t("Smartlink"),
  magnification: () => t("Vision magnification"),
};
const SPARED: [string, () => string][] = [
  ["sight", () => t("Light and weather")],
  ["noise", () => t("Noise")],
  ["background", () => t("Background count")],
  ["others", () => t("Other modifiers")],
];
/** SR4 has no steps that these could change; SR6 has no dice for sight. */
const USED: Record<Edition, string[]> = { SR4: ["lowlight", "thermographic", "ultrasound", "flare"], SR5: ALL_AIDS, SR6: [] };

/** How somebody sees, and what doesn't affect them here. */
export default function Eyes({ edition, name, senses = PLAIN, suggested, onChange }: {
  edition: Edition;
  name: string;
  senses?: Senses;
  suggested: string[];
  onChange: (senses: Senses) => void;
}) {
  const aids = senses.aids ?? suggested;
  const flip = (all: string[], id: string) => (all.includes(id) ? all.filter((a) => a !== id) : [...all, id]);
  return (
    <div className="space-y-1">
      {USED[edition].length > 0 && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          {USED[edition].map((id) => (
            <Check key={id} label={t("{name}: {what}", { name, what: AIDS[id]() })} checked={aids.includes(id)} onChange={() => onChange({ ...senses, aids: flip(aids, id) })}>{AIDS[id]()}</Check>
          ))}
          {senses.aids && <button className={button} aria-label={t("{name} sees with what they have", { name })} onClick={() => onChange({ ...senses, aids: null })}>{t("As they have it")}</button>}
        </div>
      )}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span className={small}>{t("Doesn't affect them:")}</span>
        {SPARED.filter(([id]) => edition !== "SR6" || id === "noise" || id === "others").map(([id, label]) => (
          <Check key={id} label={t("{what} doesn't affect {name}", { what: label(), name })} checked={senses.spared.includes(id)} onChange={() => onChange({ ...senses, spared: flip(senses.spared, id) })}>{label()}</Check>
        ))}
      </div>
    </div>
  );
}
