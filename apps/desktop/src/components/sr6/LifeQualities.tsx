import { useCharacterStore } from "../../store/characterStore";
import { bought, lifeQuality, NO_LIFE } from "../../store/sr6Draft";
import { field, RemoveButton } from "./ui";
import { name as shown, t } from "../../lang";

const QUALITY = "qualities/qualities";

/** Which of the character's qualities a part of the life brought. `place`: in the player's language. */
export default function LifeQualities({ place, names, most, types, onChange }: {
  place: string;
  names: string[];
  most: number;
  /** Which kinds it can bring. Without them, any. */
  types?: string[];
  onChange: (names: string[]) => void;
}) {
  const draft = useCharacterStore((s) => s.draft);
  if (!draft) return null;
  const life = bought(draft).life ?? NO_LIFE;
  const taken = [...life.early_qualities.flat(), ...life.steps.flatMap((s) => s.qualities)];
  const free = draft.qualities.filter(
    (q) => !q.free && !taken.includes(lifeQuality(q)) && (!types || types.includes(q.quality_type)),
  );
  return (
    <span className="flex flex-wrap items-center gap-2 text-xs">
      <span className="text-cyber-text-dim">{t("Qualities")}</span>
      {names.map((name) => (
        <span key={name} className="flex gap-1 text-cyber-blue">
          {shown(QUALITY, name)}
          <RemoveButton name={t("{name} from {place}", { name: shown(QUALITY, name), place })} onClick={() => onChange(names.filter((n) => n !== name))} />
        </span>
      ))}
      {names.length === 0 && free.length === 0 && <span className="text-cyber-text-dim">{t("none left on the Qualities tab")}</span>}
      {names.length < most && free.length > 0 && (
        <select
          aria-label={t("Quality of {place}", { place })}
          value=""
          onChange={(e) => onChange([...names, e.target.value])}
          className={field}
        >
          <option value="" disabled>{t("Choose…")}</option>
          {free.map((q) => (
            <option key={q.id} value={lifeQuality(q)}>{shown(QUALITY, lifeQuality(q))} ({q.quality_type === "Positive" ? t("positive") : t("negative")})</option>
          ))}
        </select>
      )}
    </span>
  );
}
