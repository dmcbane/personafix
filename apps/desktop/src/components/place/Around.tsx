import type { Place } from "../../store/scene";
import type { Edition, Senses } from "../../store/types";
import { t } from "../../lang";
import { field, pageShown } from "../sr6/ui";
import { small } from "../fight/parts";
import Eyes from "./Eyes";
import Why from "./Why";

/** In play: what the game master has said about the place, and how this character perceives it. */
export default function Around({ edition, place, name, senses, suggested, onSenses, range, onRange }: {
  edition: Edition;
  place: Place;
  name: string;
  senses: Senses | undefined;
  suggested: string[];
  onSenses: (senses: Senses) => void;
  range: number;
  onRange: (range: number) => void;
}) {
  const ranges = [t("Short"), t("Medium"), t("Long"), t("Extreme")];
  return (
    <div className="mt-4 bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-2" data-around>
      <h2 className="text-sm font-semibold text-cyber-heading font-mono">// {t("Surroundings")}</h2>
      {edition === "SR5" && place.sight.length > 0 && (
        <label className={`${small} flex items-center gap-2`}>
          {t("Range of the next shot")}
          <select aria-label={t("Range of the next shot")} value={range} onChange={(e) => onRange(Number(e.target.value))} className={field}>
            {ranges.map((r, i) => <option key={r} value={i}>{r}</option>)}
          </select>
          {pageShown(175)}
        </label>
      )}
      <p className="flex flex-wrap gap-x-3"><Why test="ranged" /></p>
      <Eyes edition={edition} name={name} senses={senses} suggested={suggested} onChange={onSenses} />
    </div>
  );
}
