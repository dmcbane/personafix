import { About } from "./BookText";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore } from "../store/characterStore";
import type { LifeModule, ModuleGrant } from "../store/types";
import { fmtErr } from "../utils";
import { anything, k, name as named, num, said, sorted, t, type Said } from "../lang";

interface Listing {
  id: string;
  name: string;
  karma: number;
  source: string;
  page: string;
  blocked: Said[];
  versions: { id: string; name: string; blocked: Said[] }[];
}

interface Stage {
  name: string;
  modules: Listing[];
}

interface Offer {
  module: LifeModule;
  questions: { key: string; label: Said; options: string[]; otherwise: Said | null }[];
  notes: Said[];
  complete: boolean;
}

const FIELD = "bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm text-cyber-text";
const NONE: LifeModule[] = [];

const QUALITY = "qualities/qualities";
const ATTRIBUTES: Record<string, string> = {
  body: k("Body"),
  agility: k("Agility"),
  reaction: k("Reaction"),
  strength: k("Strength"),
  willpower: k("Willpower"),
  logic: k("Logic"),
  intuition: k("Intuition"),
  charisma: k("Charisma"),
  edge: k("Edge"),
  magic: k("Magic"),
  resonance: k("Resonance"),
};

const moduleShown = (m: { name: string }) => named("lifemodules/modules", m.name);
const versionShown = (v: { name: string }) => named(["lifemodules/versions", ""], v.name);
const stageShown = (stage: string) => named("lifemodules/stages", stage);

/** What a grant is called, and its levels if it has any. */
function parts(grant: ModuleGrant): [string, number] {
  const learned = (name: string, spec = "") => `${name}${spec ? ` (${named(["skills/specs", ""], spec)})` : ""}`;
  if ("Attribute" in grant) {
    const { attribute, levels } = grant.Attribute;
    return [t(ATTRIBUTES[attribute] ?? attribute), levels];
  }
  if ("Skill" in grant) return [learned(named("skills/skills", grant.Skill.name), grant.Skill.specialization), grant.Skill.levels];
  if ("SkillGroup" in grant) return [t("{name} group", { name: named("skills/skillgroups", grant.SkillGroup.name) }), grant.SkillGroup.levels];
  if ("Knowledge" in grant) {
    const { native, specialization, levels } = grant.Knowledge;
    const name = named(["skills/knowledgeskills", ""], grant.Knowledge.name);
    return native ? [t("{name} (native)", { name }), 0] : [learned(name, specialization), levels];
  }
  if ("KnowledgePoints" in grant) return [t("Knowledge points"), grant.KnowledgePoints.points];
  if ("Quality" in grant) {
    const { quality, times } = grant.Quality;
    return [`${named(QUALITY, quality.name)}${times > 1 ? ` ×${times}` : ""}`, 0];
  }
  if ("Sinner" in grant) return [named(QUALITY, grant.Sinner.quality.name), 0];
  if ("Contact" in grant) return [t("{name} (C{connection}/L{loyalty})", { ...grant.Contact, name: anything(grant.Contact.name) }), 0];
  return [`${num(grant.Nuyen.amount)}¥`, 0];
}

