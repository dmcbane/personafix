import { useState } from "react";
import type { ComputedCharacter, Contact, LedgerEvent, Score, Standing } from "../../store/types";
import { Button, Count, FIELD, Text } from "../magic/parts";
import { nameOf } from "../people/contact";
import { num, t } from "../../lang";
import { pageShown } from "./ui";

/** What a score does while it is in a range. */
export interface Band {
  what: Standing;
  from: number | null;
  to: number | null;
  effect: string;
  page: string;
}

export const effectsOf = (bands: Band[], score: Score) =>
  bands
    .filter((b) => b.what === score.what && score.total >= (b.from ?? -Infinity) && score.total <= (b.to ?? Infinity))
    .map((b) => `${b.effect} (${b.page})`);

interface Props {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (...events: LedgerEvent[]) => Promise<void>;
}

const d6 = () => Math.floor(Math.random() * 6) + 1;
const BRIBE = 1000;

/** Heat after a session and ways to lower it (p. 236-237), and reputation bought (Companion p. 193). */
export function StandingActions({ saved, applying, apply, spreads }: Props & { spreads: boolean }) {
  const { scores } = saved.people;
  const [faction, setFaction] = useState("");
  const [modifier, setModifier] = useState(0);
  const [rolled, setRolled] = useState("");
  const [bribes, setBribes] = useState(1);
  const [helper, setHelper] = useState("");

  const total = (what: Standing) => scores.find((s) => s.what === what && s.faction === faction)?.total ?? 0;
  const heat = total("Heat");
  const reputation = total("Reputation");
  // What it costs is part of the event, so that both can be taken back.
  const changed = (what: Standing, by: number, reason: string, cost: { karma?: number; nuyen?: number; helper?: string } = {}): LedgerEvent => ({
    ReputationChanged: { what, by, faction, reason, spreads, ...cost },
  });

  const roll = async () => {
    // So low that nothing can be noticed, which speaks well of the team.
    if (modifier <= -4) {
      setRolled(t("Nothing was noticed: +1 reputation"));
      return apply(changed("Reputation", 1, "Unnoticed work"));
    }
    const dice = [d6(), d6()];
    const sum = dice[0] + dice[1] + modifier;
    const by = sum >= 15 ? 2 : sum >= 9 ? 1 : 0;
    const all = { dice: dice.join(" + "), sum, by };
    setRolled(by ? t("Rolled {dice}, {sum} in all: +{by} heat", all) : t("Rolled {dice}, {sum} in all: no more heat", all));
    if (by) await apply(changed("Heat", by, "After the session"));
  };
  // Negative reputation costs by its size.
  const price = BRIBE * Math.abs(reputation < 0 ? reputation : reputation + 1);
  const karma = saved.total_karma_earned - saved.total_karma_spent;
  const helpers = saved.base.contacts.filter((c) => c.connection >= 3 && c.loyalty > 1);
  const by = helpers.find((c) => c.id === helper);
  const factions = [...new Set(scores.map((s) => s.faction).filter(Boolean))];
  return (
    <div className="space-y-2 my-3">
      {factions.length > 0 && (
        <select aria-label={t("With whom")} value={faction} onChange={(e) => setFaction(e.target.value)} className={FIELD}>
          <option value="">{t("Everyone")}</option>
          {factions.map((f) => <option key={f} value={f}>{f}</option>)}
        </select>
      )}
      <div className="flex gap-3 flex-wrap items-center">
        <Count label={t("Heat modifier of the session")} value={modifier} min={-10} max={10} onChange={setModifier} />
        <Button disabled={applying} onClick={roll}>{t("Roll for heat")}</Button>
        <Text>{rolled || t("What counts: p. {page}", { page: 236 })}</Text>
      </div>
      <div className="flex gap-3 flex-wrap items-center">
        <Count label={t("Bribes of 1,000¥")} value={bribes} min={1} max={100} onChange={setBribes} />
        <Button
          disabled={applying || bribes > heat || saved.nuyen < bribes * BRIBE}
          onClick={() => apply(changed("Heat", -bribes, "Bribes against heat", { nuyen: bribes * BRIBE }))}
        >
          {t("Pay the bribes")}
        </Button>
        <Button disabled={applying || heat === 0} onClick={() => apply(changed("Heat", -1, "Lay low for a month"))}>
          {t("Lie low for a month")}
        </Button>
        <Text>{t("at most three times a year")}</Text>
      </div>
      {helpers.length > 0 && (
        <div className="flex gap-3 flex-wrap items-center">
          <select aria-label={t("Who helps")} value={helper} onChange={(e) => setHelper(e.target.value)} className={FIELD}>
            <option value="">{t("A contact in law enforcement or security…")}</option>
            {helpers.map((c) => <option key={c.id} value={c.id}>{nameOf(c)}</option>)}
          </select>
          <Button
            disabled={applying || !by || heat === 0}
            onClick={() => by && apply(changed("Heat", -2, `${by.name || by.archetype || "Unnamed contact"} helped`, { helper: by.id }))}
          >
            {t("Ask for 2 less heat, for 1 Loyalty")}
          </Button>
        </div>
      )}
      <div className="flex gap-3 flex-wrap items-center">
        <Button
          disabled={applying || karma < 1 || saved.nuyen < price}
          onClick={() => apply(changed("Reputation", 1, "Better reputation", { karma: 1, nuyen: price }))}
        >
          {t("Work on your reputation for {cost}¥ and 1 karma", { cost: num(price) })}
        </Button>
        <Text>{t("takes two weeks")}</Text>
      </div>
    </div>
  );
}

