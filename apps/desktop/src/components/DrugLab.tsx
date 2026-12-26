import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { fmtErr } from "../utils";
import { gradeShown } from "../store/helpers";
import { name as named, said, sorted, t, type Said } from "../lang";

export interface Recipe {
  /** Component names with their levels from 0. */
  parts: [string, number][];
  grade: string;
}

interface Lab {
  components: { name: string; category: string; levels: Said[]; most: number }[];
  grades: string[];
}

const partShown = (part: string) => named("drugcomponents/drugcomponents", part);

const FIELD = "bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text";

/** Puts a drug together: one foundation, with blocks and enhancers. */
export default function DrugLab({
  edition,
  name,
  recipe,
  onChange,
}: {
  edition: string;
  name: string;
  recipe: Recipe;
  onChange: (name: string, recipe: Recipe) => void;
}) {
  const [lab, setLab] = useState<Lab | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    invoke<Lab>("drug_lab", { edition })
      .then((l) => current && setLab(l))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition]);

  const { parts } = recipe;
  const setParts = (next: [string, number][]) => onChange(name, { ...recipe, parts: next });
  const used = (part: string) => parts.filter(([n]) => n === part).length;
  const founded = parts.some(([n]) => lab?.components.find((c) => c.name === n)?.category === "Foundation");
  const open = (lab?.components ?? []).filter(
    (c) => used(c.name) < c.most && (c.category === "Foundation") !== founded,
  );

  return (
    <div className="border border-cyber-border rounded p-3 mb-4 space-y-2 text-sm text-cyber-text-dim">
      {error && <p className="text-cyber-red text-xs font-mono">{error}</p>}
      <div className="flex gap-3 flex-wrap">
        <input
          type="text"
          value={name}
          onChange={(e) => onChange(e.target.value, recipe)}
          placeholder={t("Name of the drug")}
          className={`${FIELD} w-48`}
        />
        <label className="flex items-center gap-2">
          {t("Made as")}
          <select
            value={recipe.grade}
            onChange={(e) => onChange(name, { ...recipe, grade: e.target.value })}
            className={FIELD}
          >
            {lab?.grades.map((g) => (
              <option key={g} value={g}>{gradeShown(g)}</option>
            ))}
          </select>
        </label>
      </div>
      {parts.map(([part, level], i) => {
        const levels = lab?.components.find((c) => c.name === part)?.levels ?? [];
        return (
          <div key={i} className="flex items-center gap-3 flex-wrap">
            <span className="text-cyber-text">{partShown(part)}</span>
            {levels.length > 1 ? (
              <select
                aria-label={t("Level of {name}", { name: partShown(part) })}
                value={level}
                onChange={(e) => setParts(parts.map((p, j) => (j === i ? [part, Number(e.target.value)] : p)))}
                className={FIELD}
              >
                {levels.map((does, l) => (
                  <option key={l} value={l}>{t("Level {n}: {does}", { n: l + 1, does: said(does) })}</option>
                ))}
              </select>
            ) : (
              <span className="text-xs">{levels[0] && said(levels[0])}</span>
            )}
            <button
              onClick={() => setParts(parts.filter((_, j) => j !== i))}
              aria-label={t("Leave out {name}", { name: partShown(part) })}
              className="text-cyber-red"
            >
              X
            </button>
          </div>
        );
      })}
      <select
        aria-label={t("Component")}
        value=""
        onChange={(e) => e.target.value && setParts([...parts, [e.target.value, 0]])}
        className={FIELD}
      >
        <option value="">{founded ? t("Add a block or enhancer…") : t("Choose a foundation…")}</option>
        {sorted(open, (c) => partShown(c.name)).map((c) => (
          <option key={c.name} value={c.name}>{partShown(c.name)}</option>
        ))}
      </select>
    </div>
  );
}
