import type { Edition } from "../../store/types";
import type { Form } from "../../store/editor";
import { field, RemoveButton } from "../sr6/ui";
import GuidedFields from "./GuidedFields";
import RawValue from "./RawValue";
import { block, covered, rows, start, type Node } from "./node";
import { k, sorted, t } from "../../lang";

/** Where conditions stand, and what that means. */
const GROUPS: { path: [string, string]; title: string }[] = [
  { path: ["required", "allof"], title: k("It needs all of") },
  { path: ["required", "oneof"], title: k("It needs one of") },
  { path: ["forbidden", "oneof"], title: k("It can't be had with any of") },
];
type Fields = Record<string, unknown>;

/** Who can have an entry. */
export default function NeedsList({ edition, form, data, onChange }: {
  edition: Edition;
  form: Form;
  data: Fields;
  onChange: (data: Fields) => void;
}) {
  if (form.needs.length === 0) return null;
  const put = ([outer, inner]: [string, string], value: Node | null) => {
    const group: Fields = { ...(data[outer] as Fields | undefined) };
    if (value === null) delete group[inner];
    else group[inner] = value;
    const next = { ...data, [outer]: group };
    if (Object.keys(group).length === 0) delete (next as Fields)[outer];
    onChange(next);
  };
  // Groups that are there more than once, or something else beside them.
  const odd = ["required", "forbidden"].some((outer) => {
    const group = data[outer];
    if (group === undefined || group === "") return false;
    return typeof group !== "object" || Array.isArray(group) ||
      Object.entries(group as Fields).some(([inner, v]) => Array.isArray(v) || !GROUPS.some((g) => g.path[0] === outer && g.path[1] === inner));
  });
  if (odd) {
    return <p className="text-xs text-cyber-text-dim">{t("Who can have it is written in a way that only the raw view shows.")}</p>;
  }
  return (
    <section>
      <h3 className="text-cyber-heading font-mono text-xs">{t("Who can have it")}</h3>
      {GROUPS.map(({ path, title }) => {
        const value = (data[path[0]] as Fields | undefined)?.[path[1]];
        const all = rows(value);
        const set = (next: typeof all) => put(path, block(value, next));
        return (
          <div key={title} className="border-t border-cyber-border py-2 space-y-1">
            {all.map(({ tag, node }, i) => {
              const guide = form.needs.find((n) => n.tag === tag);
              const change = (node: Node) => set(all.map((r, at) => (at === i ? { tag, node } : r)));
              return (
                <div key={i} className="flex items-center gap-2 text-sm">
                  <span className="min-w-40">{guide ? t(guide.label) : tag}</span>
                  <div className="flex-1">
                    {guide && covered(node, guide.fields) ? (
                      <GuidedFields edition={edition} fields={guide.fields} attributes={form.attributes} node={node} onChange={change} />
                    ) : (
                      <RawValue label={t("{tag}, raw", { tag })} rows={2} value={node} onChange={change} />
                    )}
                  </div>
                  <RemoveButton name={guide ? t(guide.label) : tag} onClick={() => set(all.filter((_, at) => at !== i))} />
                </div>
              );
            })}
            <select
              className={field}
              aria-label={t(title)}
              value=""
              onChange={(e) => {
                const need = form.needs.find((n) => n.tag === e.target.value);
                if (need) set([...all, { tag: need.tag, node: start(need) }]);
              }}
            >
              <option value="">{t(title)}…</option>
              {sorted(form.needs, (n) => t(n.label)).map((n) => <option key={n.tag} value={n.tag}>{t(n.label)}</option>)}
            </select>
          </div>
        );
      })}
    </section>
  );
}
