import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore } from "../store/characterStore";
import type { LifeModule, ModuleGrant } from "../store/types";
import { fmtErr } from "../utils";

interface Listing {
  id: string;
  name: string;
  karma: number;
  source: string;
  page: string;
  blocked: string[];
  versions: { id: string; name: string; blocked: string[] }[];
}

interface Stage {
  name: string;
  modules: Listing[];
}

interface Offer {
  module: LifeModule;
  questions: { key: string; label: string; options: string[]; otherwise: string | null }[];
  complete: boolean;
}

const FIELD = "bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm text-cyber-text";
const NONE: LifeModule[] = [];

/** What a grant is called, and its levels if it has any. */
function parts(grant: ModuleGrant): [string, number] {
  const named = (name: string, spec = "") => `${name}${spec ? ` (${spec})` : ""}`;
  if ("Attribute" in grant) {
    const { attribute, levels } = grant.Attribute;
    return [attribute[0].toUpperCase() + attribute.slice(1), levels];
  }
  if ("Skill" in grant) return [named(grant.Skill.name, grant.Skill.specialization), grant.Skill.levels];
  if ("SkillGroup" in grant) return [`${grant.SkillGroup.name} group`, grant.SkillGroup.levels];
  if ("Knowledge" in grant) {
    const k = grant.Knowledge;
    return k.native ? [`${k.name} (native)`, 0] : [named(k.name, k.specialization), k.levels];
  }
  if ("KnowledgePoints" in grant) return ["Knowledge points", grant.KnowledgePoints.points];
  if ("Quality" in grant) {
    const { quality, times } = grant.Quality;
    return [`${quality.name}${times > 1 ? ` ×${times}` : ""}`, 0];
  }
  if ("Sinner" in grant) return [grant.Sinner.quality.name, 0];
  if ("Contact" in grant) return [`${grant.Contact.name} (C${grant.Contact.connection}/L${grant.Contact.loyalty})`, 0];
  return [`${grant.Nuyen.amount.toLocaleString()}¥`, 0];
}

/** A module and its version can both raise the same thing; it is shown once. */
function summary(module: LifeModule): string {
  const totals = new Map<string, number>();
  for (const [name, levels] of module.grants.map(parts)) {
    totals.set(name, (totals.get(name) ?? 0) + levels);
  }
  return [...totals].map(([name, n]) => (n ? `${name} +${n}` : name)).join(", ") || "Nothing";
}

