import type { Edition, RuleFact } from "../../store/types";
import { field } from "../sr6/ui";
import useRules, { shown } from "./useRules";
import { t } from "../../lang";

type Rules = Record<string, number>;

const without = (rules: Rules, rule: string): Rules =>
  Object.fromEntries(Object.entries(rules).filter(([name]) => name !== rule));

/** The numbers and yes-or-no rules, in groups. `value` has only what is changed. */
export default function RuleList({ edition, value, onChange }: {
  edition: Edition;
  value: Rules;
  onChange: (value: Rules) => void;
}) {
  const [facts, error] = useRules(edition);
  if (error) return <p className="text-xs text-cyber-red">{error}</p>;
  if (facts.length === 0) return null;
  const groups = [...new Set(facts.map((f) => f.group))];
  const set = (fact: RuleFact, next: number | null) =>
    onChange(next === null || next === fact.usual ? without(value, fact.rule) : { ...value, [fact.rule]: next });
  return (
    <section>
      <h3 className="text-sm font-mono text-cyber-text mb-2">{t("Rules ({n} changed)", { n: Object.keys(value).length })}</h3>
      {groups.map((group) => {
        const mine = facts.filter((f) => f.group === group);
        const changed = mine.filter((f) => value[f.rule] !== undefined).length;
        return (
          <details key={group} className="border-t border-cyber-border py-1.5">
            <summary className="cursor-pointer text-sm text-cyber-text-dim">
              {t(group)}{changed > 0 && <span className="text-cyber-yellow"> {t("({changed} changed)", { changed })}</span>}
            </summary>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-x-6 gap-y-1.5 py-2 text-xs">
              {mine.map((f) => <RuleRow key={f.rule} fact={f} value={value[f.rule]} onChange={(next) => set(f, next)} />)}
            </div>
          </details>
        );
      })}
    </section>
  );
}

function RuleRow({ fact, value, onChange }: {
  fact: RuleFact;
  value: number | undefined;
  onChange: (value: number | null) => void;
}) {
  const changed = value !== undefined;
  const label = <span className={`flex-1 ${changed ? "text-cyber-yellow" : ""}`}>{t(fact.label)}</span>;
  if (fact.kind === "switch") {
    return (
      <label className="flex items-center gap-2">
        {label}
        <input type="checkbox" checked={(value ?? fact.usual) === 1} onChange={(e) => onChange(e.target.checked ? 1 : 0)} />
      </label>
    );
  }
  return (
    <label className="flex items-center gap-2">
      {label}
      <input
        type="number"
        className={`${field} w-24 text-right`}
        min={fact.min}
        max={fact.max}
        // Empty: as the rulebook has it.
        value={value ?? ""}
        placeholder={fact.usual === null ? t("as built") : shown(fact, fact.usual)}
        onChange={(e) => onChange(e.target.value === "" ? null : Math.trunc(Number(e.target.value)))}
      />
    </label>
  );
}
