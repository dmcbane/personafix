import type { Resonance } from "../../store/types";
import { Block } from "../magic/parts";
import StatBox from "../SavedCharacterView/StatBox";
import { initiativeLine } from "./text";
import { t, within } from "../../lang";

/** What a technomancer has in place of a commlink or deck. */
export default function LivingPersona({ resonance, edition }: { resonance: Resonance; edition: string }) {
  const { persona } = resonance;
  if (!persona) return null;
  return (
    <Block title={t("Living Persona")} note={t("Matrix damage is Stun: {n} boxes", { n: persona.monitor })}>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {persona.attributes.map((a) => (
          <StatBox key={a.name} label={a.bonus ? `${t(a.name)} (${a.bonus > 0 ? "+" : ""}${a.bonus})` : t(a.name)} value={a.value} accent="blue" />
        ))}
        {persona.initiatives.map((i) => (
          <StatBox key={i.name} label={t("Initiative, {mode}", { mode: within(t(i.name)) })} value={initiativeLine(i, edition)} />
        ))}
      </div>
    </Block>
  );
}
