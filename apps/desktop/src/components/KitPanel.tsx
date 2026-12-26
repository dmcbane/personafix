import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore } from "../store/characterStore";
import type { CharacterDraft, OwnedItem } from "../store/types";
import { fmtErr } from "../utils";
import { button, field } from "./sr6/ui";

interface KitNames {
  /** Names of the player's own. */
  own: string[];
  packs: { id: string; name: string; category: string }[];
}

export interface KitOffer {
  /** The character with it. */
  draft: CharacterDraft;
  contents: string[];
  cost: number;
  /** In hundredths. */
  essence: number;
  /** Nuyen for each new item, by its id. */
  costs: Record<string, number>;
  /** Martial arts to choose one from. */
  arts: string[];
  notes: string[];
  /** Why it can't be had. */
  refused: string[];
}

/** What is bought together at creation: kits of the game data, and the player's own. */
export default function KitPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const takeKit = useCharacterStore((s) => s.takeKit);
  return draft && <Kits draft={draft} nuyen={null} busy={false} take={(offer) => takeKit(offer.draft)} />;
}

/** `nuyen`: what a character in play has to pay with. It only gets the player's own kits. */
export function Kits({ draft, nuyen, busy, take }: {
  draft: CharacterDraft;
  nuyen: number | null;
  busy: boolean;
  take: (offer: KitOffer) => void;
}) {
  const [kits, setKits] = useState<KitNames>({ own: [], packs: [] });
  /** "own:<name>" or "pack:<id>". "": none. */
  const [chosen, setChosen] = useState("");
  const [art, setArt] = useState("");
  const [offer, setOffer] = useState<KitOffer | null>(null);
  const [error, setError] = useState("");
  const [added, setAdded] = useState("");
  const edition = draft.edition;
  const career = nuyen !== null;

  const load = useCallback(async () => {
    try {
      const all = await invoke<KitNames>("list_kits", { edition });
      setKits(career ? { ...all, packs: [] } : all);
    } catch (err) {
      setError(fmtErr(err));
    }
  }, [edition, career]);
  useEffect(() => void load(), [load]);

  useEffect(() => {
    let current = true;
    setOffer(null);
    setError("");
    if (!chosen) return;
    const own = chosen.startsWith("own:");
    const name = chosen.slice(chosen.indexOf(":") + 1);
    invoke<KitOffer>("offer_kit", { draft, pack: own ? null : name, art, own: own ? name : null, career })
      .then((o) => current && setOffer(o))
      .catch((err) => current && setError(fmtErr(err)));
    return () => void (current = false);
  }, [chosen, art, draft, career]);

  const nameOf = (value: string) =>
    value.startsWith("own:") ? value.slice(4) : kits.packs.find((p) => `pack:${p.id}` === value)?.name ?? "";
  const add = () => {
    if (!offer) return;
    take(offer);
    setAdded(nameOf(chosen));
    setChosen("");
  };
  const remove = async () => {
    try {
      await invoke("delete_kit", { edition, name: nameOf(chosen) });
      setChosen("");
      await load();
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  const categories = [...new Set(kits.packs.map((p) => p.category))];

  return (
    <div className="max-w-3xl space-y-6">
      <section>
        <h2 className="text-lg font-semibold mb-2 text-cyber-heading font-mono">// Kits</h2>
        <p className="text-xs text-cyber-text-dim mb-3">Several things at once. Each can be changed or removed afterwards.</p>
        <select aria-label="Kit" className={`${field} w-full`} value={chosen} onChange={(e) => { setChosen(e.target.value); setArt(""); setAdded(""); }}>
          <option value="">Choose a kit…</option>
          {kits.own.length > 0 && (
            <optgroup label="Your own">
              {kits.own.map((name) => <option key={name} value={`own:${name}`}>{name}</option>)}
            </optgroup>
          )}
          {categories.map((category) => (
            <optgroup key={category} label={category}>
              {kits.packs.filter((p) => p.category === category).map((p) => (
                <option key={p.id} value={`pack:${p.id}`}>{p.name}</option>
              ))}
            </optgroup>
          ))}
        </select>
        {error && <p className="text-xs text-cyber-red mt-2">{error}</p>}
        {added && <p className="text-xs text-cyber-green mt-2">{added} added.</p>}
        {offer && (
          <div className="border border-cyber-border rounded p-3 mt-3 text-sm space-y-2">
            <ul className="grid grid-cols-2 gap-x-4 gap-y-0.5" aria-label="In the kit">
              {offer.contents.map((c, i) => <li key={i}>{c}</li>)}
            </ul>
            {offer.notes.map((n, i) => <p key={i} className="text-xs text-cyber-yellow">{n}</p>)}
            {offer.refused.map((n, i) => <p key={i} className="text-xs text-cyber-red">{n}</p>)}
            {offer.arts.length > 0 && (
              <select aria-label="Martial art" className={field} value={art} onChange={(e) => setArt(e.target.value)}>
                <option value="">Choose a martial art…</option>
                {offer.arts.map((a) => <option key={a} value={a}>{a}</option>)}
              </select>
            )}
            <div className="flex items-center gap-3">
              <span className="flex-1 font-mono text-xs text-cyber-text-dim">
                {offer.cost !== 0 && `${offer.cost.toLocaleString("en-US")}¥`}
                {offer.essence !== 0 && ` · Essence ${(offer.essence / 100).toFixed(2)}`}
              </span>
              {chosen.startsWith("own:") && <button className={button} onClick={remove}>Delete kit</button>}
              <button className={button} disabled={busy || offer.refused.length > 0 || (nuyen !== null && offer.cost > nuyen)} onClick={add}>{career ? "Buy kit" : "Add kit"}</button>
            </div>
          </div>
        )}
      </section>
      <NewKit draft={draft} onSaved={load} />
    </div>
  );
}

const BELONGINGS = ["armor", "weapons", "cyberware", "bioware", "gear", "vehicles", "lifestyles", "drugs"];

/** Keeps what the character has as a kit. */
function NewKit({ draft, onSaved }: { draft: CharacterDraft; onSaved: () => Promise<void> }) {
  const [name, setName] = useState("");
  const [without, setWithout] = useState<string[]>([]);
  const [told, setTold] = useState("");
  const [error, setError] = useState("");
  const own = draft.items.filter((i) => BELONGINGS.includes(i.kind.split("/")[0]) && !i.id.startsWith("granted:"));
  const items: OwnedItem[] = own.filter((i) => !without.includes(i.id));
  const save = async () => {
    try {
      await invoke("save_kit", { kit: { name, edition: draft.edition, items } });
      setTold(`${name.trim()} is saved.`);
      setError("");
      setName("");
      await onSaved();
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  return (
    <section>
      <h3 className="text-sm font-mono text-cyber-heading mb-2">Save what this character has as a kit</h3>
      {own.length === 0 && <p className="text-xs text-cyber-text-dim">It has no belongings yet.</p>}
      <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
        {own.map((i) => (
          <label key={i.id} className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={!without.includes(i.id)}
              onChange={() => setWithout(without.includes(i.id) ? without.filter((w) => w !== i.id) : [...without, i.id])}
            />
            {i.name}{i.rating > 0 && ` ${i.rating}`}{i.choice && ` (${i.choice})`}
          </label>
        ))}
      </div>
      {own.length > 0 && (
        <div className="flex gap-2 mt-3">
          <input className={`${field} flex-1`} placeholder="Name of the kit" value={name} onChange={(e) => { setName(e.target.value); setTold(""); }} />
          <button className={button} disabled={!name.trim() || items.length === 0} onClick={save}>Save kit</button>
        </div>
      )}
      {error && <p className="text-xs text-cyber-red mt-1">{error}</p>}
      {told && <p className="text-xs text-cyber-green mt-1">{told}</p>}
    </section>
  );
}
