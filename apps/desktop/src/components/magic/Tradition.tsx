import { useState } from "react";
import type { OwnedItem } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { MENTOR, PARAGON, STREAM, TRADITION, useMagicOwner } from "./owner";
import { Block, Button, FIELD, Finder, Line, Problem, Remove, useAnswer, useNames } from "./parts";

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

/** A tradition, or a technomancer's stream. */
export function Tradition({ stream = false }: { stream?: boolean }) {
  const { character, magic, resonance, busy, addItem, removeItem } = useMagicOwner();
  const kind = stream ? STREAM : TRADITION;
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const { options, error } = useNames(character.edition, kind);
  const offer = useOffer(kind, name);
  const mine = character.items.find((i) => i.kind === kind);
  const pick = offer.answer?.pick;
  const title = stream ? "Stream" : "Tradition";

  const add = () => {
    if (!offer.answer) return;
    addItem({ ...offer.answer.item, choice }, 0);
    setName("");
    setChoice("");
  };
  if (mine) {
    const spirits = stream ? resonance.sprites : magic.spirits.map((s) => (s.category ? `${s.category}: ${s.name}` : s.name));
    const resist = (stream ? resonance.fading_attributes : magic.drain_attributes).join(" + ");
    return (
      <Block title={title}>
        <Line name={mine.name} details={resist && `${stream ? "fading" : "drain"} ${resist}`}>
          <Remove name={mine.name} disabled={busy} onClick={() => removeItem(mine)} />
        </Line>
        {spirits.length > 0 && <p className="text-xs text-cyber-text-dim">{spirits.join(", ")}</p>}
      </Block>
    );
  }
  return (
    <Block title={title}>
      <Finder what={`${title.toLowerCase()}s`} options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label={`Follow ${title.toLowerCase()}`} onClick={add} disabled={busy || !offer.answer || undecided(pick, choice)}>
          Follow
        </Button>
      </Finder>
      {pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={error || offer.error} />
      {!stream && character.tradition_name && (
        <p className="text-xs text-cyber-text-dim">Written down as {character.tradition_name}. Choose it from the list to use its bonuses.</p>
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
  const [kind, title] = paragon ? [PARAGON, "Paragon"] : [MENTOR, "Mentor Spirit"];
  const { character, busy, addItem, removeItem } = useMagicOwner();
  const [name, setName] = useState("");
  /** Name of the bonus taken from each set, and what it is for. */
  const [taken, setTaken] = useState<Record<string, string>>({});
  const [picked, setPicked] = useState<Record<string, string>>({});
  const { options, error } = useNames(character.edition, kind);
  /** What the bonus everyone gets from it is for. */
  const [choice, setChoice] = useState("");
  const offer = useOffer(kind, name);
  const offered = useAnswer<MentorChoice[]>("list_mentor_choices", name ? { edition: character.edition, kind, name } : null);
  const mine = character.items.find((i) => i.kind === kind);
  const follows = character.qualities.some((q) => q.name.startsWith(title));

  if (mine) {
    return (
      <Block title={title}>
        <Line name={mine.choice ? `${mine.name} (${mine.choice})` : mine.name} details={mine.children.map((c) => (c.choice ? `${c.name} (${c.choice})` : c.name)).join(" · ")}>
          <Remove name={mine.name} disabled={busy} onClick={() => removeItem(mine)} />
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
    <Block title={title}>
      <Finder what={`${title.toLowerCase()}s`} options={options} value={name} onChange={(n) => { setName(n); setChoice(""); setTaken({}); setPicked({}); }}>
        <Button label={`Follow ${title.toLowerCase()}`} onClick={add} disabled={busy || !ready}>
          Follow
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
              aria-label={`Bonus ${s}`}
              value={taken[s] ?? ""}
              onChange={(e) => setTaken({ ...taken, [s]: e.target.value })}
              className={`${FIELD} max-w-full`}
            >
              <option value="">Choose a bonus…</option>
              {choices.filter((c) => c.set === s).map((c) => (
                <option key={c.item.id} value={c.item.name}>{c.item.name}</option>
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
