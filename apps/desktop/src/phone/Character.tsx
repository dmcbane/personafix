import type { ReactNode } from "react";
import { initiativeShown, metatypeLabel, qualityShown, skillShown } from "../store/helpers";
import { inForm, monitors } from "../store/initiative";
import type { ComputedCharacter } from "../store/types";
import StatBox from "../components/SavedCharacterView/StatBox";
import Unapplied from "../components/Unapplied";
import { weaponNumbers, weaponShown } from "../components/weaponNumbers";
import { codes, num, t } from "../lang";

const ATTRIBUTES = [
  ["BOD", "body"], ["AGI", "agility"], ["REA", "reaction"], ["STR", "strength"],
  ["WIL", "willpower"], ["LOG", "logic"], ["INT", "intuition"], ["CHA", "charisma"], ["EDG", "edge"],
] as const;

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-6">
      <h2 className="mb-2 font-mono font-semibold text-cyber-heading">{title}</h2>
      {children}
    </section>
  );
}

function Line({ name, value, more }: { name: string; value: string | number; more?: string }) {
  return (
    <li className="py-2 border-b border-cyber-border">
      <div className="flex gap-3">
        <span className="flex-1 min-w-0 break-words">{name}</span>
        <span className="font-mono text-cyber-green">{value}</span>
      </div>
      {more && <p className="text-xs text-cyber-text-dim break-words">{more}</p>}
    </li>
  );
}

/** A character to read. Nothing here changes it. */
export default function Character({ saved: whole }: { saved: ComputedCharacter }) {
  const saved = inForm(whole);
  const { base, computed_attributes: now, condition } = saved;
  const { physical, stun } = monitors(saved);
  const weapons = saved.sr6
    ? saved.sr6.weapons.map((w) => ({ id: w.id + w.name, name: w.id ? weaponShown(w.name) : t(w.name), pool: w.pool, more: `${t("Damage")} ${codes("damage", w.damage)}` }))
    : saved.arms.weapons.map((w) => ({ id: w.id + w.name, name: weaponShown(w.name), pool: w.pool, more: weaponNumbers(w).map(([label, value]) => `${t(label)} ${value}`).join(" · ") }));
  const skills = saved.pools.skills.filter((s) => s.rating > 0 && s.pool !== null);
  return (
    <article>
      <h1 className="text-2xl font-bold text-cyber-heading break-words">{base.name}</h1>
      <p className="text-sm font-mono text-cyber-text-dim">{base.edition} · {metatypeLabel(base.metatype, base.racial_limits?.metavariant)}</p>
      <p className="mt-3 text-xs text-cyber-yellow">{t("The game data isn't on this phone, so some numbers and texts are missing.")}</p>
      <Section title={t("Attributes")}>
        <div className="grid grid-cols-3 gap-2">
          {ATTRIBUTES.map(([label, field]) => <StatBox key={label} label={t(label)} value={now[field]} />)}
          {now.magic !== null && <StatBox label={t("MAG")} value={now.magic} accent="purple" />}
          {now.resonance !== null && <StatBox label={t("RES")} value={now.resonance} accent="blue" />}
        </div>
      </Section>
      <Section title={t("Condition")}>
        <div className="grid grid-cols-2 gap-2">
          <StatBox label={t("Physical")} value={`${condition.physical}/${physical}`} />
          <StatBox label={t("Stun")} value={`${condition.stun}/${stun}`} />
          <StatBox label={t("Initiative")} value={initiativeShown(base.edition, saved.initiative, saved.initiative_dice)} />
          <StatBox label={t("Nuyen")} value={`${num(saved.nuyen)}¥`} />
        </div>
      </Section>
      {weapons.length > 0 && (
        <Section title={t("Weapons")}>
          <ul>{weapons.map((w) => <Line key={w.id} name={w.name} value={w.pool ?? "–"} more={w.more} />)}</ul>
        </Section>
      )}
      {skills.length > 0 && (
        <Section title={t("Skills")}>
          <ul>{skills.map((s) => <Line key={s.name} name={skillShown(s.name)} value={s.pool ?? "–"} more={s.specializations.map((x) => skillShown(x.name)).join(", ")} />)}</ul>
        </Section>
      )}
      {base.qualities.length > 0 && (
        <Section title={t("Qualities")}>
          <ul>{base.qualities.map((q) => <li key={q.id} className="py-2 border-b border-cyber-border break-words">{qualityShown(q)}</li>)}</ul>
        </Section>
      )}
      <Unapplied unapplied={saved.unapplied} />
    </article>
  );
}
