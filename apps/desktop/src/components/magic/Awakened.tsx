import { Foci, Spirits } from "./Bound";
import Initiation from "./Initiation";
import { useMagicOwner } from "./owner";
import Powers from "./Powers";
import Spells from "./Spells";
import { Mentor, Tradition } from "./Tradition";

/** Everything the character's kind of magic has. */
export default function Awakened() {
  const talent = useMagicOwner().character.magic_tradition;
  const casts = talent === "Magician" || talent === "MysticAdept";
  const adept = talent === "Adept" || talent === "MysticAdept";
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
