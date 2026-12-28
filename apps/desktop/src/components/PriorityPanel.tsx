import {
  useCharacterStore,
  PRIORITY_LEVELS,
  PRIORITY_CATEGORIES,
  PRIORITY_TABLE,
  PRIORITY_VALUE,
  lesserTalent,
  sr5SpecialPoints,
  startingMagic,
  type PriorityCategory,
  type PriorityLevel,
  type MagicTradition,
} from "../store/characterStore";
import { specialPoints, talentAt } from "../store/sr4Priorities";
import { k, num, rich, t, tn } from "../lang";

const TRADITIONS: { value: MagicTradition; label: string; desc: string }[] = [
  { value: "Magician", label: k("Magician"), desc: k("Casts spells and summons spirits") },
  { value: "Adept", label: k("Adept"), desc: k("Channels magic into physical power (Adept Powers)") },
  { value: "MysticAdept", label: k("Mystic Adept"), desc: k("Splits magic between spells and Adept Powers") },
  { value: "AspectedSorcery", label: k("Aspected Magician: Sorcery"), desc: k("Only casts spells, performs rituals and counters magic") },
  { value: "AspectedConjuring", label: k("Aspected Magician: Conjuring"), desc: k("Only summons, binds and banishes spirits") },
  { value: "AspectedEnchanting", label: k("Aspected Magician: Enchanting"), desc: k("Only makes preparations and foci, and breaks them") },
  { value: "Apprentice", label: k("Apprentice"), desc: k("Learns one kind of spell and calls one kind of spirit") },
  { value: "Enchanter", label: k("Enchanter"), desc: k("Only makes preparations and foci, and breaks them") },
  { value: "Explorer", label: k("Explorer"), desc: k("Perceives and fights on the astral plane, without spells or spirits") },
  { value: "Aware", label: k("Aware"), desc: k("Perceives the astral plane, without spells or spirits") },
  { value: "Technomancer", label: k("Technomancer"), desc: k("Uses Resonance and Complex Forms instead of magic") },
];