export default function LifeModulePanel() {
  const draft = useCharacterStore((s) => s.draft);
  const setLifeModules = useCharacterStore((s) => s.setLifeModules);
  const warnings = useCharacterStore((s) => s.validationErrors);
  const [stages, setStages] = useState<Stage[]>([]);
  const [stageName, setStageName] = useState("");
  const [moduleId, setModuleId] = useState("");
  const [versionId, setVersionId] = useState("");
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [offer, setOffer] = useState<Offer | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!draft) return;
    let current = true;
    invoke<Stage[]>("list_life_modules", { draft })
      .then((s) => current && setStages(s))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [draft]);

  const taken = draft?.purchases.life_modules ?? NONE;
  // The first stage without a module comes next; the last one can be repeated.
  const next = stages.find((s) => !taken.some((m) => m.stage === s.name)) ?? stages[stages.length - 1];
  const stage = stages.find((s) => s.name === stageName) ?? next;
  const module = stage?.modules.find((m) => m.id === moduleId);
  const ready = module && (module.versions.length === 0 || versionId);

  useEffect(() => {
    setOffer((o) => (o?.module.module_id === moduleId ? o : null));
    setError("");
    if (!ready) return;
    let current = true;
    invoke<Offer>("offer_life_module", { module: moduleId, version: versionId, answers })
      .then((o) => current && setOffer(o))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [ready, moduleId, versionId, answers]);

  if (!draft) return null;

  const pick = (id: string) => {
    setModuleId(id);
    setVersionId("");
    setAnswers({});
    setOffer(null);
  };
  const change = async (modules: LifeModule[]) => {
    setBusy(true);
    setError("");
    try {
      await setLifeModules(modules);
      setStageName("");
      pick("");
    } catch (err) {
      setError(fmtErr(err));
    } finally {
      setBusy(false);
    }
  };
  const label = (name: string, blocked: string[]) =>
    blocked.length > 0 ? `${name} — ${blocked.join("; ")}` : name;

  return (
    <div>
      <h2 className="text-xl font-semibold mb-2 text-cyber-heading">// Life Modules</h2>
      <p className="text-sm text-cyber-text-dim mb-4">
        Take one module for each stage of life, then as many from the last stage as you can pay for.
        The rest of the karma is spent on the other tabs.
      </p>

      <div className="flex gap-2 mb-3 flex-wrap">
        {stages.map((s) => (
          <button
            key={s.name}
            onClick={() => {
              setStageName(s.name);
              pick("");
            }}
            className={`px-3 py-1.5 rounded text-sm font-mono border ${
              s.name === stage?.name
                ? "border-cyber-green text-cyber-green"
                : "border-cyber-border text-cyber-text-dim"
            }`}
          >
            {s.name}
          </button>
        ))}
      </div>

      <div className="flex gap-2 mb-3 flex-wrap">
        <select
          aria-label="Life module"
          value={moduleId}
          onChange={(e) => pick(e.target.value)}
          className={`${FIELD} flex-1 min-w-48`}
        >
          <option value="">Choose from {stage?.modules.length ?? 0}…</option>
          {stage?.modules.map((m) => (
            <option key={m.id} value={m.id} disabled={m.blocked.length > 0}>
              {label(m.name, m.blocked)}
            </option>
          ))}
        </select>
        {module && module.versions.length > 0 && (
          <select
            aria-label="Version"
            value={versionId}
            onChange={(e) => {
              setVersionId(e.target.value);
              setAnswers({});
              setOffer(null);
            }}
            className={`${FIELD} flex-1 min-w-48`}
          >
            <option value="">Which one?</option>
            {module.versions.map((v) => (
              <option key={v.id} value={v.id} disabled={v.blocked.length > 0}>
                {label(v.name, v.blocked)}
              </option>
            ))}
          </select>
        )}
        <button
          onClick={() => offer && change([...taken, offer.module])}
          disabled={!offer?.complete || busy}
          className="px-4 py-1.5 bg-cyber-green-dim border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono"
        >
          Add
        </button>
      </div>

      {error && <p className="text-cyber-red text-sm mb-3">{error}</p>}
      {offer && (
        <div className="border border-cyber-border rounded p-3 mb-4 text-sm text-cyber-text space-y-2">
          <p>
            <span className="font-mono text-cyber-green">{offer.module.karma} karma</span>{" "}
            <span className="text-cyber-text-dim">
              {offer.module.source} {offer.module.page}
            </span>
          </p>
          <p>Gives: {summary(offer.module)}</p>
          {offer.module.notes.map((n) => (
            <p key={n} className="text-cyber-yellow">{n}</p>
          ))}
          {offer.questions.map((q) => (
            <label key={q.key} className="flex items-center gap-2 flex-wrap">
              <span className="min-w-40">{q.label}</span>
              {q.options.length > 0 ? (
                <select
                  value={answers[q.key] ?? ""}
                  onChange={(e) => setAnswers({ ...answers, [q.key]: e.target.value })}
                  className={FIELD}
                >
                  <option value="">{q.otherwise ?? "Choose…"}</option>
                  {q.options.map((o) => (
                    <option key={o}>{o}</option>
                  ))}
                </select>
              ) : (
                <input
                  type="text"
                  value={answers[q.key] ?? ""}
                  placeholder={q.otherwise ?? "Needed"}
                  onChange={(e) => setAnswers({ ...answers, [q.key]: e.target.value })}
                  className={`${FIELD} w-80`}
                />
              )}
            </label>
          ))}
        </div>
      )}

      {taken.length > 0 && (
        <ul className="space-y-2">
          {taken.map((m) => (
            <li key={m.id} className="bg-cyber-card border border-cyber-border rounded px-3 py-2 flex gap-3">
              <div className="flex-1">
                <p className="text-sm text-cyber-heading">
                  {m.name}
                  {m.version && `: ${m.version}`}{" "}
                  <span className="text-cyber-text-dim">
                    ({m.stage}, {m.karma} karma)
                  </span>
                </p>
                <p className="text-xs text-cyber-text-dim mt-1">{summary(m)}</p>
              </div>
              <button
                aria-label={`Remove ${m.name}`}
                disabled={busy}
                onClick={() => change(taken.filter((t) => t.id !== m.id))}
                className="text-cyber-red text-sm"
              >
                X
              </button>
            </li>
          ))}
        </ul>
      )}
      {warnings
        .filter((w) => w.field === "life_modules")
        .map((w, i) => (
          <p key={i} className="text-cyber-yellow text-sm mt-2">{w.message}</p>
        ))}
    </div>
  );
}
