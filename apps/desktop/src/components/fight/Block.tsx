import { dicePool, withAttribute, withRank } from "../../fight";
import type { Edition, Opponent } from "../../store/types";
import { attributeShown, field, RemoveButton } from "../sr6/ui";
import { k, name, t } from "../../lang";
import { Check } from "../magic/parts";
import { useScene } from "../../store/scene";
import { kindOf } from "../../surroundings";
import { modifierShown } from "../place/Why";
import { Count, small } from "./parts";

const CODES = [
  ["BOD", "body"], ["AGI", "agility"], ["REA", "reaction"], ["STR", "strength"], ["WIL", "willpower"],
  ["LOG", "logic"], ["INT", "intuition"], ["CHA", "charisma"], ["MAG", "magic"], ["RES", "resonance"],
] as const;

/** Labels that the books print, and nothing else here has. */
const LABELS: Record<string, string> = {
  "Astral Initiative/IP": k("Astral Initiative and passes"),
  "Astral Initiative": k("Astral Initiative"),
  "Matrix Initiative": k("Matrix Initiative"),
  "Matrix Initiative (Hot Sim)": k("Matrix Initiative (hot sim)"),
  "Knowledge Skills": k("Knowledge skills"),
  "Initiate Grade": k("Initiate grade"),
  "Initiate Level": k("Initiate grade"),
};
const labelled = (label: string) => t(LABELS[label] ?? label);

export const blank = (edition: Edition): Opponent => ({
  id: "", name: "", category: "", source: "", page: "", rating: 0, lieutenant: false,
  attributes: CODES.slice(0, 8).map(([code]) => ({ code, natural: 3, value: 3 })),
  essence: "6", initiative: 6, dice: 1, boxes: 10, armor: edition === "SR4" ? null : 0,
  limits: "", movement: "", skills: [], lines: [{ label: "Notes", texts: [""] }],
});

const armorLabel = (edition: Edition) => (edition === "SR6" ? t("Defense Rating") : t("Armor"));

/** The stat block of someone in the fight, with the dice of each skill. */
export function BlockShown({ edition, block }: { edition: Edition; block: Opponent }) {
  const scene = useScene();
  const reasons = [...new Set(block.skills.flatMap((s) => scene.all(kindOf(s)).map(modifierShown)))];
  return (
    <div className="space-y-1 text-xs">
      <div className="flex flex-wrap gap-x-2 font-mono">
        {block.attributes.map((a) => <span key={a.code}><span className="text-cyber-blue">{t(a.code)}</span> {a.value}</span>)}
        {block.armor !== null && <span>{armorLabel(edition)} {block.armor}</span>}
        {block.essence && <span>{t("Essence")} {block.essence}</span>}
      </div>
      {block.limits && <p><span className="text-cyber-text-dim">{t("Limits")}:</span> {block.limits}</p>}
      {block.movement && <p><span className="text-cyber-text-dim">{t("Movement")}:</span> {block.movement}</p>}
      <div className="flex flex-wrap gap-x-3" data-skills>
        {block.skills.map((s, i) => {
          const own = dicePool(block, s);
          const more = scene.dice(kindOf(s));
          const dice = own === null ? null : Math.max(0, own + more);
          return (
            <span key={i}>
              {name("skills/skills", s.name)}{s.group && ` (${t("group")})`}{s.note && ` (${s.note})`}{" "}
              <span className={`font-mono ${more === 0 ? "text-cyber-green" : "text-cyber-yellow"}`}>{dice === null ? t("rating {n}", { n: s.rating }) : t("{n} dice", { n: dice })}</span>
            </span>
          );
        })}
      </div>
      {reasons.length > 0 && <p data-why="skills" className="font-mono text-cyber-yellow">{reasons.join(" · ")}</p>}
      {block.lines.filter((l) => l.texts.some((x) => x.trim())).map((l) => (
        <div key={l.label}>
          <span className="text-cyber-text-dim">{labelled(l.label)}:</span>{" "}
          {l.texts.length === 1 ? l.texts[0] : <ul className="pl-3">{l.texts.map((x, i) => <li key={i} className="break-words">{x}</li>)}</ul>}
        </div>
      ))}
      {block.source && <p className={small}>{t("{book}, p. {page}", { book: name("books/books", block.source), page: block.page })}</p>}
    </div>
  );
}

const text = "bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-xs text-cyber-text w-full";

