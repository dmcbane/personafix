import { useState } from "react";
import type { OwnedItem } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { MENTOR, PARAGON, SPIRIT, SPRITE, STREAM, TRADITION, useBlocked, useMagicOwner } from "./owner";
import { Block, Button, FIELD, Finder, learnedName, Line, Problem, Remove, useAnswer, useNames } from "./parts";
import { k, name as named, t } from "../../lang";

interface Offered {
  item: OwnedItem;
  pick: Pick | null;
}

/** An item of a kind that is learned rather than bought. What was picked is added by the caller. */
export function useOffer(kind: string, name: string) {
  const { character } = useMagicOwner();
  const order = { kind, name };
  return useAnswer<Offered>("offer_item", name ? { draft: character, order, holder: null } : null);
}

/** How the kinds are called: one, some, and taking one. */
const STREAMS = [k("Stream"), k("streams"), k("Follow stream")];
const TRADITIONS = [k("Tradition"), k("traditions"), k("Follow tradition")];
const PARAGONS = [k("Paragon"), k("paragons"), k("Follow paragon")];
const MENTORS = [k("Mentor Spirit"), k("mentor spirits"), k("Follow mentor spirit")];

/** The kinds of spells a tradition has a spirit for, and where its data has them. */
const SPIRIT_FOR = { Combat: "spiritcombat", Detection: "spiritdetection", Health: "spirithealth", Illusion: "spiritillusion", Manipulation: "spiritmanipulation" };

/** A tradition of the player's own leaves its spirits open, as it does its drain. */
const asksSpirits = (item?: OwnedItem) => {
  const data = item?.data as { drain?: string; spirits?: unknown } | undefined;
  return !!data && data.drain === "" && data.spirits !== undefined && !(data.spirits && typeof data.spirits === "object" && Object.values(data.spirits).some(Boolean));
};

/** A tradition, or a technomancer's stream. */
export function Tradition({ stream = false }: { stream?: boolean }) {
  const { character, magic, resonance, busy, addItem, removeItem } = useMagicOwner();
  const kind = stream ? STREAM : TRADITION;
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const [called, setCalled] = useState<Record<string, string>>({});
  const { options, error } = useNames(character.edition, kind);
  const blocked = useBlocked(kind);
  const offer = useOffer(kind, name);
  const own = !stream && asksSpirits(offer.answer?.item);
  const callable = useNames(character.edition, "traditions/spirits");
  const mine = character.items.find((i) => i.kind === kind);
  const pick = offer.answer?.pick;
  const [title, some, follow] = stream ? STREAMS : TRADITIONS;

  const add = () => {
    if (!offer.answer) return;
    const { item } = offer.answer;
    addItem({ ...item, choice, ...(own && { data: { ...item.data, spirits: called } }) }, 0);
    setName("");
    setChoice("");
    setCalled({});
  };
  if (mine) {
    const spirit = (type: string) => named([stream ? SPRITE : SPIRIT, "critters/metatypes"], type);
    const spirits = stream ? resonance.sprites.map(spirit) : magic.spirits.map((s) => (s.category ? `${named("spells/categories", s.category)}: ${spirit(s.name)}` : spirit(s.name)));
    const resist = (stream ? resonance.fading_attributes : magic.drain_attributes).map((code) => t(code)).join(" + ");
    return (
      <Block title={t(title)}>
        <Line about={{ kinds: kind, id: mine.catalog_id, name: mine.name }} name={named(kind, mine.name)} details={resist && (stream ? t("fading {fading}", { fading: resist }) : t("drain {drain}", { drain: resist }))}>
          <Remove name={named(kind, mine.name)} disabled={busy} onClick={() => removeItem(mine)} />
        </Line>
        {spirits.length > 0 && <p className="text-xs text-cyber-text-dim">{spirits.join(", ")}</p>}
      </Block>
    );
  }
  return (
    <Block title={t(title)}>
      <Finder what={t(some)} kinds={kind} options={options.map((o) => ({ ...o, blocked: blocked.why(o.name) }))} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label={t(follow)} onClick={add} disabled={busy || !offer.answer || !!blocked.why(name) || undecided(pick, choice)}>
          {t("Follow")}
        </Button>
      </Finder>
      {pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={pick} value={choice} onChange={setChoice} />
        </div>
      )}
      {own && (
        <div className="mb-3 flex flex-wrap gap-3 text-xs font-mono text-cyber-text-dim">
          <p className="w-full">{t("It can call one spirit for each kind of spell. What is left open stays empty.")}</p>
          {Object.entries(SPIRIT_FOR).map(([category, field]) => {
            const label = named("spells/categories", category);
            return (
              <label key={field} className="flex items-center gap-2">
                {label}
                <select aria-label={t("Spirit for {category}", { category: label })} value={called[field] ?? ""} onChange={(e) => setCalled({ ...called, [field]: e.target.value })} className={FIELD}>
                  <option value="">{t("Choose…")}</option>
                  {callable.options.map((o) => <option key={o.name} value={o.name}>{named([SPIRIT, "critters/metatypes"], o.name)}</option>)}
                </select>
              </label>
            );
          })}
        </div>
      )}
      <Problem text={error || offer.error || blocked.error || callable.error} />
      {!stream && character.tradition_name && (
        <p className="text-xs text-cyber-text-dim">{t("Written down as {name}. Choose it from the list to use its bonuses.", { name: named(kind, character.tradition_name) })}</p>
      )}
    </Block>
  );
}

