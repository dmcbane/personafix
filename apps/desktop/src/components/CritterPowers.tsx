import { useState, type ReactNode } from "react";
import type { CharacterDraft, CritterPower, CritterPowers, OwnedItem } from "../store/types";
import ChoiceField, { undecided, type Pick } from "./ChoiceField";
import { Block, Button, canPay, FIELD, Finder, Line, Problem, Remove, useAnswer } from "./magic/parts";

const POWER = "critterpowers/powers";

interface PowerOffer {
  id: string;
  name: string;
  category: string;
  karma: number;
  points: number | null;
  blocked: string[];
}

export const powerLabel = ({ name, rating, choice }: CritterPower) =>
  [name, rating > 0 ? rating : "", choice && `(${choice})`].filter(Boolean).join(" ");

/** The powers with what each is like. */
export function PowerLines({ powers, action }: { powers: CritterPower[]; action?: (power: CritterPower) => ReactNode }) {
  return powers.map((p, i) => (
    <Line key={p.item_id || i} name={powerLabel(p)} details={[p.details, `${p.source} ${p.page}`, p.item_id ? "" : "while the drug lasts"].filter(Boolean).join(" · ")}>
      {action?.(p)}
    </Line>
  ));
}

/** Powers of critters, such as those of the Infected, and what more the character can take. */
export default function CritterPowersBlock({
  character,
  critter,
  karma,
  busy,
  career = false,
  add,
  remove,
}: {
  character: CharacterDraft;
  critter: CritterPowers;
  /** Karma to spend; null for a draft. */
  karma: number | null;
  busy: boolean;
  career?: boolean;
  add: (item: OwnedItem, karma: number) => void;
  remove: (power: CritterPower) => void;
}) {
  const [chosen, setChosen] = useState("");
  const [rating, setRating] = useState(1);
  const [choice, setChoice] = useState("");
  const offers = useAnswer<PowerOffer[]>("list_critter_powers", critter.open ? { draft: character } : null);
  const all = offers.answer ?? [];
  const power = all.find((o) => o.id === chosen);
  const order = power && { kind: POWER, name: power.name, id: power.id, rating, career };
  const offer = useAnswer<{ item: OwnedItem; pick: Pick | null; rating_range: [number, number] | null }>(
    "offer_item",
    order ? { draft: character, order, holder: null } : null,
  );
  if (!critter.open && critter.powers.length === 0) return null;

  const { answer } = offer;
  const cost = (o: PowerOffer) => (o.points === null ? `${o.karma} karma` : `${o.points} power points`);
  const why = power?.blocked.join("; ") ?? "";
  const take = () => {
    if (!answer || !power) return;
    add({ ...answer.item, choice }, power.karma);
    setChosen("");
    setChoice("");
  };
  return (
    <Block title="Critter Powers" note={critter.points && `${critter.points[0]} of ${critter.points[1]} power points used`}>
      {critter.open && (
        <>
          <Finder
            what="critter powers"
            options={all.map((o) => ({ value: o.id, name: o.name, details: o.blocked.length > 0 ? o.blocked.join("; ") : `${o.category}, ${cost(o)}` }))}
            value={chosen}
            onChange={(id) => { setChosen(id); setChoice(""); setRating(1); }}
          >
            {answer?.rating_range && (
              <input
                type="number"
                aria-label="Rating of the power"
                min={answer.rating_range[0]}
                max={answer.rating_range[1]}
                value={rating}
                onChange={(e) => setRating(Math.max(1, Math.round(Number(e.target.value))))}
                className={`${FIELD} w-16`}
              />
            )}
            <Button label="Take power" onClick={take} disabled={busy || !answer || !!why || undecided(answer.pick, choice) || !canPay(karma, power?.karma ?? 0)}>
              Take{power ? ` (${cost(power)})` : ""}
            </Button>
          </Finder>
          {answer?.pick && (
            <div className="mb-3 text-xs font-mono text-cyber-text-dim">
              <ChoiceField pick={answer.pick} value={choice} onChange={setChoice} />
            </div>
          )}
          <Problem text={offers.error || offer.error || why} />
        </>
      )}
      <PowerLines
        powers={critter.powers}
        action={(p) => p.granted || <Remove name={p.name} disabled={busy} onClick={() => remove(p)} />}
      />
    </Block>
  );
}
