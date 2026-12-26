import { useState } from "react";
import type { ComputedCharacter, LedgerEvent, OwnedItem, Sr6Magic } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import type { RollResult } from "../DiceRoller";
import { spendReagents, lacking } from "./drams";
import ObjectPicker from "./ObjectPicker";
import { Button, Check, Count, FIELD, Problem, Text, useAnswer } from "../magic/parts";
import { pageShown } from "./ui";
import { name as shown, num, t, tn } from "../../lang";

const GEAR = "gear/gears";
const FOCI = "Foci";

interface Props {
  saved: ComputedCharacter;
  magic: Sr6Magic;
  busy: boolean;
  apply: (events: LedgerEvent[]) => void;
  act: (pool: number, label: string) => RollResult;
  roll: (pool: number, label: string) => RollResult;
  resist: (what: string, value: number, dice?: number, physical?: boolean | null) => void;
}

/** Making a focus, from its formula to the karma that finishes it (p. 151-152). */
export default function Enchant({ saved, magic, busy, apply, act, roll, resist }: Props) {
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const [force, setForce] = useState(1);
  /** 0: not looked up yet. */
  const [resists, setResists] = useState(0);
  const [made, setMade] = useState(0);
  /** Essence lost by a critical glitch. */
  const [essence, setEssence] = useState(0);
  const { answer, error } = useAnswer<{ name: string; category: string }[]>("list_items", { edition: "SR6", kind: GEAR });
  const foci = (answer ?? []).filter((o) => o.category === FOCI);
  const order = { kind: GEAR, name, rating: force, quantity: 1, choice, career: true };
  const draft = { ...saved.base, creation_points_spent: 0, nuyen_spent: 0 };
  const offer = useAnswer<{ item: OwnedItem; pick: Pick | null }>("offer_item", name ? { draft, order, holder: null } : null);
  const { answer: formula, error: formulaError } = useAnswer<string | null>("sr6_focus_formula", {});
  const recipe = name && formula ? { ...order, name: formula, choice: name } : null;
  const recipeOffer = useAnswer<{ item: OwnedItem; cost: number }>("offer_item", recipe ? { draft, order: recipe, holder: null } : null);
  const has = saved.base.items.some((i) => i.data.costOfFocusMultiplier !== undefined && i.choice === name && i.rating === force);
  const [given, setGiven] = useState(false);
  const price = Math.ceil(recipeOffer.answer?.cost ?? 0);
  const buy = () => {
    const item = recipeOffer.answer?.item;
    if (item) apply([{ ItemAcquired: { item: { ...item, id: crypto.randomUUID() }, parent_id: null, nuyen: price, karma: 0 } }]);
  };
  const pick = offer.answer?.pick ?? null;
  const pool = magic.rolls.find((r) => r.name === "Make a focus")!.pool;
  const each = Number(/\*\s*(\d+)/.exec(String(offer.answer?.item.data.bondingKarma ?? ""))?.[1] ?? 1);
  const reagents = Math.max(force, each * force);
  const short = name ? lacking(magic, reagents) : "";
  const open = offer.answer !== null && !undecided(pick, choice);
  const reset = (to: string) => {
    setName(to);
    setChoice("");
    setMade(0);
    setEssence(0);
    setGiven(false);
  };
  const craft = () => {
    const mine = act(pool, t("Make {name}", { name: shown(GEAR, name) }));
    const against = roll(force + resists, t("Force {force} and its material", { force })).hits;
    setMade(Math.min(force, Math.max(0, mine.hits - against)));
    // The magic takes some of its maker along (p. 152).
    const gone = mine.isCriticalGlitch ? Math.min(100, saved.computed_attributes.essence) : 0;
    const lost: LedgerEvent[] = gone > 0 ? [{ EssenceLost: { amount: gone, reason: `Making ${name} went wrong` } }] : [];
    setEssence(gone);
    apply([...spendReagents(magic, reagents), ...lost]);
    // A glitch leaves nothing to resist with.
    resist(t("making {name}", { name: shown(GEAR, name) }), force + 2 * against, mine.isGlitch || mine.isCriticalGlitch ? 0 : undefined, false);
  };
  const finish = () => {
    const item = offer.answer?.item;
    if (!item) return;
    const own = { ...item, id: crypto.randomUUID(), rating: made, choice, bonded: false, active: false };
    apply([{ ItemAcquired: { item: own, parent_id: null, nuyen: 0, karma: made } }]);
    reset("");
  };
  return (
    <div className="border-t border-cyber-border pt-3">
      <h3 className="text-cyber-blue font-mono text-xs font-semibold mb-2">{t("Make a focus")}</h3>
      <div className="flex flex-wrap items-center gap-3 text-xs font-mono text-cyber-text-dim">
        <select aria-label={t("Focus to make")} value={name} onChange={(e) => reset(e.target.value)} className={FIELD}>
          <option value="">{t("Choose a focus…")}</option>
          {foci.map((o) => <option key={o.name} value={o.name}>{shown(GEAR, o.name)}</option>)}
        </select>
        {pick && <ChoiceField pick={pick} value={choice} onChange={setChoice} />}
        <Count label={t("Force of the formula")} value={force} min={1} max={Math.max(1, magic.magic)} onChange={(n) => { setForce(n); setMade(0); }} />
        <ObjectPicker label={t("What the focus is made of")} value={resists} onChange={setResists} />
        <Button label={t("Craft the focus")} disabled={busy || !open || resists < 1 || !(has || given)} onClick={craft}>{t("Craft ({pool} dice)", { pool })}</Button>
        <Count label={t("Force reached")} value={made} max={force} onChange={setMade} />
        <Button label={t("Finish the focus")} disabled={busy || !open || made < 1} onClick={finish}>{t("Finish it ({made} karma)", { made })}</Button>
      </div>
      {name && !has && (
        <div className="flex flex-wrap items-center gap-3 mt-2">
          <Button label={t("Buy the formula")} disabled={busy || !recipeOffer.answer || price > saved.nuyen} onClick={buy}>
            {t("Buy the formula ({price}¥)", { price: num(price) })}
          </Button>
          <Check checked={given} onChange={setGiven}>{t("I have it from someone else")}</Check>
        </div>
      )}
      {essence > 0 && <p className="mt-2 text-xs text-cyber-red">{t("Critical glitch: {essence} Essence is lost.", { essence: num(essence / 100, 2) })}</p>}
      {name && (
        <p className="mt-2">
          <Text>
            {[
              has && t("You have its formula"),
              tn(force, "{n} day in a lodge of Force {force} or more", "{n} days in a lodge of Force {force} or more", { force }),
              t("{drams} drams of reagents", { drams: reagents }),
              t("no Edge for this test"),
              t("bonding it comes later"),
              pageShown(151),
            ].filter(Boolean).join(" · ")}
          </Text>
        </p>
      )}
      <Problem text={error || offer.error || formulaError || recipeOffer.error || short} />
    </div>
  );
}
