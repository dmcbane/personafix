import type { Resonance } from "../../store/types";
import { Block } from "../magic/parts";
import StatBox from "../SavedCharacterView/StatBox";
import { initiativeLine } from "./text";

/** What a technomancer has in place of a commlink or deck. */
export default function LivingPersona({ resonance, edition }: { resonance: Resonance; edition: string }) {
  const { persona } = resonance;
  if (!persona) return null;
  return (
    <Block title="Living Persona" note={`Matrix damage is Stun: ${persona.monitor} boxes`}>
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {persona.attributes.map((a) => (
          <StatBox key={a.name} label={a.bonus ? `${a.name} (${a.bonus > 0 ? "+" : ""}${a.bonus})` : a.name} value={a.value} accent="blue" />
        ))}
        {persona.initiatives.map((i) => (
          <StatBox key={i.name} label={`Initiative, ${i.name.toLowerCase()}`} value={initiativeLine(i, edition)} />
        ))}
      </div>
    </Block>
  );
}
