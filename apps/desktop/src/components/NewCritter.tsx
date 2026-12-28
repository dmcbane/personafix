import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore, type CharacterSummary, type Edition } from "../store/characterStore";
import type { CharacterDraft, CritterOwner, HouseRules } from "../store/types";
import { fmtErr } from "../utils";
import { Button, FIELD, Finder, Problem, useAnswer } from "./magic/parts";
import { name as named, said, sorted, t, type Said } from "../lang";

interface CritterOption {
  id: string;
  name: string;
  category: string;
  source: string;
  page: string;
  variants: string[];
  /** "Force", "Level", dice such as "2D6", or "" */
  ask: string;
  most: number;
  spirit: boolean;
  sprite: boolean;
  /** SR6: powers to choose from, one for so many points of Force. 0: as many as wanted. */
  optional: string[];
  force_for_power: number;
}

export interface CritterOrder {
  id?: string;
  name?: string;
  variant?: string | null;
  force: number;
  possession?: string;
  blood_spirit?: boolean;
  vessel?: string;
  free_sprite?: boolean;
  mutant?: boolean;
  powers?: string[];
  owner?: CritterOwner | null;
}

/** Makes a critter and opens it in the builder. */
export async function startCritter(edition: Edition, order: CritterOrder, house: HouseRules) {
  const { draft, notes } = await invoke<{ draft: CharacterDraft; notes: Said[] }>("build_critter", { edition, order, house });
  if (notes.length > 0) throw new Error(notes.map(said).join("; "));
  useCharacterStore.getState().openDraft(draft);
}

const POWER = "critterpowers/powers";
const categoryName = (c: string) => named("critters/categories", c);
const critterName = (n: string) => named("critters/metatypes", n);

/** An animal, spirit or sprite as a character of its own. */
export default function NewCritter({ edition, house, characters }: { edition: Edition; house: HouseRules; characters: CharacterSummary[] }) {
  const [category, setCategory] = useState("");
  const [id, setId] = useState("");
  const [order, setOrder] = useState<CritterOrder>({ force: 1 });
  const [error, setError] = useState("");
  const list = useAnswer<{ critters: CritterOption[]; vessels: string[] }>("list_critters", { edition, house });
  const all = list.answer?.critters ?? [];
  const categories = [...new Set(all.map((c) => c.category))].sort();
  const critter = all.find((c) => c.id === id);
  const picked = order.powers ?? [];
  const mostPowers = critter?.force_for_power ? Math.floor(order.force / critter.force_for_power) : Infinity;
  const change = (part: Partial<CritterOrder>) => setOrder({ ...order, ...part });

  const start = async () => {
    try {
      await startCritter(edition, { ...order, id, force: critter?.ask ? order.force : 0 }, house);
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  const row = "flex items-center gap-2 text-xs font-mono text-cyber-text-dim";
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-6">
      <h2 className="text-lg font-semibold text-cyber-heading mb-3">{t("New Critter")}</h2>
      <select aria-label={t("Kind of critter")} value={category} onChange={(e) => { setCategory(e.target.value); setId(""); }} className={`${FIELD} w-full mb-2`}>
        <option value="">{t("All kinds")}</option>
        {sorted(categories, categoryName).map((c) => <option key={c} value={c}>{categoryName(c)}</option>)}
      </select>
      <Finder
        what={t("critters")}
        kinds="critters/metatypes"
        options={all.filter((c) => !category || c.category === category).map((c) => ({ value: c.id, entry: { id: c.id, name: c.name, edition }, name: c.name, shown: critterName(c.name), details: `${c.source} ${c.page}` }))}
        value={id}
        onChange={(chosen) => { setId(chosen); setError(""); setOrder({ force: 1, owner: order.owner }); }}
      />
      {critter && (
        <div className="space-y-2 mb-3">
          {critter.ask && (
            <label className={row}>
              {t(critter.ask)}
              <input
                type="number"
                aria-label={t("Force of the critter")}
                min={1}
                max={critter.most}
                value={order.force}
                onChange={(e) => change({ force: Math.min(critter.most, Math.max(1, Math.round(Number(e.target.value)))), powers: [] })}
                className={`${FIELD} w-20`}
              />
            </label>
          )}
          {critter.optional.length > 0 && mostPowers > 0 && (
            <fieldset className="text-xs font-mono text-cyber-text-dim">
              <legend>
                {mostPowers < Infinity ? t("Optional powers: {n} of {most}", { n: picked.length, most: mostPowers }) : t("Optional powers")}
              </legend>
              {critter.optional.map((power) => (
                <label key={power} className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    aria-label={named(POWER, power)}
                    checked={picked.includes(power)}
                    disabled={!picked.includes(power) && picked.length >= mostPowers}
                    onChange={(e) => change({ powers: e.target.checked ? [...picked, power] : picked.filter((p) => p !== power) })}
                  />
                  {named(POWER, power)}
                </label>
              ))}
            </fieldset>
          )}
          {critter.variants.length > 0 && (
            <select aria-label={t("Variant")} value={order.variant ?? ""} onChange={(e) => change({ variant: e.target.value || null })} className={`${FIELD} w-full`}>
              <option value="">{t("No variant")}</option>
              {critter.variants.map((v) => <option key={v} value={v}>{named(["critters/metavariants", ""], v)}</option>)}
            </select>
          )}
          {critter.spirit && (
            <>
              <select aria-label={t("How it appears")} value={order.possession ?? ""} onChange={(e) => change({ possession: e.target.value })} className={`${FIELD} w-full`}>
                <option value="">{t("Materializes")}</option>
                <option value="Possession">{t("Possesses others")}</option>
                <option value="Inhabitation">{t("Inhabits others")}</option>
              </select>
              <select aria-label={t("Vessel")} value={order.vessel ?? ""} onChange={(e) => change({ vessel: e.target.value })} className={`${FIELD} w-full`}>
                <option value="">{t("In no vessel")}</option>
                {list.answer?.vessels.map((v) => <option key={v} value={v}>{named(["vessels/metatypes", ""], v)}</option>)}
              </select>
              {edition === "SR4" && (
                <label className={row}>
                  <input type="checkbox" checked={!!order.blood_spirit} onChange={(e) => change({ blood_spirit: e.target.checked })} />
                  {t("Blood spirit")}
                </label>
              )}
            </>
          )}
          {edition === "SR4" && critter.category === "Mundane Critters" && (
            <label className={row}>
              <input type="checkbox" checked={!!order.mutant} onChange={(e) => change({ mutant: e.target.checked })} />
              {t("Mutated: attributes, skills and qualities it gains cost Essence")}
            </label>
          )}
          {critter.sprite && (
            <label className={row}>
              <input type="checkbox" checked={!!order.free_sprite} onChange={(e) => change({ free_sprite: e.target.checked })} />
              {t("Free sprite")}
            </label>
          )}
        </div>
      )}
      <label className={`${row} mb-3`}>
        {t("Belongs to")}
        <select
          aria-label={t("Belongs to")}
          value={order.owner?.character_id ?? ""}
          onChange={(e) => change({ owner: e.target.value ? { character_id: e.target.value, item_id: "" } : null })}
          className={`${FIELD} flex-1`}
        >
          <option value="">{t("Nobody")}</option>
          {characters.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
      </label>
      <Problem text={list.error || error} />
      <Button onClick={start} disabled={!critter}>{t("Make critter")}</Button>
    </div>
  );
}
