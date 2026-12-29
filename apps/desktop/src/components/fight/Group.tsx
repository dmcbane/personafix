import { metatypeLabel } from "../../store/characterStore";
import { initiativeShown } from "../../store/helpers";
import { conditionWith, initiativeAt, monitors, placeAt, slowedBy, woundsOf } from "../../store/initiative";
import type { ComputedCharacter, Condition } from "../../store/types";
import { Check } from "../magic/parts";
import { button } from "../sr6/ui";
import { num, t } from "../../lang";
import { useScene } from "../../store/scene";
import { kindOfTest } from "../../surroundings";
import { unhurt } from "../sr6/Traits";
import Why from "../place/Why";
import { card, Monitor, small } from "./parts";

const ATTRIBUTES = [
  ["BOD", "body"], ["AGI", "agility"], ["REA", "reaction"], ["STR", "strength"],
  ["WIL", "willpower"], ["LOG", "logic"], ["INT", "intuition"], ["CHA", "charisma"], ["EDG", "edge"], ["MAG", "magic"], ["RES", "resonance"],
] as const;

/** SR5 has many of these. */
const RARE = /^(Resist (?!damage)|Recover)/;

/** One of the campaign's characters, with what a game master asks for all the time. */
export default function Member({ saved, foe, hidden, onFoe, onDamage, onOpen }: {
  saved: ComputedCharacter;
  /** Played by the game master against the others. */
  foe: boolean;
  /** The players don't know of it. */
  hidden: boolean;
  onFoe: (foe: boolean) => void;
  onDamage: (condition: Condition) => void;
  onOpen: () => void;
}) {
  const { base, condition, computed_attributes: attributes, pools } = saved;
  const boxes = monitors(saved);
  const wounds = woundsOf(saved);
  const place = placeAt(saved, base.edition === "SR6" ? condition.sr6_matrix.mode : "");
  const edge = attributes.edge - Math.min(attributes.edge, condition.edge_spent) + (condition.edge_gained ?? 0);
  const perception = pools.skills.find((s) => s.name === "Perception");
  const tests = [...(perception ? [{ name: "Perception", value: perception.pool ?? 0, unhurt: false }] : []), ...pools.tests];
  const rare = tests.filter((test) => RARE.test(test.name));
  const scene = useScene();
  const shown = (test: { name: string; value: number; unhurt: boolean }) => {
    const kind = kindOfTest({ name: test.name, unhurt: test.unhurt || (base.edition === "SR6" && unhurt(test.name)) });
    const more = kind === null ? 0 : scene.dice(kind);
    return <span key={test.name}>{t(test.name)} <span className={more === 0 ? "text-cyber-text" : "text-cyber-yellow"}>{Math.max(0, test.value + more)}</span></span>;
  };
  const change = (part: Partial<Condition>) => onDamage(conditionWith(saved, part));
  return (
    <div className={`${card} space-y-2`} data-member={base.name}>
      <div className="flex items-baseline justify-between gap-2">
        <h3 className="font-semibold text-cyber-heading break-words min-w-0">{base.name}</h3>
        <button className={button} aria-label={t("Open {name}", { name: base.name })} onClick={onOpen}>{t("Open")}</button>
      </div>
      <Check label={t("{name} is on the other side", { name: base.name })} checked={foe} onChange={onFoe}>{t("On the other side")}</Check>
      {saved.as_animal && (
        <Check label={t("{name} is in the animal form", { name: base.name })} checked={condition.animal ?? false} onChange={(animal) => change({ animal })}>{t("Animal form")}</Check>
      )}
      {hidden && <p className="text-xs text-cyber-yellow">{t("Game master only")}</p>}
      <p className={small}>{metatypeLabel(base.metatype, base.racial_limits?.metavariant)}</p>
      <Monitor of={base.name} label={boxes.stun === 0 ? t("Damage") : t("Physical")} filled={condition.physical} boxes={boxes.physical} onChange={(physical) => change({ physical })} />
      <Monitor of={base.name} label={t("Stun")} filled={condition.stun} boxes={boxes.stun} onChange={(stun) => change({ stun })} />
      <p className="text-xs font-mono text-cyber-text">
        {t("Initiative")} {initiativeShown(base.edition, Math.max(0, initiativeAt(saved, place) + slowedBy(saved)), place.dice)}
        {" · "}{t("Armor")} {num(saved.effective_armor)}{saved.impact_armor !== null && `/${num(saved.impact_armor)}`}
        {" · "}{t("Edge")} {edge}/{attributes.edge}
      </p>
      {wounds < 0 && <p className="text-xs font-mono text-cyber-red">{wounds} {t("wound modifier")}</p>}
      <div className="flex flex-wrap gap-x-2 text-xs font-mono">
        {ATTRIBUTES.map(([code, field]) => attributes[field] != null && attributes[field]! > 0 && (
          <span key={code}><span className="text-cyber-blue">{t(code)}</span> {attributes[field]}</span>
        ))}
      </div>
      <Why test="sight" />
      <div className={`flex flex-wrap gap-x-3 ${small}`}>{tests.filter((test) => !RARE.test(test.name)).map(shown)}</div>
      {rare.length > 0 && (
        <details className={small}>
          <summary className="cursor-pointer">{t("More tests")}</summary>
          <div className="flex flex-wrap gap-x-3">{rare.map(shown)}</div>
        </details>
      )}
    </div>
  );
}
