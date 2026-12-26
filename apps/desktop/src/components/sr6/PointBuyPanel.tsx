import { useCharacterStore } from "../../store/characterStore";
import { bought, price, withBought } from "../../store/sr6Draft";
import { talentBefore } from "../../store/sr6Qualities";
import type { Sr6PointBuy, Sr6Pool } from "../../store/types";
import TalentPicker from "./TalentPicker";
import { change, row, Stepper, Title } from "./ui";
import { num, t, tn, within } from "../../lang";

/** What character points go to. Attributes and skills are raised on their own tabs. */
export default function PointBuyPanel({ rules }: { rules: Sr6PointBuy }) {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  if (!draft) return null;
  const used = (key: string) => budget.find((b) => b.key === key)?.spent ?? 0;
  const talent = draft.magic_tradition;
  const first = talentBefore(draft);
  const powers = first === "Adept" ? rules.power_cost : first === "MysticAdept" ? rules.mystic_power_cost : 0;
  const points = draft.purchases.power_points ?? 0;
  const magic = draft.attributes.magic ?? 0;
  const { nuyen, learned } = bought(draft);
  const learns = first !== "Adept" && talent !== null && talent !== "Adept" && talent !== "AspectedConjuring";
  const known = draft.spells.length + draft.complex_forms.length;
  const technomancer = talent === "Technomancer";

  const pool = (name: string, key: string, pool: Sr6Pool, where: string) => (
    <div className={row}>
      <span className="w-40 text-cyber-text">{name}</span>
      <span className="font-mono text-cyber-blue">{used(key)}</span>
      <span className="text-xs text-cyber-text-dim">
        {t("{free} free, up to {more} more for {cost} points each. Use them under {where}.", { free: pool.free, more: pool.more, cost: pool.cost, where })}
      </span>
      <Cost points={price(pool, used(key))} />
    </div>
  );

  return (
    <div>
      <Title>{t("Character Points")}</Title>
      <p className="text-sm text-cyber-text-dim">
        {t("{used} of {points} used. None can be left over. Karma pays for the metatype, qualities and whatever you add at the end.", { used: used("points"), points: rules.points })}
      </p>
      <TalentPicker mundane />
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// {t("Points")}</h3>
      <div className="space-y-1">
        {first && (
          <div className={row}>
            <span className="w-40 text-cyber-text">{t("Talent")}</span>
            <Cost points={rules.talent_cost} />
          </div>
        )}
        {pool(t("Attribute points"), "attributes", rules.attributes, t("Attributes"))}
        {pool(t("Adjustment points"), "adjustment", rules.adjustment, t("Attributes"))}
        {pool(t("Skill points"), "skills", rules.skills, t("Skills"))}
        <div className={row}>
          <span className="w-40 text-cyber-text">{t("Nuyen")}</span>
          <span className="font-mono text-cyber-blue">{num(rules.free_nuyen + nuyen * rules.nuyen_step)}¥</span>
          <Stepper
            name={within(t("Nuyen"))} unit={`× ${num(rules.nuyen_step)}¥`} value={nuyen} canRaise={nuyen < rules.nuyen.more}
            onChange={(by) => change((d) => withBought(d, { nuyen: nuyen + by }))}
          />
          <Cost points={price(rules.nuyen, nuyen)} />
        </div>
        {powers > 0 && (
          <div className={row}>
            <span className="w-40 text-cyber-text">{t("Power points")}</span>
            <Stepper
              name={within(t("Power points"))} unit={t("of {magic}", { magic })} value={points} canRaise={points < magic}
              onChange={(by) => change((d) => ({ ...d, purchases: { ...d.purchases, power_points: points + by } }))}
            />
            <span className="text-xs text-cyber-text-dim">{t("{cost} points each, at most as many as your Magic.", { cost: powers })}</span>
            <Cost points={points * powers} />
          </div>
        )}
        {learns && (
          <div className={row}>
            <span className="w-40 text-cyber-text">{t("Paid with points")}</span>
            <Stepper
              name={technomancer ? t("complex forms") : t("spells or rituals")}
              unit={technomancer ? t("of {known} complex forms", { known }) : t("of {known} spells or rituals", { known })}
              value={learned} canRaise={learned < known}
              onChange={(by) => change((d) => withBought(d, { learned: learned + by }))}
            />
            <span className="text-xs text-cyber-text-dim">
              {t("{cost} points each. The others cost karma. Choose them under Magic.", { cost: rules.learned_cost })}
            </span>
            <Cost points={learned * rules.learned_cost} />
          </div>
        )}
      </div>
    </div>
  );
}

function Cost({ points }: { points: number }) {
  return <span className="ml-auto font-mono text-xs text-cyber-text-dim">{tn(points, "{n} point", "{n} points")}</span>;
}
