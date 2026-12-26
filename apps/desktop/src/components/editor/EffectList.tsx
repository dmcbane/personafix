import type { Edition } from "../../store/types";
import type { Form, Part } from "../../store/editor";
import Suggest from "../Suggest";
import { button, field, RemoveButton } from "../sr6/ui";
import { Says } from "./BonusList";
import RawValue from "./RawValue";
import { useNames } from "./useNames";
import { rich, sorted, t } from "../../lang";

type Effect = Record<string, unknown>;

/** Those that the form has fields for, besides the parts. */
const SHOWN = ["perRating", "when", "situation"];
const LISTS = ["by_attribute", "by_skill", "by_test", "by_firing_mode"];

/** What something of SR6 does: each effect has parts, and says when it counts. */
export default function EffectList({ edition, kind, form, value, onChange }: {
  edition: Edition;
  kind: string;
  form: Form;
  value: unknown;
  /** null: there are none. */
  onChange: (value: Effect[] | null) => void;
}) {
  const all: Effect[] = Array.isArray(value) ? value : value ? [value as Effect] : [];
  const { names: skills } = useNames(edition, "skills/skills");
  const set = (next: Effect[]) => onChange(next.length ? next : null);
  return (
    <section>
      <h3 className="text-cyber-heading font-mono text-xs">{t("What it does")}</h3>
      {all.map((effect, i) => (
        <One
          key={i}
          edition={edition}
          kind={kind}
          form={form}
          skills={skills}
          effect={effect}
          onChange={(e) => set(all.map((old, at) => (at === i ? e : old)))}
          onRemove={() => set(all.filter((_, at) => at !== i))}
        />
      ))}
      <button className={`${button} mt-1`} onClick={() => set([...all, {}])}>{t("Add an effect")}</button>
    </section>
  );
}

function One({ edition, kind, form, skills, effect, onChange, onRemove }: {
  edition: Edition;
  kind: string;
  form: Form;
  skills: string[];
  effect: Effect;
  onChange: (effect: Effect) => void;
  onRemove: () => void;
}) {
  const known = new Map(form.parts.map((p) => [p.field, p]));
  const set = (name: string, value: unknown) => {
    const next = { ...effect, [name]: value };
    if (value === undefined || value === "") delete next[name];
    onChange(next);
  };
  const more = Object.keys(effect).filter((f) => !known.has(f) && !SHOWN.includes(f));
  const weapon = kind.startsWith("weapons/");
  const offered = form.parts.filter((p) => p.on === "both" || (p.on === "weapon") === weapon);
  const add = (name: string) => {
    const part = known.get(name);
    if (!part) return;
    const old = effect[name] as Record<string, number> | undefined;
    if (LISTS.includes(part.takes)) set(name, { ...old, "": 1 });
    else set(name, part.takes === "flag" ? true : 1);
  };
  return (
    <div className="border-t border-cyber-border py-2 space-y-2 text-sm">
      {Object.entries(effect).map(([name, value]) => {
        const part = known.get(name);
        return part && (
          <PartField key={name} part={part} value={value} form={form} skills={skills} onChange={(v) => set(name, v)} />
        );
      })}
      <div className="flex flex-wrap items-center gap-2 text-xs">
        <select className={field} aria-label={t("Add to the effect")} value="" onChange={(e) => add(e.target.value)}>
          <option value="">{t("It changes…")}</option>
          {sorted(offered, (p) => t(p.label)).map((p) => <option key={p.field} value={p.field}>{t(p.label)}</option>)}
        </select>
        <label className="flex items-center gap-1">
          <input type="checkbox" checked={effect.perRating === true} onChange={(e) => set("perRating", e.target.checked || undefined)} />
          {t("For each point of rating")}
        </label>
        <label className="flex items-center gap-1">
          {rich("It counts {when}", {
            when: (
              <select className={field} value={String(effect.when ?? "")} onChange={(e) => set("when", e.target.value)}>
                <option value="">{t("always")}</option>
                <option value="wireless">{t("when wireless")}</option>
                <option value="active">{t("while it is on")}</option>
              </select>
            ),
          })}
        </label>
        <input
          className={field}
          aria-label={t("Only in this situation")}
          placeholder={t("Only in this situation")}
          value={String(effect.situation ?? "")}
          onChange={(e) => set("situation", e.target.value)}
        />
        <button className={button} onClick={onRemove}>{t("Remove effect")}</button>
      </div>
      {more.length > 0 && (
        <RawValue
          label={t("More of the effect, raw")}
          value={Object.fromEntries(more.map((f) => [f, effect[f]]))}
          onChange={(v) => {
            const rest = Object.fromEntries(Object.entries(effect).filter(([f]) => !more.includes(f)));
            onChange({ ...rest, ...(v as Effect) });
          }}
        />
      )}
      <Says edition={edition} kind={kind} data={kind === "qualities/qualities" ? { bonuses: [effect] } : { effects: [effect] }} />
    </div>
  );
}

function PartField({ part, value, form, skills, onChange }: {
  part: Part;
  value: unknown;
  form: Form;
  skills: string[];
  onChange: (value: unknown) => void;
}) {
  const label = t(part.label);
  if (part.takes === "flag") {
    return <p className="flex items-center gap-2">{label}<RemoveButton name={label} onClick={() => onChange(undefined)} /></p>;
  }
  if (part.takes === "number") {
    return (
      <p className="flex items-center gap-2">
        {label}
        <Amount label={label} value={value} onChange={onChange} />
        <RemoveButton name={label} onClick={() => onChange(undefined)} />
      </p>
    );
  }
  const all = Object.entries((value ?? {}) as Record<string, unknown>);
  const set = (next: [string, unknown][]) => onChange(next.length ? Object.fromEntries(next) : undefined);
  const options = part.takes === "by_skill" ? skills : part.takes === "by_test" ? form.tests : ["SS", "SA", "BF", "FA"];
  return (
    <>
      {all.map(([name, amount], i) => {
        const put = (row: [string, unknown]) => set(all.map((old, at) => (at === i ? row : old)));
        return (
          <p key={i} className="flex items-center gap-2">
            {label}
            {part.takes === "by_attribute" ? (
              <select className={field} aria-label={t("Attribute")} value={name} onChange={(e) => put([e.target.value, amount])}>
                <option value="">-</option>
                {form.attributes.map(([v, l]) => <option key={v} value={v}>{t(l)}</option>)}
              </select>
            ) : (
              <Suggest value={name} onChange={(n) => put([n, amount])} options={options} placeholder={t("Which")} />
            )}
            <Amount label={label} value={amount} onChange={(n) => put([name, n])} />
            <RemoveButton name={`${label} ${name}`} onClick={() => set(all.filter((_, at) => at !== i))} />
          </p>
        );
      })}
    </>
  );
}

function Amount({ label, value, onChange }: { label: string; value: unknown; onChange: (value: number) => void }) {
  return (
    <input
      type="number"
      className={`${field} w-20`}
      aria-label={t("{label}: how much", { label })}
      value={Number(value)}
      onChange={(e) => onChange(Math.trunc(Number(e.target.value)))}
    />
  );
}
