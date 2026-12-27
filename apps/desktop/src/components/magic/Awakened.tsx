import Allies from "./Allies";
import { Foci, Spirits } from "./Bound";
import Sr6Magic from "../sr6/Magic";
import Forms from "../resonance/Forms";
import LivingPersona from "../resonance/LivingPersona";
import Initiation from "./Initiation";
import { magicOf } from "../../store/helpers";
import { useMagicOwner } from "./owner";
import Powers from "./Powers";
import Spells from "./Spells";
import { Mentor, Tradition } from "./Tradition";

/** Everything the character's kind of magic has, or a technomancer's resonance. */
export default function Awakened() {
  const { character, resonance } = useMagicOwner();
  const talent = character.magic_tradition;
  const { casts, learnsSpells, summons } = magicOf(talent);
  const adept = talent === "Adept" || talent === "MysticAdept";
  // Barehanded adepts.
  const touches = adept && character.qualities.some((q) => q.name === "Barehanded Adept");
  if (character.edition === "SR6" && talent !== "Technomancer") return <Sr6Magic />;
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
      {(learnsSpells || touches) && <Spells />}
      {summons && <Spirits />}
      {summons && <Allies />}
      <Foci />
      <Initiation />
    </>
  );
}
