import { About } from "../BookText";
import { useCharacterStore } from "../../store/characterStore";
import { learnable } from "../../store/sr6Draft";
import type { LifeAny, LifeChoice, LifePick, LifeStep } from "../../store/types";
import Suggest from "../Suggest";
import ContactShares from "./ContactShares";
import LifeQualities from "./LifeQualities";
import { attributeShown, button, field, pageShown, RemoveButton } from "./ui";
import { name, num, t } from "../../lang";

const PHYSICAL = ["body", "agility", "reaction", "strength"];
const MENTAL = ["willpower", "logic", "intuition", "charisma"];
const SPECIAL = ["edge", "magic", "resonance"];

function label(pick: LifePick): string {
  if ("attribute" in pick) return attributeShown(pick.attribute);
  if ("skill" in pick) return name("skills/skills", pick.skill);
  return `${num(pick.nuyen)}¥`;
}

const same = (a: LifePick, b: LifePick) => JSON.stringify(a) === JSON.stringify(b);

/** Everything that a choice offers this character. */
function useOffers(): (choice: LifeChoice) => LifePick[] {
  const draft = useCharacterStore((s) => s.draft);
  const skills = useCharacterStore((s) => s.learning?.skills) ?? [];
  const drain = useCharacterStore((s) => s.life?.drain_attribute);
  const has = (name: string) => draft?.attributes[name as "magic"] != null;
  const attributes = (names: string[]) => names.filter(has).map((attribute) => ({ attribute }));
  const open = (name: string) => skills.some((s) => s.name === name && learnable(s));
  const any: Record<LifeAny, () => LifePick[]> = {
    skill: () => skills.map((s) => ({ skill: s.name })),
    attribute: () => attributes([...PHYSICAL, ...MENTAL]),
    physical: () => attributes(PHYSICAL),
    mental: () => attributes(MENTAL),
    special: () => attributes(SPECIAL),
    drain: () => (drain ? attributes([drain]) : []),
  };
  return (choice) =>
    choice.options
      .flatMap((o) => (typeof o === "string" ? any[o]() : [o]))
      .filter((p) => !("attribute" in p) || has(p.attribute))
      .filter((p) => !("skill" in p) || open(p.skill));
}

/** Whether so much more is above the highest it can start at. */
function useTooHigh(): (pick: LifePick, bonus: number) => boolean {
  const draft = useCharacterStore((s) => s.draft);
  const learning = useCharacterStore((s) => s.learning);
  return (pick, bonus) => {
    if ("nuyen" in pick || !draft) return false;
    if ("skill" in pick) {
      const most = learning?.skills.find((s) => s.name === pick.skill)?.most ?? Infinity;
      return (draft.skills.find((s) => s.name === pick.skill)?.rating ?? 0) + bonus > most;
    }
    const most = learning?.attributes.find((a) => a.name === pick.attribute)?.most ?? Infinity;
    return (draft.attributes[pick.attribute as "body"] ?? 0) + bonus > most;
  };
}

