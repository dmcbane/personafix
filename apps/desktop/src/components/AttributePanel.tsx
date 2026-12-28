import { hasRule } from "../store/houseRules";
import { DepthRow } from "./Ai";
import KarmaStepper from "./KarmaStepper";
import SecondMagic from "./SecondMagic";
import {
  useCharacterStore,
  isPointBuy,
  isSr4Priority,
  ATTRIBUTE_NAMES,
  startingMagic,
  type AttributeName,
} from "../store/characterStore";
import { k, rich, t } from "../lang";

const ATTR_LABELS: Record<AttributeName, string> = {
  body: k("BOD"),
  agility: k("AGI"),
  reaction: k("REA"),
  strength: k("STR"),
  willpower: k("WIL"),
  logic: k("LOG"),
  intuition: k("INT"),
  charisma: k("CHA"),
  edge: k("EDG"),
};

export default function AttributePanel() {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  const naturalMagic = useCharacterStore((s) => s.naturalMagic);
  const limits = useCharacterStore((s) => s.racialLimits);
  const setAttribute = useCharacterStore((s) => s.setAttribute);
  const setMagic = useCharacterStore((s) => s.setMagic);
  const setResonance = useCharacterStore((s) => s.setResonance);
  const changeKarma = useCharacterStore((s) => s.changeAttributeKarma);
  const validate = useCharacterStore((s) => s.validate);

  if (!draft || !limits) return null;

  const handleChange = (attr: AttributeName, value: number) => {
    setAttribute(attr, value);
    validate();
  };

  const pointBuy = isPointBuy(draft);
  const isSR5 = draft.edition === "SR5" && !pointBuy;
  // Attribute points and special ones, each with an account.
  const priority = isSR5 || isSr4Priority(draft);
  const attributeKarma = draft.purchases.attribute_karma ?? {};
  const line = (key: string) => budget.find((b) => b.key === key);
  const sr5AttrSpent = line("attributes")?.spent ?? 0;
  const sr5AttrAlloc = line("attributes")?.available ?? 0;
  const critter = draft.racial_limits?.critter;
  const natural = draft.magic_tradition ? null : naturalMagic;
  const special = critter ? critter.resonance ?? critter.magic : natural;
  const magicStarting = critter || natural ? special?.[0] ?? 0 : priority && draft.priority_selection
    ? startingMagic(draft.build, draft.priority_selection.magic_or_resonance, draft.magic_tradition)
    : !priority && draft.magic_tradition
      ? 1
      : 0;
  // Hard cap for magic/resonance is 6 for all SR5 metatypes.
  // Raising above starting costs special attribute points (tracked in SummaryBar).
  const magicPriorityMax = critter || natural ? special?.[1] ?? 0 : magicStarting > 0 ? 6 : 0;
  const sr5SpecialPool = line("special")?.available ?? 0;
  const sr5SpecialSpent = line("special")?.spent ?? 0;

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // {t("Attributes")}
      </h2>
      {!priority && !critter && (
        <p className="text-sm text-cyber-text-dim mb-4 font-mono">
          {rich(pointBuy || draft.build?.method === "Karma" ? "Karma spent: {spent}" : "BP spent: {spent}", {
            spent: <span className="text-cyber-green">{line("attributes")?.spent ?? 0}</span>,
          })}
        </p>
      )}
      {priority && (
        <p className="text-sm text-cyber-text-dim mb-4 font-mono">
          {rich("Attribute points: {spent} / {available}", {
            spent: <span className={sr5AttrSpent > sr5AttrAlloc ? "text-cyber-red" : "text-cyber-green"}>{sr5AttrSpent}</span>,
            available: sr5AttrAlloc,
          })}
          <span className="text-xs ml-3 text-cyber-text-dim">
            {t("(Edge from metatype pool — not counted here)")}
          </span>
        </p>
      )}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
        {ATTRIBUTE_NAMES.map((attr) => {
          // Free levels from life modules can't be sold.
          const min = limits[attr][0] + (draft.purchases.attribute_free?.[attr] ?? 0);
          const max = limits[attr][1];
          const value = draft.attributes[attr];
          // A shapeshifter's levels count for both forms.
          const form = draft.racial_limits?.animal?.limits[ATTRIBUTE_NAMES.indexOf(attr)];
          const asAnimal = form && form[0] + value - limits[attr][0];
          const full = value >= max || (!!form && asAnimal! >= form[1]);

          return (
            <div
              key={attr}
              className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2"
            >
              <span className="text-cyber-blue font-mono w-10 text-sm font-semibold">
                {t(ATTR_LABELS[attr])}
              </span>
              <button
                onClick={() => handleChange(attr, Math.max(min, value - 1))}
                disabled={value <= min}
                className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
              >
                -
              </button>
              <span className="font-mono text-lg w-6 text-center text-cyber-heading">
                {value}
              </span>
              <button
                onClick={() => handleChange(attr, Math.min(max, value + 1))}
                disabled={full}
                className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
              >
                +
              </button>
              <span className="text-cyber-text-dim text-xs ml-1 font-mono">
                {limits[attr][0]}-{max}
                {form && <span className="block">{t("Animal: {value} ({least}-{most})", { value: asAnimal!, least: form[0], most: form[1] })}</span>}
              </span>
              {isSR5 && (
                <KarmaStepper
                  name={t(ATTR_LABELS[attr])}
                  value={attributeKarma[attr] ?? 0}
                  canRaise={!full}
                  onChange={(change) => changeKarma(attr, change)}
                />
              )}
            </div>
          );
        })}
      </div>

      <DepthRow draft={draft} />

      {/* Magic / Resonance row */}
      {magicPriorityMax > 0 && (() => {
        const isTech = critter ? !!critter.resonance : draft.magic_tradition === "Technomancer";
        const attrLabel = isTech ? t("RES") : t("MAG");
        const limitsOf = { name: isTech ? t("Resonance") : t("Magic"), least: magicStarting, most: magicPriorityMax };
        const curVal = isTech
          ? (draft.attributes.resonance ?? magicStarting)
          : (draft.attributes.magic ?? magicStarting);
        const setter = isTech
          ? (v: number) => { setResonance(v); validate(); }
          : (v: number) => { setMagic(v); validate(); };
        return (
        <div className="mt-4">
          <h3 className="text-sm font-mono text-cyber-text-dim mb-2">
            {critter ? t("{name} — from {least}, max {most}", limitsOf) : t("{name} — starting {least}, max {most}", limitsOf)}
            {priority && magicPriorityMax > magicStarting && ` ${t("(raises above {n} cost special attribute points)", { n: magicStarting })}`}
          </h3>
          <div className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2">
            <span className="text-cyber-purple font-mono w-10 text-sm font-semibold">
              {attrLabel}
            </span>
            <button
              onClick={() => setter(Math.max(magicStarting, curVal - 1))}
              disabled={curVal <= magicStarting}
              className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
            >
              -
            </button>
            <span className="font-mono text-lg w-6 text-center text-cyber-heading">
              {curVal}
            </span>
            <button
              onClick={() => setter(Math.min(magicPriorityMax, curVal + 1))}
              disabled={curVal >= magicPriorityMax}
              className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
            >
              +
            </button>
            <span className="text-cyber-text-dim text-xs ml-1 font-mono">
              {magicStarting}-{magicPriorityMax}
            </span>
            {priority && curVal > magicStarting && (
              <span className={`text-xs font-mono ml-2 ${sr5SpecialSpent > sr5SpecialPool ? "text-cyber-red" : "text-cyber-yellow"}`}>
                +{curVal - magicStarting}
              </span>
            )}
            {isSR5 && (
              <KarmaStepper
                name={attrLabel}
                value={attributeKarma[isTech ? "resonance" : "magic"] ?? 0}
                canRaise={curVal < magicPriorityMax}
                onChange={(change) => changeKarma(isTech ? "resonance" : "magic", change)}
              />
            )}
          </div>
          {draft.edition === "SR5" && draft.magic_tradition === "MysticAdept" && hasRule(draft.build, "second_magic") && (
            <SecondMagic start={magicStarting} most={magicPriorityMax} />
          )}
          {priority && (
            <p className="text-xs text-cyber-text-dim font-mono mt-1">
              {rich("Special pool: {pool} spent (includes Edge above racial min)", {
                pool: <span className={sr5SpecialSpent > sr5SpecialPool ? "text-cyber-red" : "text-cyber-green"}>{sr5SpecialSpent}/{sr5SpecialPool}</span>,
              })}
            </p>
          )}
        </div>
        );
      })()}
      {priority && magicPriorityMax === 0 && !limits.depth && (
        <p className="mt-3 text-xs text-cyber-text-dim font-mono">
          {t("Mundane priority — no magic or resonance attribute")}
        </p>
      )}
    </div>
  );
}
