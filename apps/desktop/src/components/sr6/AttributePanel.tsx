import { useCharacterStore } from "../../store/characterStore";
import { lifePath, talents } from "../../store/sr6Draft";
import { infectionChange, innateMagic, talentBefore } from "../../store/sr6Qualities";
import type { CharacterDraft, Raise } from "../../store/types";
import { change, row, Stepper, Title } from "./ui";

type Way = "points" | "attribute_adjusted" | "attribute_karma";

const SPECIAL = ["edge", "magic", "resonance"];

const rating = (draft: CharacterDraft, name: string) =>
  draft.attributes[name as keyof CharacterDraft["attributes"]] ?? 0;

function raise(name: string, way: Way, by: 1 | -1) {
  change((draft) => {
    const attributes = { ...draft.attributes, [name]: rating(draft, name) + by };
    if (way === "points") return { ...draft, attributes };
    const bought = { ...draft.purchases[way], [name]: (draft.purchases[way]?.[name] ?? 0) + by };
    return { ...draft, attributes, purchases: { ...draft.purchases, [way]: bought } };
  });
}

export default function AttributePanel() {
  const draft = useCharacterStore((s) => s.draft);
  const learning = useCharacterStore((s) => s.learning);
  if (!draft) return null;
  const life = !!lifePath(draft.build);
  const talent = talents(draft).find((t) => t.tradition === talentBefore(draft));

  const line = ({ name, attribute, most }: Raise) => {
    const special = SPECIAL.includes(name);
    const value = rating(draft, name);
    const adjusted = draft.purchases.attribute_adjusted?.[name] ?? 0;
    const karma = draft.purchases.attribute_karma?.[name] ?? 0;
    const lowest = name === "magic" || name === "resonance"
      ? talent?.rating ?? (name === "magic" ? innateMagic(draft) ?? 0 : 0)
      : draft.racial_limits?.[name as "body"][0] ?? 1;
    const infection = infectionChange(draft, name);
    const shared = { name, canRaise: value < most };
    return (
      <div key={name} className={row}>
        <span className="w-24 capitalize text-cyber-text">{name}</span>
        <span className="w-20 font-mono">
          <span className="font-bold text-cyber-blue">{value}</span>
          <span className="text-cyber-text-dim">/{most}</span>
        </span>
        {life && <span className="w-32 text-xs font-mono text-cyber-text-dim">{value - karma - infection} from the life path</span>}
        {!life && !special && (
          <Stepper {...shared} unit="points" value={value - lowest - adjusted - karma - infection} onChange={(by) => raise(name, "points", by)} />
        )}
        {!life && (special || (draft.racial_limits?.[name as "body"][1] ?? 0) > 6) && (
          <Stepper {...shared} unit="adjustment" value={adjusted} onChange={(by) => raise(name, "attribute_adjusted", by)} />
        )}
        <Stepper {...shared} unit="karma levels" value={karma} onChange={(by) => raise(name, "attribute_karma", by)} />
        <span className="ml-auto text-xs font-mono text-cyber-text-dim">{attribute}</span>
      </div>
    );
  };

  if (draft.racial_limits?.critter) {
    return (
      <div>
        <Title>Attributes</Title>
        <div className="space-y-1">
          {learning?.attributes.filter((a) => rating(draft, a.name) > 0).map(({ name, attribute }) => (
            <div key={name} className={row}>
              <span className="w-24 capitalize text-cyber-text">{name}</span>
              <span className="font-mono font-bold text-cyber-blue">{rating(draft, name)}</span>
              <span className="ml-auto text-xs font-mono text-cyber-text-dim">{attribute}</span>
            </div>
          ))}
        </div>
      </div>
    );
  }

  return (
    <div>
      <Title>Attributes</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        {life
          ? "The life path gives them. "
          : "Adjustment points raise Edge, Magic or Resonance, and attributes that your metatype can take above 6. "}
        A level bought with karma costs 5 times the new rating.
      </p>
      <div className="space-y-1">{learning?.attributes.map(line)}</div>
    </div>
  );
}
