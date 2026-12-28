import { useState } from "react";
import type { PanelPart, PluginPanel, Proposal } from "../../store/plugins";
import { button, field } from "../sr6/ui";
import type { Plugins } from "./usePlugins";
import { num, rich, said, t } from "../../lang";

type Field = Extract<PanelPart, { kind: "field" }>;

/** What the campaign's plugins show of a character. Everything is drawn here, from texts. */
export default function PluginSection({ plugins }: { plugins: Plugins }) {
  const { panels, kept, error, forget, busy } = plugins;
  const gone = kept.filter(([id]) => !panels.some((p) => p.id === id));
  if (panels.length === 0 && gone.length === 0 && !error) return null;
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4 space-y-4">
      <h2 className="text-lg font-semibold text-cyber-heading font-mono">// {t("Plugins")}</h2>
      {error && <p className="text-sm text-cyber-red">{error}</p>}
      {panels.map((panel) => (
        <Panel key={panel.id} panel={panel} plugins={plugins} />
      ))}
      {gone.map(([id, name]) => (
        <p key={id} className="text-xs text-cyber-text-dim flex items-center gap-2">
          <span className="flex-1">
            {rich("The plugin {name} has kept data about this character, but isn't switched on.", { name: <q>{name}</q> })}
          </span>
          <button className={button} disabled={busy} aria-label={t("Delete the data of {name}", { name })} onClick={() => forget(id)}>
            {t("Delete its data")}
          </button>
        </p>
      ))}
    </div>
  );
}