/** A module and its version can both raise the same thing; it is shown once. */
function summary(module: LifeModule): string {
  const totals = new Map<string, number>();
  for (const [name, levels] of module.grants.map(parts)) {
    totals.set(name, (totals.get(name) ?? 0) + levels);
  }
  return [...totals].map(([name, n]) => (n ? `${name} +${n}` : name)).join(", ") || t("Nothing");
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
  const label = (name: string, blocked: Said[]) =>
    blocked.length > 0 ? `${name} — ${blocked.map(said).join("; ")}` : name;

  return (
    <div>
      <h2 className="text-xl font-semibold mb-2 text-cyber-heading">// {t("Life Modules")}</h2>
      <p className="text-sm text-cyber-text-dim mb-4">
        {t("Take one module for each stage of life, then as many from the last stage as you can pay for. The rest of the karma is spent on the other tabs.")}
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
            {stageShown(s.name)}
          </button>
        ))}
      </div>

      <div className="flex gap-2 mb-3 flex-wrap">
        <select
          aria-label={t("Life module")}
          value={moduleId}
          onChange={(e) => pick(e.target.value)}
          className={`${FIELD} flex-1 min-w-48`}
        >
          <option value="">{t("Choose from {n}…", { n: stage?.modules.length ?? 0 })}</option>
          {sorted(stage?.modules ?? [], moduleShown).map((m) => (
            <option key={m.id} value={m.id} disabled={m.blocked.length > 0}>
              {label(moduleShown(m), m.blocked)}
            </option>
          ))}
        </select>
        {module && module.versions.length > 0 && (
          <select
            aria-label={t("Version")}
            value={versionId}
            onChange={(e) => {
              setVersionId(e.target.value);
              setAnswers({});
              setOffer(null);
            }}
            className={`${FIELD} flex-1 min-w-48`}
          >
            <option value="">{t("Which one?")}</option>
            {sorted(module.versions, versionShown).map((v) => (
              <option key={v.id} value={v.id} disabled={v.blocked.length > 0}>
                {label(versionShown(v), v.blocked)}
              </option>
            ))}
          </select>
        )}
        <button
          onClick={() => offer && change([...taken, offer.module])}
          disabled={!offer?.complete || busy}
          className="px-4 py-1.5 bg-cyber-green-dim border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono"
        >
          {t("Add")}
        </button>
      </div>

      {error && <p className="text-cyber-red text-sm mb-3">{error}</p>}
      {offer && (
        <div className="border border-cyber-border rounded p-3 mb-4 text-sm text-cyber-text space-y-2">
          <p>
            <span className="font-mono text-cyber-green">{t("{n} karma", { n: offer.module.karma })}</span>{" "}
            <span className="text-cyber-text-dim">
              {offer.module.source} {offer.module.page}
            </span>
            <About of={{ kinds: "lifemodules/modules", name: offer.module.name, source: offer.module.source }} />
          </p>
          <p>{t("Gives: {what}", { what: summary(offer.module) })}</p>
          {offer.notes.map((n) => (
            <p key={n.english} className="text-cyber-yellow">{said(n)}</p>
          ))}
          {offer.questions.map((q) => (
            <label key={q.key} className="flex items-center gap-2 flex-wrap">
              <span className="min-w-40">{said(q.label)}</span>
              {q.options.length > 0 ? (
                <select
                  value={answers[q.key] ?? ""}
                  onChange={(e) => setAnswers({ ...answers, [q.key]: e.target.value })}
                  className={FIELD}
                >
                  <option value="">{q.otherwise ? said(q.otherwise) : t("Choose…")}</option>
                  {q.options.map((o) => (
                    <option key={o} value={o}>{anything(o)}</option>
                  ))}
                </select>
              ) : (
                <input
                  type="text"
                  value={answers[q.key] ?? ""}
                  placeholder={q.otherwise ? said(q.otherwise) : t("Needed")}
                  onChange={(e) => setAnswers({ ...answers, [q.key]: e.target.value })}
                  className={`${FIELD} w-[28rem] max-w-full`}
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
                  {moduleShown(m)}
                  {m.version && `: ${versionShown({ name: m.version })}`}{" "}
                  <span className="text-cyber-text-dim">
                    {t("({stage}, {karma} karma)", { stage: stageShown(m.stage), karma: m.karma })}
                  </span>
                </p>
                <p className="text-xs text-cyber-text-dim mt-1">{summary(m)}</p>
              </div>
              <button
                aria-label={t("Remove {name}", { name: moduleShown(m) })}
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
          <p key={i} className="text-cyber-yellow text-sm mt-2">{said(w.said ?? w.message)}</p>
        ))}
    </div>
  );
}
