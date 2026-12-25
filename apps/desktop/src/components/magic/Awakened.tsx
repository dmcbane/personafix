import { Foci, Spirits } from "./Bound";
import Forms from "../resonance/Forms";
import LivingPersona from "../resonance/LivingPersona";
import Initiation from "./Initiation";
import { useMagicOwner } from "./owner";
import Powers from "./Powers";
import Spells from "./Spells";
import { Mentor, Tradition } from "./Tradition";

/** Everything the character's kind of magic has, or a technomancer's resonance. */
export default function Awakened() {
  const { character, resonance } = useMagicOwner();
  const talent = character.magic_tradition;
  const casts = talent === "Magician" || talent === "MysticAdept";
  const adept = talent === "Adept" || talent === "MysticAdept";
  if (talent === "Technomancer") {
    return (
      <>
        <Tradition stream />
        <Mentor paragon />
        <Forms />
        <Spirits sprites />
        <LivingPersona resonance={resonance} edition={character.edition} />
        <Initiation submersion />
      </>
    );
  }
  return (
    <>
      {casts && <Tradition />}
      <Mentor />
      {adept && <Powers />}
      {casts && <Spells />}
      {casts && <Spirits />}
      <Foci />
      <Initiation />
    </>
  );
}
