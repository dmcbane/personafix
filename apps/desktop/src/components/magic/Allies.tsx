import { useState } from "react";
import type { Ally } from "../../store/types";
import { useMagicOwner } from "./owner";
import { Block, Button, canPay, Count, FIELD, forKarma, learnedName, Line, Problem, useAnswer, useNames } from "./parts";
import { name as named, sorted, t } from "../../lang";

const POWER = "critterpowers/powers";
const SKILL = "skills/skills";
const SPELL = "spells/spells";
/** What an ally may need to use its powers, whether its conjurer knows it or not. */
const NEEDED = ["Counterspelling", "Exotic Ranged Weapon", "Flight"];
const NEVER = ["Banishing", "Binding", "Summoning"];

/** With what it is for, if that is said. */
function powerName(english: string): string {
  const [, of, choice] = /^(.+?) \((.+)\)$/.exec(english) ?? [];
  return of ? learnedName(POWER, of, choice) : named(POWER, english);
}

/** Ally spirits: Street Magic p. 103-105, Street Grimoire p. 200-202. */
export default function Allies() {
  const { character, magic, busy, bindAlly, loseAlly } = useMagicOwner();
  const [plan, setPlan] = useState<Ally | null>(null);
  const mine = character.purchases?.allies ?? [];
  const rules = magic.allies;
  if (!rules || !bindAlly || (!rules.can && mine.length === 0)) return null;
  const fresh = (): Ally => ({ id: crypto.randomUUID(), name: "", force: 1, edge: character.attributes.edge, way: rules.ways[0], forms: 0, powers: [], skills: [], spells: [] });
  return (
    <Block title={t("Ally spirits")}>
      {mine.map((a) => (
        <div key={a.id} data-ally>
          <Line name={a.name} details={`${t("Force {n}", { n: a.force })} · ${named(POWER, a.way)} · ${t("attributes {n}, Edge {edge}", { n: a.force, edge: a.edge })}`}>
            {rules.can && <Button label={t("Change {name}", { name: a.name })} disabled={busy} onClick={() => setPlan(a)}>{t("Change it")}</Button>}
            <Button label={t("Lose {name}", { name: a.name })} disabled={busy} onClick={() => loseAlly(a)}>{t("It is gone")}</Button>
          </Line>
          <p className="mb-2 ml-3 text-xs text-cyber-text-dim">
            {[...rules.powers, ...a.powers].map(powerName).join(", ")} · {[...rules.skills, ...a.skills].map((s) => named(SKILL, s)).join(", ")}
            {a.spells.length > 0 && ` · ${a.spells.map((s) => named(SPELL, s.name)).join(", ")}`}
          </p>
        </div>
      ))}
      {plan ? (
        <Plan key={plan.id} before={mine.find((a) => a.id === plan.id) ?? null} plan={plan} setPlan={setPlan} />
      ) : (
        rules.can && <Button label={t("Plan an ally spirit")} disabled={busy} onClick={() => setPlan(fresh())}>{t("Plan an ally spirit")}</Button>
      )}
    </Block>
  );
}

