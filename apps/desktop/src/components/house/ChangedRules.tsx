import { t } from "../../lang";
import type { Edition } from "../../store/types";
import useRules, { shown } from "./useRules";

/** What differs from the rulebook, in words. */
export default function ChangedRules({ edition, rules }: { edition: Edition; rules: Record<string, number> }) {
  const [facts, error] = useRules(edition);
  const changed = facts.filter((f) => rules[f.rule] !== undefined);
  if (error) return <p className="text-xs text-cyber-red mt-2">{error}</p>;
  if (changed.length === 0) return null;
  return (
    <ul aria-label={t("Changed rules")} className="mt-2 text-xs text-cyber-text-dim space-y-0.5">
      {changed.map((f) => (
        <li key={f.rule}>
          {t(f.label)}: <span className="text-cyber-text">{shown(f, rules[f.rule])}</span>
          {f.usual !== null && ` (${t("usually {value}", { value: shown(f, f.usual) })})`}
        </li>
      ))}
    </ul>
  );
}
