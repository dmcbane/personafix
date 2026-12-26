import { useCharacterStore } from "../../store/characterStore";
import { bought, learnable, NO_LIFE, withLife } from "../../store/sr6Draft";
import type { LifeMove, Sr6Life, Sr6LifePath } from "../../store/types";
import ContactShares from "./ContactShares";
import LifeQualities from "./LifeQualities";
import TalentPicker from "./TalentPicker";
import { attributeShown, box, change, field, row } from "./ui";
import { name as shown, num, t } from "../../lang";

const ATTRIBUTES = ["body", "agility", "reaction", "strength", "willpower", "logic", "intuition", "charisma"];

/** Birth, childhood and coming of age. */
export default function EarlyLife({ rules }: { rules: Sr6LifePath }) {
  const draft = useCharacterStore((s) => s.draft);
  const result = useCharacterStore((s) => s.life);
  const skills = useCharacterStore((s) => s.learning?.skills) ?? [];
  if (!draft) return null;
  const life = bought(draft).life ?? NO_LIFE;
  const set = (next: Partial<Sr6Life>) => change((d) => withLife(d, () => next));
  const setQualities = (part: number) => (names: string[]) =>
    change((d) => withLife(d, (l) => ({ early_qualities: l.early_qualities.map((q, i) => (i === part ? names : q)) })));

  const highest = (name: string) => draft.racial_limits?.[name as "body"][1] ?? 6;
  const start = highest(life.best_attribute || "body") > 6 ? rules.high_attribute_start : rules.attribute_start;
  const over = life.best_attribute !== "" && start + rules.best_attribute > highest(life.best_attribute);

  const text = (label: string, value: string, name: "nationality" | "native_language" | "home") => (
    <label className="flex items-center gap-2 text-xs text-cyber-text-dim">
      {label}
      <input aria-label={label} value={value} onChange={(e) => set({ [name]: e.target.value })} className={field} />
    </label>
  );
  const pick = (label: string, value: string, options: string[], onPick: (value: string) => void) => (
    <label className="flex items-center gap-2 text-xs text-cyber-text-dim">
      {label}
      <select aria-label={label} value={value} onChange={(e) => onPick(e.target.value)} className={field}>
        <option value="">{t("Choose…")}</option>
        {options.map((o) => <option key={o} value={o}>{ATTRIBUTES.includes(o) ? attributeShown(o) : shown("skills/skills", o)}</option>)}
      </select>
    </label>
  );
  const toggle = (skill: string) =>
    change((d) => withLife(d, ({ childhood_skills: all }) => ({
      childhood_skills: all.includes(skill) ? all.filter((s) => s !== skill) : [...all, skill],
    })));
  const moved = (labels: { text: string; lower: string; raise: string }, value: LifeMove | null, options: string[], name: "attribute_moved" | "skill_moved") => (
    <div className={row}>
      <span className="text-xs text-cyber-text-dim">{labels.text}</span>
      {pick(labels.lower, value?.from ?? "", options, (from) => set({ [name]: from ? { from, to: value?.to ?? "" } : null }))}
      {value && pick(labels.raise, value.to, options, (to) => set({ [name]: { ...value, to } }))}
    </div>
  );
  const heading = "text-base font-semibold text-cyber-heading font-mono mt-6 mb-2";

  return (
    <>
      <TalentPicker mundane />
      <h3 className={heading}>// {t("Birth")}</h3>
      <div className={row}>
        {text(t("Nationality"), life.nationality, "nationality")}
        {text(t("Native language"), life.native_language, "native_language")}
        <LifeQualities place={t("birth")} names={life.early_qualities[0]} most={2} onChange={setQualities(0)} />
      </div>
      <h3 className={heading}>// {t("Growing up")}</h3>
      <div className={row}>
        <span className="text-xs text-cyber-text-dim">
          {t("{chosen} of {most} skills at rank {rank}:", { chosen: life.childhood_skills.length, most: rules.childhood_picks, rank: rules.childhood_rank })}
        </span>
        {rules.childhood_skills.map((s) => (
          <button
            key={s}
            aria-label={t("Childhood: {name}", { name: shown("skills/skills", s) })}
            disabled={!life.childhood_skills.includes(s) && life.childhood_skills.length >= rules.childhood_picks}
            onClick={() => toggle(s)}
            className={`${box(life.childhood_skills.includes(s))} disabled:opacity-30`}
          >
            {shown("skills/skills", s)}
          </button>
        ))}
        {text(t("Grew up in"), life.home, "home")}
        <LifeQualities place={t("growing up")} names={life.early_qualities[1]} most={2} onChange={setQualities(1)} />
      </div>
      <h3 className={heading}>// {t("Coming of age: {nuyen}¥", { nuyen: num(rules.nuyen) })}</h3>
      <div className={row}>
        {pick(
          t("Strongest skill, rank {rank}, or {learned} if learned as a child", { rank: rules.strongest_rank, learned: rules.strongest_childhood_rank }),
          life.strongest_skill, skills.filter(learnable).map((s) => s.name), (strongest_skill) => set({ strongest_skill }),
        )}
        {pick(t("Best attribute, +{n}", { n: rules.best_attribute }), life.best_attribute, ATTRIBUTES, (best_attribute) => set({ best_attribute }))}
        {over && pick(
          t("What it has no room for goes to"), life.second_attribute, ATTRIBUTES.filter((a) => a !== life.best_attribute),
          (second_attribute) => set({ second_attribute }),
        )}
        <LifeQualities place={t("coming of age")} names={life.early_qualities[2]} most={2} onChange={setQualities(2)} />
      </div>
      <div className="mt-1">
        <ContactShares
          place={t("coming of age")} shares={life.first_contact} points={rules.contact_points} types={["Any"]} single
          onChange={(first_contact) => set({ first_contact })}
        />
      </div>
      {result?.moves_attribute && moved({
        text: t("No attribute can start at its highest. If one would, move a point."), lower: t("Lower attribute"), raise: t("Raise attribute"),
      }, life.attribute_moved, ATTRIBUTES, "attribute_moved")}
      {result?.moves_skill && moved({
        text: t("No skill can start at its highest. If one would, move a point."), lower: t("Lower skill"), raise: t("Raise skill"),
      }, life.skill_moved, skills.map((s) => s.name), "skill_moved")}
    </>
  );
}
