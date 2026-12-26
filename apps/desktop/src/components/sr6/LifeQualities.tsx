import { useCharacterStore } from "../../store/characterStore";
import { bought, lifeQuality, NO_LIFE } from "../../store/sr6Draft";
import { field, RemoveButton } from "./ui";

/** Which of the character's qualities a part of the life brought. */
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
      <span className="text-cyber-text-dim">Qualities</span>
      {names.map((name) => (
        <span key={name} className="flex gap-1 text-cyber-blue">
          {name}
          <RemoveButton name={`${name} from ${place}`} onClick={() => onChange(names.filter((n) => n !== name))} />
        </span>
      ))}
      {names.length === 0 && free.length === 0 && <span className="text-cyber-text-dim">none left on the Qualities tab</span>}
      {names.length < most && free.length > 0 && (
        <select
          aria-label={`Quality of ${place}`}
          value=""
          onChange={(e) => onChange([...names, e.target.value])}
          className={field}
        >
          <option value="" disabled>Choose…</option>
          {free.map((q) => (
            <option key={q.id} value={lifeQuality(q)}>{lifeQuality(q)} ({q.quality_type.toLowerCase()})</option>
          ))}
        </select>
      )}
    </span>
  );
}