/** Favours a contact owes: bought, asked for, or spent on Loyalty, and helping one to more
    Connection (Companion p. 162 and 173-175). */
export function Favours(props: Props & { contact: Contact }) {
  return props.contact.group ? <GroupFavours {...props} /> : <OwnFavours {...props} />;
}

function OwnFavours({ contact, saved, applying, apply }: Props & { contact: Contact }) {
  const save = (part: Partial<Contact>, karma: number, nuyen: number, reason: string) =>
    apply({ ContactSaved: { contact: { ...contact, ...part }, karma, nuyen, reason } });
  const { favors, loyalty } = contact;
  const karma = saved.total_karma_earned - saved.total_karma_spent;
  const price = 1000 * contact.connection;
  const name = nameOf(contact);
  const next = loyalty + 1;
  const lately = saved.people.favors[contact.id] ?? { used: 0, bought: 0 };
  const better = saved.people.helping[contact.id];
  return (
    <>
      <Button label={t("Favour of {name} for karma", { name })} disabled={applying || karma < 1} onClick={() => save({ favors: favors + 1 }, 1, 0, "A favour")}>
        {t("Favour: 1 karma")}
      </Button>
      <Button label={t("Favour of {name} for nuyen", { name })} disabled={applying || saved.nuyen < price} onClick={() => save({ favors: favors + 1 }, 0, price, "A favour")}>
        {t("or {cost}¥", { cost: num(price) })}
      </Button>
      <Button label={t("Ask {name} for a favour", { name })} disabled={applying} onClick={() => save({ favors: favors - 1 }, 0, 0, "Asked for a favour")}>
        {t("Ask for a favour")}
      </Button>
      {lately.bought > 1 && <Text>{t("Only one favour a week can be bought.")} (SWC {pageShown(173)})</Text>}
      {lately.used > 0 && <Text>{t("Favours this month: {used} of {most}", { used: lately.used, most: loyalty })}</Text>}
      {lately.used > loyalty && <Text>{t("That is more than Loyalty: do a small favour in return, or lose a point of Loyalty.")} (SWC {pageShown(174)})</Text>}
      {favors >= next && next <= 12 && (
        <Button label={t("More Loyalty of {name}", { name })} disabled={applying} onClick={() => save({ loyalty: next, favors: favors - next }, 0, 0, "More Loyalty for favours")}>
          {t("Loyalty {next} for {next} favours", { next })}
        </Button>
      )}
      {better && (
        <Button
          label={t("Help {name} to more Connection", { name })}
          disabled={applying || karma < better.connection || saved.nuyen < better.nuyen}
          onClick={() => save({ connection: better.connection, favors: favors + better.connection }, better.connection, better.nuyen, "Better connected")}
        >
          {t("Connection {n}: {n} karma, {cost}¥ and {n} weeks", { n: better.connection, cost: num(better.nuyen) })}
        </Button>
      )}
    </>
  );
}

/** What a group does in a month, and what it asks for (Companion p. 175-176). */
function GroupFavours({ contact, saved, applying, apply }: Props & { contact: Contact }) {
  const save = (part: Partial<Contact>, nuyen: number, reason: string) =>
    apply({ ContactSaved: { contact: { ...contact, ...part }, karma: 0, nuyen, reason } });
  const { loyalty } = contact;
  const name = nameOf(contact);
  const used = saved.people.favors[contact.id]?.used ?? 0;
  const dues = saved.people.dues[contact.id];
  const less = (reason: string) =>
    loyalty > 1 ? save({ loyalty: loyalty - 1 }, 0, reason) : apply({ ContactLost: { contact_id: contact.id, reason: "Left the group" } });
  // A quality can hold on to the group, or to its Loyalty.
  const fixed = contact.fixed_loyalty > 0 || (loyalty <= 1 && !!contact.brought_by);
  return (
    <>
      <Button label={t("Ask {name} for a favour", { name })} disabled={applying} onClick={() => save({ favors: contact.favors - 1 }, 0, "Asked for a favour")}>
        {t("Ask for a favour")}
      </Button>
      {used > 0 && <Text>{t("Favours this month: {used} of {most}", { used, most: loyalty })}</Text>}
      {used > loyalty && (
        <>
          <Text>{t("That is more than Loyalty: 1 Loyalty less until the end of next month. Twice Loyalty is the most.")} (SWC {pageShown(176)})</Text>
          <Button label={t("Too many favours of {name}", { name })} disabled={applying || fixed} onClick={() => less("Too many favours")}>
            {t("Loyalty −1")}
          </Button>
        </>
      )}
      {dues && (
        <>
          <Text>
            {dues.days > 0
              ? t("Every month: {cost}¥, days: {days}", { cost: num(dues.nuyen), days: num(dues.days) })
              : t("Every month: the usual dues")} (SWC {pageShown(175)})
          </Text>
          {dues.nuyen > 0 && (
            <Button label={t("Pay the dues of {name}", { name })} disabled={applying || saved.nuyen < dues.nuyen} onClick={() => save({}, dues.nuyen, "Group dues")}>
              {t("Pay for a month")}
            </Button>
          )}
          <Button label={t("Obligations to {name} not met", { name })} disabled={applying || fixed} onClick={() => less("Obligations not met")}>
            {loyalty > 1 ? t("Not met: Loyalty −1") : t("Not met: out of the group")}
          </Button>
        </>
      )}
    </>
  );
}