/** One module of the adult life, and what was chosen in it. */
export default function LifeStepCard({ step, index, last, onChange, onMove, onRemove }: {
  step: LifeStep;
  index: number;
  last: boolean;
  onChange: (next: Partial<LifeStep>) => void;
  onMove: (to: number) => void;
  onRemove: () => void;
}) {
  const offers = useOffers();
  const tooHigh = useTooHigh();
  const { module: m, picks } = step;
  const place = t("module {n}", { n: index + 1 });

  const setPick = (choice: number, slot: number, value: string) => {
    const chosen = [...(picks[choice] ?? [])];
    if (value) chosen[Math.min(slot, chosen.length)] = JSON.parse(value) as LifePick;
    else chosen.splice(slot, 1);
    onChange({ picks: m.choices.map((_, i) => (i === choice ? chosen : picks[i] ?? [])) });
  };
  const slot = (choice: LifeChoice, c: number, n: number) => {
    const chosen = picks[c]?.[n];
    const taken = (p: LifePick) =>
      (picks[c] ?? []).some((o, i) => i !== n && same(o, p)) ||
      (choice.other && picks.some((all, i) => i !== c && all.some((o) => same(o, p))));
    const options = offers(choice);
    const shown = chosen && !options.some((o) => same(o, chosen)) ? [...options, chosen] : options;
    return (
      <select
        key={`${c}-${n}`}
        aria-label={t("Choice {n} of {place}", { n: `${c + 1}${choice.choose > 1 ? `.${n + 1}` : ""}`, place })}
        value={chosen ? JSON.stringify(shown.find((o) => same(o, chosen))) : ""}
        onChange={(e) => setPick(c, n, e.target.value)}
        className={field}
      >
        <option value="">{t("+{bonus} to…", { bonus: choice.bonus })}</option>
        {shown.map((o) => (
          <option key={label(o)} value={JSON.stringify(o)} disabled={taken(o) || (!(chosen && same(o, chosen)) && tooHigh(o, choice.bonus))}>
            {label(o)}{!("nuyen" in o) && ` +${choice.bonus}`}
          </option>
        ))}
      </select>
    );
  };

  const known = m.knowledge + m.languages;
  const setKnown = (n: number, next: Partial<LifeStep["knowledge"][number]>) => {
    const all = [...step.knowledge];
    // A module that asks for a language has only that.
    const old = all[n] ?? { name: "", language: n >= m.knowledge };
    all[Math.min(n, all.length)] = { ...old, ...next };
    onChange({ knowledge: all });
  };
  const learned = (n: number) => {
    const k = step.knowledge[n];
    return (
      <span key={n} className="flex items-center gap-2 min-w-[22rem]">
        <Suggest
          value={k?.name ?? ""} onChange={(name) => setKnown(n, { name })}
          options={k?.language ? [] : m.knowledge_suggestions}
          placeholder={n >= m.knowledge ? t("Language") : t("Knowledge or language, {place}", { place })}
        />
        {n < m.knowledge && (
          <label className="flex items-center gap-1 text-xs text-cyber-text-dim">
            <input
              type="checkbox" aria-label={t("Language, {place}", { place })} checked={k?.language ?? false}
              onChange={(e) => setKnown(n, { language: e.target.checked })}
            />
            {t("language")}
          </label>
        )}
        {k && <RemoveButton name={t("knowledge from {place}", { place })} onClick={() => onChange({ knowledge: step.knowledge.filter((_, i) => i !== n) })} />}
      </span>
    );
  };
  const line = "flex flex-wrap items-center gap-2";

  return (
    <div className="bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm space-y-2">
      <div className={line}>
        <span className="text-cyber-heading font-semibold">{index + 1}. {name("", m.name)}<About of={{ kinds: "lifemodules/modules", name: m.name, source: m.source }} /></span>
        <span className="text-xs font-mono text-cyber-text-dim">
          {m.source} {pageShown(m.page)}{m.nuyen > 0 && ` · ${num(m.nuyen)}¥`}
          {m.preceded_by.length > 0 && ` · ${t("usually after {modules}", { modules: m.preceded_by.map((before) => name("", before)).join(t(" or ")) })}`}
        </span>
        <span className="ml-auto flex items-center gap-2">
          <button aria-label={t("Earlier: {place}", { place })} disabled={index === 0} onClick={() => onMove(index - 1)} className={button}>{t("Earlier")}</button>
          <button aria-label={t("Later: {place}", { place })} disabled={last} onClick={() => onMove(index + 1)} className={button}>{t("Later")}</button>
          <RemoveButton name={place} onClick={onRemove} />
        </span>
      </div>
      <div className={line}>
        {m.choices.flatMap((choice, c) => Array.from({ length: choice.choose }, (_, n) => slot(choice, c, n)))}
        {m.alignments.length > 0 && (
          <select
            aria-label={t("Alignment of {place}", { place })} value={step.alignment}
            onChange={(e) => onChange({ alignment: e.target.value })} className={field}
          >
            <option value="">{t("Alignment…")}</option>
            {m.alignments.map((a) => <option key={a} value={a}>{name("", a)}</option>)}
          </select>
        )}
      </div>
      {known > 0 && <div className={line}>{Array.from({ length: Math.min(known, step.knowledge.length + 1) }, (_, n) => learned(n))}</div>}
      <ContactShares
        place={place} shares={step.contacts} points={m.contact_points} types={m.contact_types} event={m.event}
        onChange={(contacts) => onChange({ contacts })}
      />
      {m.quality_types.length > 0 && (
        <LifeQualities
          place={place} names={step.qualities} most={1} types={m.quality_types}
          onChange={(qualities) => onChange({ qualities })}
        />
      )}
      {m.martial_arts && (
        <Later label={t("Martial arts to buy")} value={step.martial_arts} onChange={(martial_arts) => onChange({ martial_arts })} />
      )}
      {m.quality_path && (
        <p className="text-xs text-cyber-text-dim">
          {t("The quality path {quality_path} can start here. Add its first quality under Qualities: it doesn't count towards the six that you can start with.", { quality_path: name("", m.quality_path) })}
        </p>
      )}
    </div>
  );
}

/** Something that is kept, but not applied. */
function Later({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return (
    <label className="flex items-center gap-2 text-xs text-cyber-text-dim">
      {label}
      <input aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} className={field} />
      <span className="text-cyber-yellow">{t("Kept as a note: the app doesn't apply it.")}</span>
    </label>
  );
}
