import { useCharacterStore } from "../../store/characterStore";
import { bought, price, withBought } from "../../store/sr6Draft";
import { talentBefore } from "../../store/sr6Qualities";
import type { Sr6PointBuy, Sr6Pool } from "../../store/types";
import TalentPicker from "./TalentPicker";
import { change, row, Stepper, Title } from "./ui";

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
  const what = talent === "Technomancer" ? "complex forms" : "spells or rituals";

  const pool = (name: string, key: string, pool: Sr6Pool, where: string) => (
    <div className={row}>
      <span className="w-40 text-cyber-text">{name}</span>
      <span className="font-mono text-cyber-blue">{used(key)}</span>
      <span className="text-xs text-cyber-text-dim">
        {pool.free} free, up to {pool.more} more for {pool.cost} points each. Use them under {where}.
      </span>
      <Cost points={price(pool, used(key))} />
    </div>
  );

  return (
    <div>
      <Title>Character Points</Title>
      <p className="text-sm text-cyber-text-dim">
        {used("points")} of {rules.points} used. None can be left over. Karma pays for the metatype, qualities and
        whatever you add at the end.
      </p>
      <TalentPicker mundane />
      <h3 className="text-base font-semibold text-cyber-heading font-mono mt-6 mb-2">// Points</h3>
      <div className="space-y-1">
        {first && (
          <div className={row}>
            <span className="w-40 text-cyber-text">Talent</span>
            <Cost points={rules.talent_cost} />
          </div>
        )}
        {pool("Attribute points", "attributes", rules.attributes, "Attributes")}
        {pool("Adjustment points", "adjustment", rules.adjustment, "Attributes")}
        {pool("Skill points", "skills", rules.skills, "Skills")}
        <div className={row}>
          <span className="w-40 text-cyber-text">Nuyen</span>
          <span className="font-mono text-cyber-blue">{(rules.free_nuyen + nuyen * rules.nuyen_step).toLocaleString()}¥</span>
          <Stepper
            name="nuyen" unit={`× ${rules.nuyen_step.toLocaleString()}¥`} value={nuyen} canRaise={nuyen < rules.nuyen.more}
            onChange={(by) => change((d) => withBought(d, { nuyen: nuyen + by }))}
          />
          <Cost points={price(rules.nuyen, nuyen)} />
        </div>
        {powers > 0 && (
          <div className={row}>
            <span className="w-40 text-cyber-text">Power points</span>
            <Stepper
              name="power points" unit={`of ${magic}`} value={points} canRaise={points < magic}
              onChange={(by) => change((d) => ({ ...d, purchases: { ...d.purchases, power_points: points + by } }))}
            />
            <span className="text-xs text-cyber-text-dim">{powers} points each, at most as many as your Magic.</span>
            <Cost points={points * powers} />
          </div>
        )}
        {learns && (
          <div className={row}>
            <span className="w-40 text-cyber-text">Paid with points</span>
            <Stepper
              name={what} unit={`of ${known} ${what}`} value={learned} canRaise={learned < known}
              onChange={(by) => change((d) => withBought(d, { learned: learned + by }))}
            />
            <span className="text-xs text-cyber-text-dim">
              {rules.learned_cost} points each. The others cost karma. Choose them under Magic.
            </span>
            <Cost points={learned * rules.learned_cost} />
          </div>
        )}
      </div>
    </div>
  );
}

function Cost({ points }: { points: number }) {
  return <span className="ml-auto font-mono text-xs text-cyber-text-dim">{points} points</span>;
}
