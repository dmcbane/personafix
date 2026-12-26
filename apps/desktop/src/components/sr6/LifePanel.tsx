import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore } from "../../store/characterStore";
import { bought, lifePath, NO_LIFE, withLife } from "../../store/sr6Draft";
import { talentBefore } from "../../store/sr6Qualities";
import type { LifePathModule, LifeStep } from "../../store/types";
import { fmtErr } from "../../utils";
import EarlyLife from "./EarlyLife";
import LifeStepCard from "./LifeStepCard";
import { button, change, field, Title } from "./ui";
import { k, name, t } from "../../lang";

const EMPTY = { picks: [], knowledge: [], contacts: [], alignment: "", qualities: [], martial_arts: "", quality_path: "" };

/** Whom a module is for. */
const ONLY = { Awakened: k("Awakened only"), Emerged: k("Emerged only"), Adept: k("Adept only") };

function useModules() {
  const [modules, setModules] = useState<LifePathModule[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<LifePathModule[]>("list_sr6_life_modules").then(setModules).catch((err) => setError(fmtErr(err)));
  }, []);
  return { modules, error };
}

/** The life of a character, from birth to the last of the modules. */
export default function LifePanel() {
  const draft = useCharacterStore((s) => s.draft);
  const { modules, error } = useModules();
  const [id, setId] = useState("");
  const rules = lifePath(draft?.build ?? null);
  if (!draft || !rules) return null;
  const { steps } = bought(draft).life ?? NO_LIFE;
  const talent = talentBefore(draft);

  const blocked = (m: LifePathModule) => {
    const fits =
      m.requires === null ||
      (m.requires === "Awakened" && talent !== null && talent !== "Technomancer") ||
      (m.requires === "Emerged" && talent === "Technomancer") ||
      (m.requires === "Adept" && (talent === "Adept" || talent === "MysticAdept"));
    if (!fits) return t(ONLY[m.requires!]);
    const names = steps.map((s) => s.module.name);
    const repeated = names.some((n, i) => names.indexOf(n) !== i);
    return names.includes(m.name) && repeated ? t("only one can be taken twice") : "";
  };
  const picked = modules.find((m) => m.id === id);
  const setSteps = (next: (steps: LifeStep[]) => LifeStep[]) =>
    change((d) => withLife(d, (life) => ({ steps: next(life.steps) })));
  const move = (from: number, to: number) =>
    setSteps((all) => {
      const next = [...all];
      next.splice(to, 0, ...next.splice(from, 1));
      return next;
    });
  const option = (m: LifePathModule) => (
    <option key={m.id} value={m.id} disabled={!!blocked(m)}>
      {name("", m.name)}{blocked(m) && ` (${blocked(m)})`}
    </option>
  );

  return (
    <div>
      <Title>{t("Life Path")}</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        {t("What happened in the character's life gives attributes, skills, knowledge, contacts and nuyen. Karma can raise them further on the other tabs. Choose qualities on their tab first, then say here where they come from.")}
      </p>
      {error && <p className="text-cyber-red text-xs font-mono mb-3">{error}</p>}
      <EarlyLife rules={rules} />
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">
        // {t("Adult life: {taken} of {most} modules", { taken: steps.length, most: rules.modules })}
      </h3>
      <div className="space-y-2">
        {steps.map((step, i) => (
          <LifeStepCard
            key={i}
            step={step}
            index={i}
            last={i === steps.length - 1}
            onChange={(next) => setSteps((all) => all.map((s, n) => (n === i ? { ...s, ...next } : s)))}
            onMove={(to) => move(i, to)}
            onRemove={() => setSteps((all) => all.filter((_, n) => n !== i))}
          />
        ))}
      </div>
      {steps.length < rules.modules && (
        <div className="flex gap-2 mt-2">
          <select aria-label={t("Module to add")} value={id} onChange={(e) => setId(e.target.value)} className={field}>
            <option value="">{t("Choose the next module…")}</option>
            <optgroup label={t("Choices")}>{modules.filter((m) => !m.event).map(option)}</optgroup>
            <optgroup label={t("Events")}>{modules.filter((m) => m.event).map(option)}</optgroup>
          </select>
          <button
            aria-label={t("Add module")}
            disabled={!picked || !!blocked(picked)}
            onClick={() => {
              if (picked) setSteps((all) => [...all, { ...EMPTY, module: picked, picks: picked.choices.map(() => []) }]);
              setId("");
            }}
            className={button}
          >
            {t("Add")}
          </button>
        </div>
      )}
    </div>
  );
}
