import { useCharacterStore } from "../../store/characterStore";
import { traditionLabel } from "../../store/helpers";
import { talents, withTalent } from "../../store/sr6Draft";
import { box, change } from "./ui";

/** Which kind of magic or Resonance the character has. */
export default function TalentPicker({ mundane = false }: { mundane?: boolean }) {
  const draft = useCharacterStore((s) => s.draft);
  if (!draft) return null;
  return (
    <>
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// Talent</h3>
      <div className="flex flex-wrap gap-2">
        {mundane && (
          <button onClick={() => change((d) => withTalent(d, null))} className={box(!draft.magic_tradition)}>
            Mundane
          </button>
        )}
        {talents(draft).map((t) => (
          <button
            key={t.tradition}
            onClick={() => change((d) => withTalent(d, t.tradition))}
            className={box(draft.magic_tradition === t.tradition)}
          >
            {traditionLabel(t.tradition)} ({t.rating})
          </button>
        ))}
      </div>
    </>
  );
}