function Plan({ before, plan, setPlan }: { before: Ally | null; plan: Ally; setPlan: (plan: Ally | null) => void }) {
  const { character, magic, karma, busy, bindAlly } = useMagicOwner();
  const [use, setUse] = useState("");
  const { edition } = character;
  const rules = magic.allies!;
  const price = useAnswer<number>("price_ally", { edition, before, ally: plan });
  const powers = useAnswer<string[]>("list_spirit_powers", { edition, spirits: magic.spirits.map((s) => s.name) });
  const spells = useNames(edition, SPELL);
  const set = (part: Partial<Ally>) => setPlan({ ...plan, ...part });

  const taken = [...rules.powers, ...rules.ways, ...plan.powers];
  const knows = (spell: string) => character.spells.some((s) => s.name === spell);
  const skills = [...new Set([...character.skills.map((s) => s.name), ...NEEDED])].filter((s) => !NEVER.includes(s) && !rules.skills.includes(s) && !plan.skills.includes(s));
  const cost = price.answer;

  const adder = (label: string, options: { value: string; shown: string }[], add: (value: string) => void) => (
    <select aria-label={label} value="" onChange={(e) => e.target.value && add(e.target.value)} className={`${FIELD} max-w-60`}>
      <option value="">{label}</option>
      {sorted(options, (o) => o.shown).map((o) => <option key={o.value} value={o.value}>{o.shown}</option>)}
    </select>
  );
  /** What the ally has already can't be taken away. */
  const chips = (all: string[], old: string[], shown: (one: string) => string, drop: (one: string) => void) =>
    all.map((one) => (
      <Button key={one} label={t("Remove {name}", { name: shown(one) })} disabled={old.includes(one)} onClick={() => drop(one)}>{shown(one)}</Button>
    ));
  return (
    <div className="space-y-2 border border-cyber-border rounded p-3" data-plan-ally>
      <div className="flex flex-wrap items-center gap-3">
        <input type="text" value={plan.name} onChange={(e) => set({ name: e.target.value })} placeholder={t("Name of the ally")} className={FIELD} />
        <Count label={t("Force")} value={plan.force} min={before?.force ?? 1} max={99} onChange={(force) => set({ force })} />
        <select aria-label={t("How it acts in the world")} value={plan.way} disabled={!!before} onChange={(e) => set({ way: e.target.value })} className={FIELD}>
          {rules.ways.map((w) => <option key={w} value={w}>{named(POWER, w)}</option>)}
        </select>
        <Count label={t("More forms")} value={plan.forms} min={before?.forms ?? 0} max={99} onChange={(forms) => set({ forms })} />
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <input type="text" value={use} onChange={(e) => setUse(e.target.value)} placeholder={t("What the next power is for")} className={`${FIELD} w-60`} />
        {adder(t("Add a power"), (powers.answer ?? []).filter((p) => !taken.includes(p)).map((p) => ({ value: p, shown: powerName(p) })), (p) => {
          const power = use.trim() ? `${p} (${use.trim()})` : p;
          if (!plan.powers.includes(power)) set({ powers: [...plan.powers, power] });
          setUse("");
        })}
        {chips(plan.powers, before?.powers ?? [], powerName, (one) => set({ powers: plan.powers.filter((p) => p !== one) }))}
        <span className="text-xs text-cyber-text-dim">{t("With the Force: {n}", { n: plan.force })}</span>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {adder(t("Add a skill"), skills.map((s) => ({ value: s, shown: named(SKILL, s) })), (s) => set({ skills: [...plan.skills, s] }))}
        {chips(plan.skills, before?.skills ?? [], (s) => named(SKILL, s), (one) => set({ skills: plan.skills.filter((s) => s !== one) }))}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {adder(t("Add a spell"), spells.options.filter((o) => !plan.spells.some((s) => s.name === o.name)).map((o) => ({ value: o.name, shown: `${o.shown} (${t("{cost} karma", { cost: knows(o.name) ? 3 : 5 })})` })), (s) => set({ spells: [...plan.spells, { name: s, known: knows(s) }] }))}
        {chips(plan.spells.map((s) => s.name), before?.spells.map((s) => s.name) ?? [], (s) => named(SPELL, s), (one) => set({ spells: plan.spells.filter((s) => s.name !== one) }))}
      </div>
      <Problem text={price.error || powers.error || spells.error} />
      <div className="flex flex-wrap items-center gap-2">
        <Button
          label={t("Bind the ally")}
          disabled={busy || cost === null || (!!before && cost === 0) || !plan.name.trim() || !canPay(karma, cost)}
          onClick={() => {
            bindAlly!({ ...plan, name: plan.name.trim() }, cost ?? 0);
            setPlan(null);
          }}
        >
          {before ? t("The ritual worked") : t("The ally is bound")}{cost !== null && forKarma(karma, cost)}
        </Button>
        <Button onClick={() => setPlan(null)}>{t("Never mind")}</Button>
      </div>
      <p className="text-xs text-cyber-text-dim">
        {t("Its formula takes {n} hits, one day a try. Then it is summoned and bound like a spirit of that Force; the karma is only paid if that works.", { n: 5 * plan.force })}
      </p>
    </div>
  );
}
