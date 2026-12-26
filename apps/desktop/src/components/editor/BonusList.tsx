import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition } from "../../store/types";
import type { Bonus, Form, Meaning } from "../../store/editor";
import { fmtErr } from "../../utils";
import { button, field, RemoveButton } from "../sr6/ui";
import GuidedFields from "./GuidedFields";
import RawValue from "./RawValue";
import { block, covered, rows, start, type Node } from "./node";

/** Bonuses of SR4 and SR5, put together from those that the app applies. */
export default function BonusList({ edition, kind, category, title, form, value, onChange }: {
  edition: Edition;
  kind: string;
  category: string;
  title: string;
  form: Form;
  value: Node;
  /** null: there are none. */
  onChange: (value: Node | null) => void;
}) {
  const all = rows(value);
  const set = (next: typeof all) => onChange(block(value, next));
  const groups = [...new Set(form.bonuses.map((b) => b.group))];
  return (
    <section>
      <h3 className="text-cyber-heading font-mono text-xs">{title}</h3>
      {all.map(({ tag, node }, i) => (
        <Row
          key={`${i} ${tag}`}
          edition={edition}
          kind={kind}
          category={category}
          tag={tag}
          guide={form.bonuses.find((b) => b.tag === tag)}
          attributes={form.attributes}
          node={node}
          onChange={(node) => set(all.map((r, at) => (at === i ? { tag, node } : r)))}
          onRemove={() => set(all.filter((_, at) => at !== i))}
        />
      ))}
      <select
        className={`${field} mt-1`}
        aria-label={`Add to ${title}`}
        value=""
        onChange={(e) => {
          const bonus = form.bonuses.find((b) => b.tag === e.target.value);
          if (bonus) set([...all, { tag: bonus.tag, node: start(bonus) }]);
        }}
      >
        <option value="">Add a bonus…</option>
        {groups.map((group) => (
          <optgroup key={group} label={group}>
            {form.bonuses.filter((b) => b.group === group).map((b) => <option key={b.tag} value={b.tag}>{b.label}</option>)}
          </optgroup>
        ))}
      </select>
    </section>
  );
}

function Row({ edition, kind, category, tag, guide, attributes, node, onChange, onRemove }: {
  edition: Edition;
  kind: string;
  category: string;
  tag: string;
  guide?: Bonus;
  attributes: [string, string][];
  node: Node;
  onChange: (node: Node) => void;
  onRemove: () => void;
}) {
  const simple = guide !== undefined && covered(node, guide.fields);
  // Once somebody writes it by hand, the fields don't jump back while typing.
  const [raw, setRaw] = useState(!simple);
  const label = guide?.label ?? tag;
  return (
    <div className="border-t border-cyber-border py-2 space-y-1">
      <div className="flex items-start gap-2">
        <span className="text-sm min-w-40">{label}</span>
        <div className="flex-1">
          {guide && !raw && simple ? (
            <GuidedFields edition={edition} fields={guide.fields} attributes={attributes} node={node} onChange={onChange} />
          ) : (
            <RawValue label={`${label}, raw`} value={node} onChange={onChange} />
          )}
        </div>
        {simple && <button className={button} onClick={() => setRaw(!raw)}>{raw ? "Fields" : "Raw"}</button>}
        <RemoveButton name={label} onClick={onRemove} />
      </div>
      {guide?.asks && <p className="text-xs text-cyber-text-dim">Whoever takes it picks {guide.asks}.</p>}
      <Says edition={edition} kind={kind} data={{ category, bonus: { [tag]: node } }} />
    </div>
  );
}

/** What it does, by the code that applies it. */
export function Says({ edition, kind, data }: { edition: Edition; kind: string; data: unknown }) {
  const [meaning, setMeaning] = useState<Meaning>({ does: [], not: [] });
  const text = JSON.stringify(data);
  useEffect(() => {
    let current = true;
    invoke<Meaning>("explain_data", { edition, kind, data: JSON.parse(text) })
      .then((m) => current && setMeaning(m))
      .catch((err) => current && setMeaning({ does: [], not: [fmtErr(err)] }));
    return () => {
      current = false;
    };
  }, [edition, kind, text]);
  return (
    <div className="text-xs">
      {meaning.does.map((t, i) => <p key={i} className="text-cyber-green">{t}</p>)}
      {meaning.not.map((t, i) => <p key={i} className="text-cyber-yellow">{t}</p>)}
    </div>
  );
}
