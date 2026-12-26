import { useCharacterStore } from "../../store/characterStore";
import { traditionLabel } from "../../store/helpers";
import { talents, withTalent } from "../../store/sr6Draft";
import { talentBefore } from "../../store/sr6Qualities";
import { box, change } from "./ui";
import { t } from "../../lang";

/** Which kind of magic or Resonance the character has. */
export default function TalentPicker({ mundane = false }: { mundane?: boolean }) {
  const draft = useCharacterStore((s) => s.draft);
  if (!draft) return null;
  return (
    <>
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// {t("Talent")}</h3>
      <div className="flex flex-wrap gap-2">
        {mundane && (
          <button onClick={() => change((d) => withTalent(d, null))} className={box(!talentBefore(draft))}>
            {t("Mundane")}
          </button>
        )}
        {talents(draft).map(({ tradition, rating }) => (
          <button
            key={tradition}
            onClick={() => change((d) => withTalent(d, tradition))}
            className={box(talentBefore(draft) === tradition)}
          >
            {traditionLabel(tradition)} ({rating})
          </button>
        ))}
      </div>
    </>
  );
}