export default function PriorityPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const setPriority = useCharacterStore((s) => s.setPriority);
  const setMagicTradition = useCharacterStore((s) => s.setMagicTradition);
  const limits = useCharacterStore((s) => s.racialLimits);

  if (!draft || !draft.priority_selection) return null;

  const selection = draft.priority_selection;
  const build = draft.build;

  const sr4 = draft.build?.sr4;
  // Those of other books are only there if the table uses the book.
  const traditions = TRADITIONS.filter((one) => PRIORITY_LEVELS.some((level) => startingMagic(draft.build, level, one.value) > 0));

  const describe = (category: PriorityCategory, level: PriorityLevel): string => {
    if (category === "resources") {
      const nuyen = `${num((draft.build?.resources[level] ?? 0))}¥`;
      return sr4 ? `${nuyen}, ${tn(sr4.contacts[level] ?? 0, "{n} contact", "{n} contacts")}` : nuyen;
    }
    if (sr4 && category === "magic_or_resonance") {
      const all = traditions.filter((one) => talentAt(sr4, level, one.value));
      return all.map((one) => `${t(one.label)} (${talentAt(sr4, level, one.value)!.rating})`).join(", ") || t("Mundane");
    }
    if (sr4 && category === "attributes") return String(sr4.attributes[level] ?? 0);
    if (sr4 && category === "skills") return `${sr4.skills[level]?.points ?? 0}/${sr4.skills[level]?.groups ?? 0}`;
    if (category === "magic_or_resonance") {
      const more = traditions.filter((one) => lesserTalent(build, level, one.value));
      return [t(PRIORITY_TABLE[category][level]), ...more.map((one) => `${t(one.label)} (${startingMagic(build, level, one.value)})`)].join(", ");
    }
    if (category !== "metatype") return t(PRIORITY_TABLE[category][level]);
    const points = limits && (sr4 ? specialPoints(sr4, limits, level) : sr5SpecialPoints(limits, level));
    return points == null ? t("Not available") : t("{n} special", { n: points });
  };

  const sumToTen = build?.method === "SumToTen";
  const total = PRIORITY_CATEGORIES.reduce((sum, c) => sum + PRIORITY_VALUE[selection[c.key]], 0);
  const allowed = (level: PriorityLevel) =>
    sumToTen ? 5 : (build?.priority_array ?? PRIORITY_LEVELS).filter((l) => l === level).length;

  const handleChange = (category: PriorityCategory, level: PriorityLevel) => {
    if (selection[category] === level) return;
    // With an array, taking a level that is used up trades places with a category that has it.
    const holders = PRIORITY_CATEGORIES.filter((c) => selection[c.key] === level);
    if (holders.length > 0 && holders.length >= allowed(level)) {
      setPriority(holders[0].key, selection[category]);
    }
    setPriority(category, level);
  };

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // {t("Priority Selection")}
      </h2>
      <p className="text-sm text-cyber-text-dim mb-4 font-mono">
        {sumToTen ? (
          rich("Choose any levels that add up to {sum} (A = 4, B = 3, C = 2, D = 1, E = 0). Total: {total}", {
            sum: build?.sum_to_ten,
            total: <span className={total === build?.sum_to_ten ? "text-cyber-green" : "text-cyber-red"}>{total}</span>,
          })
        ) : (
          t("Assign the levels {levels}, one per category. Selecting a level already in use will swap the two categories.", {
            levels: (build?.priority_array ?? PRIORITY_LEVELS).join(", "),
          })
        )}
      </p>

      <div className="overflow-x-auto">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-cyber-border">
              <th className="text-left py-2 pr-4 text-cyber-text-dim font-mono font-medium text-xs uppercase tracking-wider">
                {t("Category")}
              </th>
              {PRIORITY_LEVELS.map((level) => (
                <th
                  key={level}
                  className="py-2 px-3 text-center text-cyber-green font-mono font-medium"
                >
                  {level}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {PRIORITY_CATEGORIES.map((cat) => (
              <tr key={cat.key} className="border-b border-cyber-border/50">
                <td className="py-2 pr-4 font-medium text-cyber-heading">
                  {t(cat.label)}
                </td>
                {PRIORITY_LEVELS.map((level) => {
                  const isSelected = selection[cat.key] === level;
                  const description = describe(cat.key, level);

                  return (
                    <td key={level} className="py-2 px-1 text-center">
                      <button
                        onClick={() => handleChange(cat.key, level)}
                        disabled={allowed(level) === 0}
                        className={`w-full px-2 py-1.5 rounded text-xs font-mono transition-all ${
                          isSelected
                            ? "bg-cyber-green-dim border border-cyber-green text-cyber-green shadow-glow font-semibold"
                            : "bg-cyber-card border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright disabled:opacity-30"
                        }`}
                        title={description}
                      >
                        {description}
                      </button>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {/* Summary */}
      <div className="mt-4 grid grid-cols-2 sm:grid-cols-3 gap-2 text-sm">
        {PRIORITY_CATEGORIES.map((cat) => {
          const level = selection[cat.key];
          const desc = describe(cat.key, level);
          return (
            <div
              key={cat.key}
              className="bg-cyber-card border border-cyber-border rounded px-3 py-2"
            >
              <span className="text-cyber-text-dim font-mono">
                {t(cat.label)}:{" "}
              </span>
              <span className="text-cyber-green font-mono font-bold">
                {level}
              </span>
              <span className="text-cyber-text-dim text-xs ml-1">
                ({desc})
              </span>
            </div>
          );
        })}
      </div>

      {/* Awakened tradition selector — shown when magic priority is not E */}
      {(sr4 ? sr4.talents[selection.magic_or_resonance]?.length : selection.magic_or_resonance !== "E") && !draft.racial_limits?.depth && (
        <div className="mt-6">
          <h3 className="text-base font-semibold text-cyber-heading font-mono mb-2">
            // {t("Awakened Tradition")}
          </h3>
          <p className="text-xs text-cyber-text-dim font-mono mb-3">
            {t("Choose your tradition. This determines which abilities you can use.")}
          </p>
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
            {traditions.map((one) => {
              const isSelected = draft.magic_tradition === one.value;
              const starting = startingMagic(draft.build, selection.magic_or_resonance, one.value);
              const gives = sr4 && talentAt(sr4, selection.magic_or_resonance, one.value);
              return (
                <button
                  key={one.value}
                  disabled={starting === 0}
                  onClick={() => { setMagicTradition(one.value); }}
                  className={`text-left px-3 py-2 rounded border text-sm font-mono transition-all ${
                    isSelected
                      ? "bg-cyber-green-dim border-cyber-green text-cyber-green shadow-glow"
                      : "bg-cyber-card border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
                  }`}
                >
                  <div className="font-semibold">
                    {t(one.label)}
                    {starting > 0
                      ? ` (${starting})`
                      : ` — ${t("not available at priority {level}", { level: selection.magic_or_resonance })}`}
                  </div>
                  <div className="text-xs mt-0.5 opacity-70">
                    {t(one.desc)}
                    {!!gives?.spells && ` · ${tn(gives.spells, "{n} spell", "{n} spells")}`}
                    {!!gives?.forms && ` · ${tn(gives.forms, "{n} point for complex forms", "{n} points for complex forms")}`}
                  </div>
                </button>
              );
            })}
            {sr4?.knack === selection.magic_or_resonance && (
              <button
                onClick={() => { setMagicTradition(null); }}
                className={`text-left px-3 py-2 rounded border text-sm font-mono transition-all ${
                  draft.magic_tradition
                    ? "bg-cyber-card border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
                    : "bg-cyber-green-dim border-cyber-green text-cyber-green shadow-glow"
                }`}
              >
                <div className="font-semibold">{t("Only a knack")}</div>
                <div className="text-xs mt-0.5 opacity-70">{t("Astral Sight or a knack, taken as a quality, which costs nothing here")}</div>
              </button>
            )}
          </div>
          {!draft.magic_tradition && sr4?.knack !== selection.magic_or_resonance && (
            <p className="mt-2 text-cyber-red text-xs font-mono">
              {t("Tradition required — choose one above.")}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