interface MentorChoice {
  set: string;
  item: OwnedItem;
  pick: Pick | null;
}

/** A mentor spirit, or a technomancer's paragon. */
export function Mentor({ paragon = false }: { paragon?: boolean }) {
  const kind = paragon ? PARAGON : MENTOR;
  // The title is also what the quality's name begins with.
  const [title, some, follow] = paragon ? PARAGONS : MENTORS;
  const { character, busy, addItem, removeItem } = useMagicOwner();
  const [name, setName] = useState("");
  /** Name of the bonus taken from each set, and what it is for. */
  const [taken, setTaken] = useState<Record<string, string>>({});
  const [picked, setPicked] = useState<Record<string, string>>({});
  const { options, error } = useNames(character.edition, kind);
  const blocked = useBlocked(kind);
  /** What the bonus everyone gets from it is for. */
  const [choice, setChoice] = useState("");
  const offer = useOffer(kind, name);
  const offered = useAnswer<MentorChoice[]>("list_mentor_choices", name ? { edition: character.edition, kind, name } : null);
  const mine = character.items.find((i) => i.kind === kind);
  const follows = character.qualities.some((q) => q.name.startsWith(title));

  if (mine) {
    return (
      <Block title={t(title)}>
        <Line about={{ kinds: kind, id: mine.catalog_id, name: mine.name }} name={learnedName(kind, mine.name, mine.choice)} details={mine.children.map((c) => learnedName([c.kind, ""], c.name, c.choice)).join(" · ")}>
          <Remove name={named(kind, mine.name)} disabled={busy} onClick={() => removeItem(mine)} />
        </Line>
        {typeof mine.data.advantage === "string" && <p className="text-xs text-cyber-text-dim">{mine.data.advantage}</p>}
        {typeof mine.data.disadvantage === "string" && <p className="text-xs text-cyber-yellow">{mine.data.disadvantage}</p>}
      </Block>
    );
  }
  if (!follows) return null;

  const pick = offer.answer?.pick;
  const choices = offered.answer ?? [];
  const sets = [...new Set(choices.map((c) => c.set))];
  const chosen = sets.map((s) => choices.find((c) => c.set === s && c.item.name === taken[s]));
  const ready =
    !!offer.answer && !undecided(pick, choice) && !!offered.answer && chosen.every((c) => c && !undecided(c.pick, picked[c.set] ?? ""));
  const add = () => {
    if (!offer.answer) return;
    const children = chosen.flatMap((c) => (c ? [{ ...c.item, choice: picked[c.set] ?? "" }] : []));
    addItem({ ...offer.answer.item, choice, children }, 0);
    setName("");
  };
  return (
    <Block title={t(title)}>
      <Finder what={t(some)} kinds={kind} options={options.map((o) => ({ ...o, blocked: blocked.why(o.name) }))} value={name} onChange={(n) => { setName(n); setChoice(""); setTaken({}); setPicked({}); }}>
        <Button label={t(follow)} onClick={add} disabled={busy || !ready || !!blocked.why(name)}>
          {t("Follow")}
        </Button>
      </Finder>
      {pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={pick} value={choice} onChange={setChoice} />
        </div>
      )}
      {sets.map((s) => {
        const pick = choices.find((c) => c.set === s && c.item.name === taken[s])?.pick;
        return (
          <div key={s} className="mb-3 flex flex-wrap items-center gap-3 text-xs font-mono text-cyber-text-dim">
            <select
              aria-label={t("Bonus {n}", { n: s })}
              value={taken[s] ?? ""}
              onChange={(e) => setTaken({ ...taken, [s]: e.target.value })}
              className={`${FIELD} max-w-full`}
            >
              <option value="">{t("Choose a bonus…")}</option>
              {choices.filter((c) => c.set === s).map((c) => (
                <option key={c.item.id} value={c.item.name}>{named([c.item.kind, ""], c.item.name)}</option>
              ))}
            </select>
            {pick && <ChoiceField pick={pick} value={picked[s] ?? ""} onChange={(v) => setPicked({ ...picked, [s]: v })} />}
          </div>
        );
      })}
      <Problem text={error || offer.error || offered.error} />
    </Block>
  );
}
