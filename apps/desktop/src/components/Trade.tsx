import { useEffect, useState } from "react";
import type { ComputedCharacter, Contact, OwnedItem } from "../store/types";
import { num, t } from "../lang";
import { contactPays, delivery, express, extraDice, fenced, heatOfSale, marked, sixthMarkup, soldYourself } from "../trade";
import { Button, Check, Count, FIELD, Problem, Text, useAnswer } from "./magic/parts";
import { nameOf } from "./people/contact";
import { pageShown } from "./sr6/ui";

interface Worth {
  nuyen: number;
  availability: number;
  legal: boolean;
}

/** Whether there are rules for it here. */
export const trades = (saved: ComputedCharacter) => saved.base.edition !== "SR4";

const helpers = (saved: ComputedCharacter) => saved.base.contacts.filter((c) => !c.enemy && !c.pet);
const highestHeat = (saved: ComputedCharacter) => Math.max(0, ...saved.people.scores.filter((s) => s.what === "Heat").map((s) => s.total));
const dice = (saved: ComputedCharacter, skill: string) => saved.pools.skills.find((s) => s.name === skill && !s.knowledge)?.pool ?? 0;

function Who({ all, value, onChange, nobody }: { all: Contact[]; value: string; onChange: (id: string) => void; nobody: string }) {
  return (
    <select aria-label={t("Through whom")} value={value} onChange={(e) => onChange(e.target.value)} className={FIELD}>
      <option value="">{nobody}</option>
      {all.map((c) => (
        <option key={c.id} value={c.id}>
          {nameOf(c)}: {t("Connection {connection}", { connection: c.connection })}, {t("Loyalty {loyalty}", { loyalty: c.loyalty })}
        </option>
      ))}
    </select>
  );
}

function Wait({ cost, hits }: { cost: number; hits: number }) {
  const { hours, again } = delivery(cost, hits);
  const time = hours >= 24 ? t("days: {n}", { n: num(hours / 24, 1) }) : t("hours: {n}", { n: num(hours, 1) });
  return <Text>{again ? t("Not found. Wait until the next try: {time}", { time }) : t("Delivery: {time}", { time })}</Text>;
}

/** Proposes a price for something that goes. */
export function Selling({ item, saved, propose }: { item: OwnedItem; saved: ComputedCharacter; propose: (nuyen: number) => void }) {
  const edition = saved.base.edition;
  const sixth = edition === "SR6";
  const { answer, error } = useAnswer<Worth>("value_item", { item, edition });
  const all = helpers(saved);
  const [id, setId] = useState("");
  const [hits, setHits] = useState(0);
  const [heat, setHeat] = useState(highestHeat(saved));
  const contact = all.find((c) => c.id === id);
  if (!answer) return <Problem text={error} />;

  const percent = sixth ? contact && fenced(hits, contact.loyalty, heat) : contact ? contactPays(contact.loyalty) : soldYourself(hits);
  const price = Math.floor((answer.nuyen * (percent ?? 0)) / 100);
  const body = /^(cyber|bio)ware\//.test(item.kind);
  return (
    <div className="flex items-center gap-3 flex-wrap w-full">
      <Text>{t("List price {cost}¥, Availability {n}", { cost: num(answer.nuyen), n: answer.availability })}</Text>
      <Who all={all} value={id} onChange={setId} nobody={sixth ? t("Through a contact…") : t("To a buyer you find")} />
      {!contact && !sixth && (
        <Text>
          {t("Find one: Etiquette ({n} dice), 10 hits in all.", { n: dice(saved, "Etiquette") })} {t("Then Negotiation ({n} dice) against theirs.", { n: dice(saved, "Negotiation") })} ({pageShown(418)})
        </Text>
      )}
      {(sixth ? !!contact : !contact) && <Count label={t("Net hits")} value={hits} min={sixth ? 0 : -5} max={30} onChange={setHits} />}
      {sixth && <Count label={t("Heat")} value={heat} max={99} onChange={setHeat} />}
      {percent !== undefined && (
        <Button onClick={() => propose(price)}>{t("{percent} %: {price}¥", { percent, price: num(price) })}</Button>
      )}
      {sixth && contact && (
        <Text>
          {t("Influence, {n} dice, against theirs.", { n: dice(saved, "Influence") })} (SWC {pageShown(194)})
          {" "}{contact.connection <= answer.availability && t("Connection has to be above Availability, or as high for a specialist.")}
          {" "}{heatOfSale(price) > 0 && t("Modifier of the next roll for heat: +{n}", { n: heatOfSale(price) })}
          {" "}{body && t("1 reputation less, unless it was your own.")}
        </Text>
      )}
      {!sixth && answer.legal && answer.availability === 0 && <Text>{t("Hardly anybody pays for what every shop has.")} ({pageShown(418)})</Text>}
    </div>
  );
}

/** What is paid on top of the list price of something, and what that brings. */
export function Buying({ cost, availability, saved, onChange }: { cost: number; availability: string; saved: ComputedCharacter; onChange: (percent: number) => void }) {
  const sixth = saved.base.edition === "SR6";
  const all = helpers(saved);
  const [id, setId] = useState("");
  const [steps, setSteps] = useState(0);
  const [hits, setHits] = useState(1);
  const [heat, setHeat] = useState(highestHeat(saved));
  const [hurry, setHurry] = useState(false);
  const contact = all.find((c) => c.id === id);
  const rating = Number.parseInt(availability, 10) || 0;

  const deal = contact && { connection: contact.connection, loyalty: contact.loyalty, heat };
  const quick = deal && express(deal, steps);
  const sixthPercent = !deal ? 0 : hurry && quick ? quick.percent : sixthMarkup(rating, deal);
  const percent = sixth ? sixthPercent : 25 * steps;
  useEffect(() => onChange(percent), [percent, onChange]);

  return (
    <details data-trade className="mb-4 text-xs text-cyber-text-dim">
      <summary className="cursor-pointer font-mono">{t("Hard to get?")}</summary>
      <div className="flex items-center gap-3 flex-wrap mt-2">
        <Who all={all} value={id} onChange={setId} nobody={sixth ? t("Through a contact…") : t("Look for it yourself")} />
        {!sixth && (
          <>
            <Count label={t("More money, by 25 %")} value={steps} max={12} onChange={setSteps} />
            <Text>
              {contact
                ? t("Their Negotiation and {n} more dice against {rating}. Connection {connection} raises their Social limit.", { n: extraDice(percent), rating, connection: contact.connection })
                : t("Negotiation, {n} dice, against {rating}.", { n: dice(saved, "Negotiation") + extraDice(percent), rating })} ({pageShown(418)})
            </Text>
            <Count label={t("Net hits")} value={hits} min={-1} max={30} onChange={setHits} />
            <Wait cost={cost} hits={hits} />
          </>
        )}
        {sixth && <Count label={t("Heat")} value={heat} max={99} onChange={setHeat} />}
        {sixth && deal && quick && (
          <>
            <Check checked={hurry} onChange={setHurry}>{t("Within the hour")}</Check>
            {hurry && <Count label={t("More money, by 25 %")} value={steps} max={deal.connection} onChange={setSteps} />}
            <Text>
              {hurry
                ? t("They roll {n} dice against {rating}.", { n: quick.dice, rating })
                : t("10 % for each point of heat above Loyalty, 50 % for each point of Availability they can't reach.")} (SWC {pageShown(hurry ? 195 : 194)})
            </Text>
          </>
        )}
        {percent > 0 && <Text>{t("{percent} % on top: {price}¥", { percent, price: num(marked(cost, percent)) })}</Text>}
      </div>
    </details>
  );
}
