import {
  useCharacterStore,
  ATTRIBUTE_NAMES,
  sr5StartingMagic,
  type AttributeName,
} from "../store/characterStore";

const ATTR_LABELS: Record<AttributeName, string> = {
  body: "BOD",
  agility: "AGI",
  reaction: "REA",
  strength: "STR",
  willpower: "WIL",
  logic: "LOG",
  intuition: "INT",
  charisma: "CHA",
  edge: "EDG",
};

export default function AttributePanel() {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  const limits = useCharacterStore((s) => s.racialLimits);
  const setAttribute = useCharacterStore((s) => s.setAttribute);
  const setMagic = useCharacterStore((s) => s.setMagic);
  const setResonance = useCharacterStore((s) => s.setResonance);
  const validate = useCharacterStore((s) => s.validate);

  if (!draft || !limits) return null;

  const handleChange = (attr: AttributeName, value: number) => {
    setAttribute(attr, value);
    validate();
  };

  const bpCost = ATTRIBUTE_NAMES.reduce((total, attr) => {
    const min = limits[attr][0];
    const current = draft.attributes[attr];
    return total + (current - min) * 10;
  }, 0);

  const isSR5 = draft.edition === "SR5";
  const line = (key: string) => budget.find((b) => b.key === key);
  const sr5AttrSpent = line("attributes")?.spent ?? 0;
  const sr5AttrAlloc = line("attributes")?.available ?? 0;
  const magicStarting = isSR5 && draft.priority_selection
    ? sr5StartingMagic(draft.priority_selection.magic_or_resonance, draft.magic_tradition)
    : 0;
  // Hard cap for magic/resonance is 6 for all SR5 metatypes.
  // Raising above starting costs special attribute points (tracked in SummaryBar).
  const magicPriorityMax = magicStarting > 0 ? 6 : 0;
  const sr5SpecialPool = line("special")?.available ?? 0;
  const sr5SpecialSpent = line("special")?.spent ?? 0;

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // Attributes
      </h2>
      {draft.edition === "SR4" && (
        <p className="text-sm text-cyber-text-dim mb-4 font-mono">
          BP spent: <span className="text-cyber-green">{bpCost}</span>
        </p>
      )}
      {isSR5 && (
        <p className="text-sm text-cyber-text-dim mb-4 font-mono">
          Attribute points:{" "}
          <span
            className={
              sr5AttrSpent > sr5AttrAlloc ? "text-cyber-red" : "text-cyber-green"
            }
          >
            {sr5AttrSpent}
          </span>{" "}
          / {sr5AttrAlloc}
          <span className="text-xs ml-3 text-cyber-text-dim">
            (Edge from metatype pool — not counted here)
          </span>
        </p>
      )}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
        {ATTRIBUTE_NAMES.map((attr) => {
          const min = limits[attr][0];
          const max = limits[attr][1];
          const value = draft.attributes[attr];

          return (
            <div
              key={attr}
              className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2"
            >
              <span className="text-cyber-blue font-mono w-10 text-sm font-semibold">
                {ATTR_LABELS[attr]}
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
                disabled={value >= max}
                className="w-7 h-7 rounded bg-cyber-surface border border-cyber-border hover:border-cyber-green-dim disabled:opacity-30 text-sm text-cyber-text transition-colors"
              >
                +
              </button>
              <span className="text-cyber-text-dim text-xs ml-1 font-mono">
                {min}-{max}
              </span>
            </div>
          );
        })}
      </div>

      {/* SR5 Magic / Resonance row */}
      {isSR5 && magicPriorityMax > 0 && (() => {
        const isTech = draft.magic_tradition === "Technomancer";
        const attrLabel = isTech ? "RES" : "MAG";
        const curVal = isTech
          ? (draft.attributes.resonance ?? magicStarting)
          : (draft.attributes.magic ?? magicStarting);
        const setter = isTech
          ? (v: number) => { setResonance(v); validate(); }
          : (v: number) => { setMagic(v); validate(); };
        return (
        <div className="mt-4">
          <h3 className="text-sm font-mono text-cyber-text-dim mb-2">
            {isTech ? "Resonance" : "Magic"} — starting {magicStarting}, max {magicPriorityMax} (raises above {magicStarting} cost special attribute points)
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
            {draft.attributes.magic! > magicStarting && (
              <span className={`text-xs font-mono ml-2 ${sr5SpecialSpent > sr5SpecialPool ? "text-cyber-red" : "text-cyber-yellow"}`}>
                +{draft.attributes.magic! - magicStarting} SAP
              </span>
            )}
          </div>
          {isSR5 && (
            <p className="text-xs text-cyber-text-dim font-mono mt-1">
              Special pool: <span className={sr5SpecialSpent > sr5SpecialPool ? "text-cyber-red" : "text-cyber-green"}>
                {sr5SpecialSpent}/{sr5SpecialPool}
              </span> spent (includes Edge above racial min)
            </p>
          )}
        </div>
        );
      })()}
      {isSR5 && magicPriorityMax === 0 && (
        <p className="mt-3 text-xs text-cyber-text-dim font-mono">
          Mundane priority — no magic or resonance attribute
        </p>
      )}
    </div>
  );
}
