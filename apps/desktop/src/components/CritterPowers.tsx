import { useState, type ReactNode } from "react";
import type { CharacterDraft, CritterPower, CritterPowers, OwnedItem } from "../store/types";
import ChoiceField, { undecided, type Pick } from "./ChoiceField";
import { Block, Button, canPay, FIELD, Finder, Line, Problem, Remove, useAnswer } from "./magic/parts";
import { anything, name as named, said, t, tn, type Said } from "../lang";

const POWER = "critterpowers/powers";

interface PowerOffer {
  id: string;
  name: string;
  category: string;
  karma: number;
  points: number | null;
  /** What this one is for; "": the player says. */
  choice: string;
  /** Critters of this kind usually have some of these. */
  optional: boolean;
  blocked: Said[];
}

/** Several can be the same power for different things. */
const keyOf = (o: PowerOffer) => (o.optional ? `${o.id}:${o.choice}` : o.id);
const nameOf = (o: PowerOffer) => (o.choice ? `${o.name} (${o.choice})` : o.name);
const shownOf = (o: PowerOffer) => powerLabel({ ...o, rating: 0 });

export const powerLabel = ({ name, rating, choice }: { name: string; rating: number; choice: string }) =>
  [named(POWER, name), rating > 0 ? rating : "", choice && `(${anything(choice)})`].filter(Boolean).join(" ");

/** The powers with what each is like. */
export function PowerLines({ powers, action }: { powers: CritterPower[]; action?: (power: CritterPower) => ReactNode }) {
  return powers.map((p, i) => (
    <Line key={p.item_id || i} about={{ kinds: POWER, name: p.name, source: p.source }} name={powerLabel(p)} details={[p.details, `${p.source} ${p.page}`, p.item_id ? "" : t("while the drug lasts")].filter(Boolean).join(" · ")}>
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
  choose,
  remove,
}: {
  character: CharacterDraft;
  critter: CritterPowers;
  /** Karma to spend; null for a draft. */
  karma: number | null;
  busy: boolean;
  career?: boolean;
  add: (item: OwnedItem, karma: number) => void;
  /** What a power the critter has anyway is for. */
  choose: (item: OwnedItem, choice: string) => void;
  remove: (power: CritterPower) => void;
}) {
  const [chosen, setChosen] = useState("");
  const [rating, setRating] = useState(1);
  const [choice, setChoice] = useState("");
  const offers = useAnswer<PowerOffer[]>("list_critter_powers", critter.open ? { draft: character } : null);
  const all = offers.answer ?? [];
  const power = all.find((o) => keyOf(o) === chosen);
  const order = power && { kind: POWER, name: power.name, id: power.id, rating, career };
  const offer = useAnswer<{ item: OwnedItem; pick: Pick | null; rating_range: [number, number] | null }>(
    "offer_item",
    order ? { draft: character, order, holder: null } : null,
  );
  if (!critter.open && critter.powers.length === 0) return null;

  const { answer } = offer;
  const cost = (o: PowerOffer) => (o.points === null ? t("{n} karma", { n: o.karma }) : tn(o.points, "{n} power point", "{n} power points"));
  const why = power?.blocked.map(said).join("; ") ?? "";
  const take = () => {
    if (!answer || !power) return;
    add({ ...answer.item, choice }, power.karma);
    setChosen("");
    setChoice("");
  };
  return (
    <Block title={t("Critter Powers")} note={critter.points && t("{used} of {total} power points used", { used: critter.points[0], total: critter.points[1] })}>
      {critter.open && (
        <>
          <Finder
            what={t("critter powers")}
            kinds={POWER}
            options={all.map((o) => ({ value: keyOf(o), entry: { id: o.id, name: o.name }, name: nameOf(o), shown: shownOf(o), details: o.blocked.length > 0 ? o.blocked.map(said).join("; ") : `${o.optional ? t("optional") : named("critterpowers/categories", o.category)}, ${cost(o)}` }))}
            value={chosen}
            onChange={(key) => { setChosen(key); setChoice(all.find((o) => keyOf(o) === key)?.choice ?? ""); setRating(1); }}
          >
            {answer?.rating_range && (
              <input
                type="number"
                aria-label={t("Rating of the power")}
                min={answer.rating_range[0]}
                max={answer.rating_range[1]}
                value={rating}
                onChange={(e) => setRating(Math.max(1, Math.round(Number(e.target.value))))}
                className={`${FIELD} w-16`}
              />
            )}
            <Button label={t("Take power")} onClick={take} disabled={busy || !answer || !!why || (!power?.choice && undecided(answer.pick, choice)) || !canPay(karma, power?.karma ?? 0)}>
              {t("Take")}{power ? ` (${cost(power)})` : ""}
            </Button>
          </Finder>
          {answer?.pick && !power?.choice && (
            <div className="mb-3 text-xs font-mono text-cyber-text-dim">
              <ChoiceField pick={answer.pick} value={choice} onChange={setChoice} />
            </div>
          )}
          <Problem text={offers.error || offer.error || why} />
        </>
      )}
      <PowerLines
        powers={critter.powers}
        action={(p) => {
          const open = p.choice ? undefined : character.items.find((i) => i.id === p.item_id && asks(i));
          return (
            <>
              {open && <Choose character={character} item={open} busy={busy} choose={(choice) => choose(open, choice)} />}
              {p.granted || <Remove name={named(POWER, p.name)} disabled={busy} onClick={() => remove(p)} />}
            </>
          );
        }}
      />
    </Block>
  );
}

/** Powers whose player says what they are for. */
const asks = (item: OwnedItem) => {
  const bonus = (item.data as { bonus?: unknown }).bonus;
  return !!bonus && typeof bonus === "object" && ("selectspell" in bonus || "selecttext" in bonus);
};

function Choose({ character, item, busy, choose }: { character: CharacterDraft; item: OwnedItem; busy: boolean; choose: (choice: string) => void }) {
  const [choice, setChoice] = useState("");
  const order = { kind: POWER, name: item.name, id: item.catalog_id, rating: item.rating };
  const { answer, error } = useAnswer<{ pick: Pick | null }>("offer_item", { draft: character, order, holder: null });
  if (error) return <Problem text={error} />;
  if (!answer?.pick) return null;
  return (
    <span className="flex flex-wrap items-center gap-2 text-xs font-mono text-cyber-text-dim">
      <ChoiceField pick={answer.pick} value={choice} onChange={setChoice} />
      <Button label={t("Choose for {name}", { name: named(POWER, item.name) })} disabled={busy || !choice.trim()} onClick={() => choose(choice.trim())}>{t("Choose")}</Button>
    </span>
  );
}
