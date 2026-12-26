import type { Edition } from "../../store/types";
import type { Shaped } from "../../store/editor";
import Suggest from "../Suggest";
import { field, RemoveButton } from "../sr6/ui";
import RawValue from "./RawValue";

type Fields = Record<string, unknown>;

/** The fields that entries of this kind have, as far as they are words and numbers. */
export default function PlainFields({ edition, shape, data, onChange }: {
  edition: Edition;
  shape: Shaped[];
  data: Fields;
  onChange: (data: Fields) => void;
}) {
  const set = (name: string, value: unknown) => {
    const next = { ...data, [name]: value };
    if (value === undefined) delete next[name];
    onChange(next);
  };
  const there = shape.filter((f) => f.name in data);
  const missing = shape.filter((f) => !(f.name in data));
  const first = (f: Shaped): unknown => {
    switch (f.holds) {
      case "number": return Number(f.examples[0] ?? 0);
      case "truth": return true;
      case "list": return [];
      case "more": return {};
      default: return "";
    }
  };
  return (
    <section>
      <h3 className="text-cyber-heading font-mono text-xs mb-1">What is written about it</h3>
      <div className="grid grid-cols-[10rem_1fr_auto] gap-x-2 gap-y-1 items-center text-sm">
        {there.map((f) => (
          <div key={f.name} className="contents">
            <span className="text-cyber-text-dim">{f.label}</span>
            <Value edition={edition} shaped={f} value={data[f.name]} onChange={(v) => set(f.name, v)} />
            {f.always ? <span /> : <RemoveButton name={f.label} onClick={() => set(f.name, undefined)} />}
          </div>
        ))}
      </div>
      <select
        className={`${field} mt-2`}
        aria-label="Add a field"
        value=""
        onChange={(e) => {
          const f = shape.find((f) => f.name === e.target.value);
          if (f) set(f.name, first(f));
        }}
      >
        <option value="">Add a field that others have…</option>
        {missing.map((f) => <option key={f.name} value={f.name}>{f.label} ({f.share < 1 ? "rare" : `${f.share}% have it`})</option>)}
      </select>
    </section>
  );
}

function Value({ edition, shaped, value, onChange }: {
  edition: Edition;
  shaped: Shaped;
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const { holds, label, examples } = shaped;
  // An entry can have more in a field than others do.
  const fits = holds !== "more" && (typeof value !== "object" || (holds === "list" && Array.isArray(value) && value.every((v) => typeof v !== "object" || v === null)));
  if (!fits) return <RawValue label={`${label}, raw`} rows={3} value={value} onChange={onChange} />;
  if (holds === "flag") return <span>yes</span>;
  if (holds === "truth") {
    return <input type="checkbox" className="justify-self-start" aria-label={label} checked={value === true} onChange={(e) => onChange(e.target.checked)} />;
  }
  if (holds === "list") return <ListValue edition={edition} label={label} examples={examples} value={value} onChange={onChange} />;
  if (holds === "number") {
    return <input type="number" className={`${field} w-32`} aria-label={label} value={Number(value)} onChange={(e) => onChange(Number(e.target.value))} />;
  }
  // SR6 has numbers among words, such as an availability that is "as the weapon".
  const change = (text: string) => onChange(typeof value === "number" && /^-?\d+$/.test(text) ? Number(text) : text);
  return (
    <span className="flex" aria-label={label}>
      <Suggest value={String(value ?? "")} onChange={change} options={examples} placeholder={examples[0] ? `such as ${examples[0]}` : ""} />
    </span>
  );
}

/** Words or numbers with commas between them. "-" stands for an empty place. */
function ListValue({ edition, label, examples, value, onChange }: {
  edition: Edition;
  label: string;
  examples: string[];
  value: unknown;
  onChange: (value: unknown) => void;
}) {
  const all = Array.isArray(value) ? value : value === "" ? [] : [value];
  const change = (text: string) => {
    const parts = text === "" ? [] : text.split(",").map((t) => t.trimStart());
    if (edition !== "SR6") return onChange(parts.length === 1 ? parts[0] : parts);
    onChange(parts.map((t) => (t.trim() === "-" ? null : /^-?\d+$/.test(t.trim()) ? Number(t) : t)));
  };
  return (
    <input
      className={field}
      aria-label={label}
      placeholder={examples[0] ? `such as ${examples[0]}` : "one, two"}
      value={all.map((v) => (v === null ? "-" : String(v))).join(", ")}
      onChange={(e) => change(e.target.value)}
    />
  );
}