function Panel({ panel, plugins }: { panel: PluginPanel; plugins: Plugins }) {
  const [typed, setTyped] = useState<Record<string, string>>({});
  const fields = panel.panel.filter((p): p is Field => p.kind === "field");
  const value = (f: Field) => typed[f.id] ?? (f.input === "choice" ? f.value || (f.options[0] ?? "") : f.value);
  const locked = plugins.busy || panel.proposal !== null;

  const press = async (id: string) => {
    const done = await plugins.press(panel.id, id, Object.fromEntries(fields.map((f) => [f.id, value(f)])));
    if (done) setTyped({});
  };
  return (
    <section aria-label={t("Plugin {name}", { name: panel.name })} className="border border-cyber-border rounded p-3 space-y-3 overflow-hidden">
      <h3 className="text-xs font-mono text-cyber-text-dim">{t("Plugin: {name}", { name: panel.name })}</h3>
      {panel.stopped !== null && (
        <p className="text-sm text-cyber-red break-words">
          {t("Switched off, because {stopped}. You can switch it on again under Plugins in the campaign.", { stopped: said(panel.stopped) })}
        </p>
      )}
      {panel.message !== null && <p className="text-sm text-cyber-yellow break-words">{said(panel.message)}</p>}
      {panel.panel.map((part, i) => (
        <Drawn
          key={i}
          part={part}
          value={part.kind === "field" ? value(part) : ""}
          disabled={locked}
          onType={(id, text) => setTyped((all) => ({ ...all, [id]: text }))}
          onPress={press}
        />
      ))}
      {panel.proposal && (
        <div role="alertdialog" aria-label={t("Changes by {name}", { name: panel.name })} className="border border-cyber-yellow/60 rounded p-3 text-sm space-y-2">
          <p className="text-cyber-yellow">{t("{name} wants to change the character:", { name: panel.name })}</p>
          <ul className="list-disc ml-5 space-y-1">
            {panel.proposal.changes.map((c, i) => (
              <li key={i}>
                {said(c.what)}
                {c.quote && <q className="block whitespace-pre-wrap break-words text-cyber-text-dim">{c.quote}</q>}
              </li>
            ))}
          </ul>
          {panel.proposal.draft && <Drafted of={panel.proposal.draft} />}
          {!panel.proposal.draft && <p className="font-mono text-xs">
            {t("Karma left: {karma} · Nuyen: {nuyen}", {
              karma: panel.proposal.karma.join(" → "),
              nuyen: panel.proposal.nuyen.map((n) => num(n)).join(" → "),
            })}
          </p>}
          <div className="flex gap-2">
            <button
              className={button}
              disabled={plugins.busy}
              onClick={async () => {
                await plugins.accept(panel.proposal!);
                setTyped({});
              }}
            >
              {t("Make these changes")}
            </button>
            <button className={button} disabled={plugins.busy} onClick={() => plugins.decline(panel)}>
              {t("Change nothing")}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}

/** What a new draft comes to. */
function Drafted({ of }: { of: NonNullable<Proposal["draft"]> }) {
  return (
    <>
      <ul className="font-mono text-xs">
        {of.budget.map((b) => (
          <li key={b.label}>
            {t(b.label)}: {b.spent.map((n) => num(n)).join(" → ")}
            {b.available !== null && `/${num(b.available)}`}
          </li>
        ))}
      </ul>
      {of.problems.map((p, i) => <p key={i} className="text-xs text-cyber-red">{said(p)}</p>)}
    </>
  );
}

function Drawn({ part, value, disabled, onType, onPress }: {
  part: PanelPart;
  value: string;
  disabled: boolean;
  onType: (id: string, text: string) => void;
  onPress: (id: string) => void;
}) {
  switch (part.kind) {
    case "heading":
      return <h4 className="text-sm font-semibold text-cyber-heading break-words">{part.text}</h4>;
    case "text":
      return <p className="text-sm whitespace-pre-wrap break-words">{part.text}</p>;
    case "numbers":
      return (
        <dl className="flex flex-wrap gap-2">
          {part.numbers.map((n, i) => (
            <div key={i} className="bg-cyber-surface border border-cyber-border rounded px-3 py-1 text-center">
              <dt className="text-xs text-cyber-text-dim">{n.label}</dt>
              <dd className="font-mono text-cyber-blue">{n.value}</dd>
            </div>
          ))}
        </dl>
      );
    case "table":
      return (
        <div className="overflow-x-auto">
          <table className="w-full text-sm text-left">
            <thead>
              <tr className="text-xs text-cyber-text-dim">
                {part.columns.map((c, i) => <th key={i} className="font-normal pr-3 py-1">{c}</th>)}
              </tr>
            </thead>
            <tbody>
              {part.rows.map((row, i) => (
                <tr key={i} className="border-t border-cyber-border">
                  {row.map((cell, j) => <td key={j} className="pr-3 py-1">{cell}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    case "button":
      return (
        <button className={button} disabled={disabled} onClick={() => onPress(part.id)}>{part.label}</button>
      );
    case "field":
      return <Entry part={part} value={value} disabled={disabled} onType={(text) => onType(part.id, text)} />;
  }
}

function Entry({ part, value, disabled, onType }: {
  part: Field;
  value: string;
  disabled: boolean;
  onType: (text: string) => void;
}) {
  if (part.input === "tick") {
    return (
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={value !== ""} disabled={disabled} onChange={(e) => onType(e.target.checked ? "yes" : "")} />
        {part.label}
      </label>
    );
  }
  const shared = {
    value,
    disabled,
    maxLength: 5000,
    "aria-label": part.label,
    className: `${field} w-full block mt-1`,
    onChange: (e: { target: { value: string } }) => onType(e.target.value),
  };
  return (
    <label className="block text-xs text-cyber-text-dim">
      {part.label}
      {part.input === "text" && <textarea rows={4} {...shared} />}
      {part.input === "choice" && (
        <select value={value} disabled={disabled} aria-label={part.label} className={shared.className} onChange={shared.onChange}>
          {part.options.map((o, i) => <option key={i}>{o}</option>)}
        </select>
      )}
      {(part.input === "line" || part.input === "number") && (
        <input type={part.input === "number" ? "number" : "text"} {...shared} />
      )}
    </label>
  );
}
