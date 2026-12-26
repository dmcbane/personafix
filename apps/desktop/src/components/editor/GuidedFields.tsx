import type { Edition } from "../../store/types";
import type { GuideField } from "../../store/editor";
import Suggest from "../Suggest";
import { field } from "../sr6/ui";
import { read, write, type Node } from "./node";
import { useNames } from "./useNames";
import { t } from "../../lang";

/** The fields of a bonus or a requirement. */
export default function GuidedFields({ edition, fields, attributes, node, onChange }: {
  edition: Edition;
  fields: GuideField[];
  attributes: [string, string][];
  node: Node;
  onChange: (node: Node) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      {fields.map((f) => (
        <One
          key={f.path}
          edition={edition}
          guide={f}
          attributes={attributes}
          value={read(node, f.path)}
          onChange={(value) => onChange(write(node, f.path, value))}
        />
      ))}
    </div>
  );
}

function One({ edition, guide, attributes, value, onChange }: {
  edition: Edition;
  guide: GuideField;
  attributes: [string, string][];
  value: Node;
  onChange: (value: string | undefined) => void;
}) {
  const { holds, needed } = guide;
  const label = t(guide.label);
  const { names, error } = useNames(edition, holds.is === "name_of" ? holds.kind : "");
  const text = typeof value === "string" ? value : "";
  // What may be left out goes when it is empty.
  const set = (text: string) => onChange(text === "" && !needed ? undefined : text);

  if (holds.is === "flag") {
    return (
      <label className="flex items-center gap-1 text-xs">
        <input type="checkbox" checked={value !== undefined} onChange={(e) => onChange(e.target.checked ? holds.value : undefined)} />
        {label}
      </label>
    );
  }
  const options = holds.is === "attribute" ? attributes : holds.is === "one_of" ? holds.options : null;
  return (
    <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
      {label}
      {options ? (
        <select className={field} value={text} onChange={(e) => set(e.target.value)}>
          {(!needed || text === "") && <option value="">-</option>}
          {text && !options.some(([v]) => v === text) && <option value={text}>{text}</option>}
          {options.map(([v, l]) => <option key={v} value={v}>{t(l)}</option>)}
        </select>
      ) : holds.is === "name_of" ? (
        <Suggest value={text} onChange={set} options={names} placeholder={t("Name")} />
      ) : (
        <input
          className={`${field} ${holds.is === "number" ? "w-32" : "w-56"}`}
          value={text}
          placeholder={holds.is === "number" ? t("2 or Rating") : ""}
          onChange={(e) => set(e.target.value)}
        />
      )}
      {error && <span className="text-cyber-red">{error}</span>}
    </label>
  );
}