/** `fighting`: name, group and rating are settled. */
export function BlockEditor({ edition, block, fighting = false, onChange }: { edition: Edition; block: Opponent; fighting?: boolean; onChange: (block: Opponent) => void }) {
  const set = (part: Partial<Opponent>) => onChange({ ...block, ...part });
  const skill = (at: number, part: Partial<Opponent["skills"][number]>) =>
    set({ skills: block.skills.map((s, i) => (i === at ? { ...s, ...part } : s)) });
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-3">
        {!fighting && <>
        <label className={`${small} flex flex-col gap-1 flex-1 min-w-40`}>
          {t("Name")}
          <input value={block.name} onChange={(e) => set({ name: e.target.value })} placeholder={t("Name of the opponent")} className={`${field} w-full`} />
        </label>
        <label className={`${small} flex flex-col gap-1 flex-1 min-w-40`}>
          {t("Belongs to")}
          <input value={block.category} onChange={(e) => set({ category: e.target.value })} placeholder={t("Name of the group")} className={`${field} w-full`} />
        </label>
        <Count label={t("Professional Rating")} value={block.rating} most={12} onChange={(rating) => onChange(withRank(edition, block, { rating }))} />
        </>}
        <Check checked={block.lieutenant} onChange={(lieutenant) => onChange(withRank(edition, block, { lieutenant }))}>{t("Lieutenant")}</Check>
      </div>
      <div className="flex flex-wrap items-end gap-2">
        {CODES.map(([code, attribute]) => (
          <Count key={code} label={attributeShown(attribute)} value={block.attributes.find((a) => a.code === code)?.value ?? 0} most={40}
            onChange={(value) => onChange(withAttribute(edition, block, code, value))} />
        ))}
      </div>
      <div className="flex flex-wrap items-end gap-3">
        <Count label={t("Initiative")} value={block.initiative} onChange={(initiative) => set({ initiative })} />
        <Count label={edition === "SR4" ? t("Initiative Passes") : t("Initiative Dice")} value={block.dice} least={1} most={edition === "SR4" ? 4 : 5} onChange={(dice) => set({ dice })} />
        <Count label={t("Damage boxes")} value={block.boxes} least={1} onChange={(boxes) => set({ boxes })} />
        {block.armor !== null && <Count label={armorLabel(edition)} value={block.armor} onChange={(armor) => set({ armor })} />}
      </div>
      <div className="space-y-1">
        <p className={small}>{t("Skills")}</p>
        <div className="flex flex-wrap gap-2">
          {block.skills.map((s, i) => (
            <span key={i} className="flex items-center gap-1 text-xs">
              {name("skills/skills", s.name)}{s.group && ` (${t("group")})`}{s.note && ` (${s.note})`}
              <input type="number" aria-label={t("Rating of {name}", { name: name("skills/skills", s.name) })} min={0} max={30} value={s.rating}
                onChange={(e) => skill(i, { natural: 0, rating: Math.min(30, Math.max(0, Math.trunc(Number(e.target.value)) || 0)) })} className={`${field} w-14`} />
              <RemoveButton name={name("skills/skills", s.name)} onClick={() => set({ skills: block.skills.filter((_, j) => j !== i) })} />
            </span>
          ))}
          <NewSkill onAdd={(added) => set({ skills: [...block.skills, added] })} />
        </div>
      </div>
      {block.lines.map((l, i) => (
        <label key={l.label} className={`${small} block space-y-1`}>
          {labelled(l.label)}
          <textarea rows={Math.min(6, l.texts.length)} value={l.texts.join("\n")} aria-label={labelled(l.label)} className={text}
            onChange={(e) => set({ lines: block.lines.map((old, j) => (j === i ? { ...old, texts: e.target.value.split("\n") } : old)) })} />
        </label>
      ))}
    </div>
  );
}

/** Skills that are made up need their attribute, or there would be no dice. */
function NewSkill({ onAdd }: { onAdd: (skill: Opponent["skills"][number]) => void }) {
  const add = (form: HTMLFormElement) => {
    const data = new FormData(form);
    const skill = String(data.get("skill")).trim();
    if (!skill) return;
    onAdd({ name: skill, group: false, rating: 1, note: "", attribute: String(data.get("attribute")) });
    form.reset();
  };
  return (
    <form className="flex items-center gap-1" onSubmit={(e) => { e.preventDefault(); add(e.currentTarget); }}>
      <input name="skill" placeholder={t("Another skill")} className={`${field} w-32 text-xs`} />
      <select name="attribute" aria-label={t("Attribute of the skill")} className={`${field} text-xs`}>
        {CODES.map(([code]) => <option key={code} value={code}>{t(code)}</option>)}
      </select>
      <button type="submit" aria-label={t("Add the skill")} className="px-2 text-cyber-green">+</button>
    </form>
  );
}
