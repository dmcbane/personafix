import { useState } from "react";
import { k, name, t, tn } from "../../lang";
import type { ComputedCharacter, LedgerEvent, Score } from "../../store/types";
import { Block, Button, Count, FIELD, Text } from "../magic/parts";
import Suggest from "../Suggest";
import { most, nameOf, newContact } from "./contact";

/** What a faction hears about, and what it thinks of it (Cutting Aces p. 157-159). */
const DEEDS: [string, number][] = [
  [k("A bargain kept"), 1],
  [k("A bargain not kept"), -2],
  [k("A con nobody noticed"), 1],
  [k("A quick con that came out"), -3],
  [k("A long con that came out"), -5],
  [k("Another week of that con"), -1],
  [k("Threatened a member"), -1],
  [k("Hurt a member"), -2],
  [k("Killed a member, and they know"), -10],
  [k("Helped its goals"), 2],
  [k("Set its goals back"), -2],
];

/** What reputation pays for (p. 159-161). */
const PRICES = { connection: 10, contact: 20, cred: 10, notoriety: 20, asked: 2, given: 3 };

const signed = (n: number) => (n > 0 ? `+${n}` : `−${-n}`);

/** SR5: how members of a faction meet the character. */
export function attitudeShown(score: Score): string[] {
  const { attitude } = score;
  if (!attitude) return [];
  const steps = Math.abs(attitude);
  const text = attitude > 0
    ? tn(steps, "Its members are {n} step friendlier (core p. 140)", "Its members are {n} steps friendlier (core p. 140)")
    : tn(steps, "Its members are {n} step less friendly (core p. 140)", "Its members are {n} steps less friendly (core p. 140)");
  return [text];
}

/** SR5: reputation with a faction, from Cutting Aces p. 156-161. */
export default function Factions({ saved, applying, apply }: { saved: ComputedCharacter; applying: boolean; apply: (...events: LedgerEvent[]) => Promise<void> }) {
  const known = saved.people.scores.filter((s) => s.what === "Reputation" && s.faction);
  const [written, setWritten] = useState("");
  const [deed, setDeed] = useState(0);
  const [times, setTimes] = useState(1);
  const [helped, setHelped] = useState("");
  const faction = written.trim();
  const left = known.find((s) => s.faction === faction)?.total ?? 0;
  const [what, each] = DEEDS[deed];

  const spend = (price: number, reason: string): LedgerEvent => (
    { ReputationChanged: { what: "Reputation", by: -price, faction, reason, spent: true } });
  const change = (what: "StreetCred" | "Notoriety", by: number, reason: string): LedgerEvent => (
    { ReputationChanged: { what, by, faction: "", reason } });
  const cannot = (price: number) => applying || !faction || left < price;

  const contacts = saved.base.contacts.filter((c) => !c.enemy && !c.pet && c.connection < most("SR5")[0]);
  const contact = contacts.find((c) => c.id === helped);
  const vouch = () => contact && apply(
    spend(PRICES.connection, "Vouched for a contact"),
    { ContactSaved: { contact: { ...contact, connection: contact.connection + 1 }, karma: 0, nuyen: 0, reason: "Vouched for a contact" } },
  );
  const introduce = () => apply(
    spend(PRICES.contact, "Introduced by a faction"),
    { ContactSaved: { contact: { ...newContact(1, 1), name: t("Someone from {faction}", { faction }), group_name: faction }, karma: 0, nuyen: 0, reason: "Introduced by a faction" } },
  );

  return (
    <div className="mt-6">
      <Block title={t("Factions")} note={t("{book}, p. {page}", { book: name("books/books", "Cutting Aces"), page: "156–161" })}>
        <div className="flex gap-2 flex-wrap items-center">
          <Suggest value={written} onChange={setWritten} options={known.map((s) => s.faction)} placeholder={t("Name of the faction")} />
          <select aria-label={t("What it heard")} value={deed} onChange={(e) => setDeed(Number(e.target.value))} className={FIELD}>
            {DEEDS.map(([name, by], at) => <option key={name} value={at}>{t(name)} ({signed(by)})</option>)}
          </select>
          <Count label={t("Times")} value={times} min={1} max={99} onChange={setTimes} />
          <Button
            disabled={applying || !faction}
            onClick={async () => {
              await apply({ ReputationChanged: { what: "Reputation", by: each * times, faction, reason: what } });
              setTimes(1);
            }}
          >
            {t("The word gets around ({by})", { by: signed(each * times) })}
          </Button>
        </div>
        {faction && left > 0 && (
          <div className="mt-3 space-y-2">
            <Text>{t("To spend with {faction}: {n}", { n: left, faction })}</Text>
            <div className="flex gap-2 flex-wrap items-center">
              <select aria-label={t("Contact it vouches for")} value={helped} onChange={(e) => setHelped(e.target.value)} className={FIELD}>
                <option value="">{t("A contact from the faction")}</option>
                {contacts.map((c) => <option key={c.id} value={c.id}>{nameOf(c)} ({c.connection})</option>)}
              </select>
              <Button disabled={cannot(PRICES.connection) || !contact} onClick={() => void vouch()}>{t("Connection +1 for {n}", { n: PRICES.connection })}</Button>
              <Text>{t("Once a month for each contact")}</Text>
            </div>
            <div className="flex gap-2 flex-wrap items-center">
              <Button disabled={cannot(PRICES.contact)} onClick={() => void introduce()}>{t("Meet a new contact for {n}", { n: PRICES.contact })}</Button>
              <Button disabled={cannot(PRICES.cred)} onClick={() => void apply(spend(PRICES.cred, "A good word for the street"), change("StreetCred", 1, "A good word for the street"))}>
                {t("Street cred +1 for {n}", { n: PRICES.cred })}
              </Button>
              <Button disabled={cannot(PRICES.notoriety)} onClick={() => void apply(spend(PRICES.notoriety, "A good word against the rumours"), change("Notoriety", -1, "A good word against the rumours"))}>
                {t("Notoriety −1 for {n}", { n: PRICES.notoriety })}
              </Button>
              <Button disabled={cannot(PRICES.asked)} onClick={() => void apply(spend(PRICES.asked, "Asked for a service"))}>{t("Ask for a service for {n}", { n: PRICES.asked })}</Button>
              <Button disabled={cannot(PRICES.given)} onClick={() => void apply(spend(PRICES.given, "Got the service"))}>{t("The service was done, for {n}", { n: PRICES.given })}</Button>
            </div>
          </div>
        )}
      </Block>
    </div>
  );
}
