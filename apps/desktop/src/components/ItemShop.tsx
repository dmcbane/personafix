import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CharacterDraft, OwnedItem } from "../store/types";
import { hasRule } from "../store/houseRules";
import { fmtErr } from "../utils";
import ChoiceField, { undecided, type Pick } from "./ChoiceField";
import MountOptions from "./MountOptions";
import ItemTree from "./ItemTree";
import Unapplied from "./Unapplied";
import { useItemOwner } from "./itemOwner";
import DrugLab, { type Recipe } from "./DrugLab";
import { inNumbers, KINDS, partKinds, soldIn } from "./itemKinds";

interface Listing {
  id: string;
  name: string;
  /** The name, with what tells it from others of that name. */
  label: string;
  category: string;
  source: string;
}

interface Offer {
  item: OwnedItem;
  /** The rest of a set. */
  also: OwnedItem[];
  cost: number;
  price_range: [number, number] | null;
  /** In hundredths. */
  essence: number;
  rating_range: [number, number] | null;
  /** Empty if it has none. */
  grades: string[];
  pick: Pick | null;
  /** Free places on the weapon, if there are several to choose from. */
  mounts: string[];
  /** Empty if it isn't known. */
  availability: string;
  /** Those who would take 10% off. */
  dealers: string[];
  notes: string[];
}

/** SR4 characters that are programs. */
const ofPrograms = (c: CharacterDraft) =>
  c.metatype.endsWith("A.I.") || ["Technocritters", "Protosapients"].includes(c.racial_limits?.category ?? "");

/** What the player has typed or picked for the item on offer. */
const PLAIN = { less_essence: 0, transgenic: false, inherent: false };
const BLANK = { special: PLAIN, rating: 1, price: null as number | null, choice: "", mount: "", quantity: 1, dealer: "" };

const EMPTY: Recipe = { parts: [], grade: "Standard" };

const FIELD = "bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text";

const TAB = (active: boolean) =>
  `px-3 py-1 text-xs font-mono rounded border transition-colors ${
    active
      ? "border-cyber-blue text-cyber-blue bg-cyber-blue/10"
      : "border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
  }`;

/** Buys items of the given kinds, and fits parts into them. */
export default function ItemShop({ title, kinds }: { title: string; kinds: string[] }) {
  const { character: draft, unapplied, nuyen, busy, add: addItem } = useItemOwner();
  const [holder, setHolder] = useState<OwnedItem | null>(null);
  const [kind, setKind] = useState(kinds[0]);
  const [list, setList] = useState<Listing[]>([]);
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState("");
  const [id, setId] = useState("");
  const [grade, setGrade] = useState("Standard");
  const [want, setWant] = useState(BLANK);
  const [recipe, setRecipe] = useState<Recipe | null>(null);
  const [ownName, setOwnName] = useState("");
  const [offer, setOffer] = useState<Offer | null>(null);
  const [error, setError] = useState("");

  const edition = draft.edition;
  const career = nuyen !== null;
  const listed = list.find((l) => l.id === id)?.name ?? "";
  const making = recipe !== null && recipe.parts.length > 0;
  const name = recipe ? (making ? ownName.trim() || "Home-made drug" : "") : listed;

  // Those in SR5 and of bioware come from the player's own data.
  const [noSuites, setNoSuites] = useState<string[]>([]);
  useEffect(() => {
    let current = true;
    const suites = ["cyberware/suites", "bioware/suites"].filter((k) => kinds.includes(k) && soldIn(k, edition));
    Promise.all(suites.map((k) => invoke<Listing[]>("list_items", { edition, kind: k })))
      .then((all) => current && setNoSuites(suites.filter((_, i) => all[i].length === 0)))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition, kinds]);
  const sold = (k: string) =>
    soldIn(k, edition) && !noSuites.includes(k) && (k !== "bioware/suites" || hasRule(draft.build, "bioware_suites"));

  // In SR5 the outermost item's grade counts for everything in it.
  const ware = kind === "cyberware/cyberwares" || kind.startsWith("bioware");
  const graded = ware && (!holder || edition === "SR4");
  const holderId = holder?.id ?? null;
  useEffect(() => {
    setList([]);
    if (!edition) return;
    let current = true;
    const listing = holderId
      ? invoke<Listing[]>("list_parts", { draft, kind, holder: holderId })
      : invoke<Listing[]>("list_items", { edition, kind });
    listing
      .then((l) => current && setList(l))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
    // Only what the holder is matters, not what else changes in the draft.
  }, [edition, kind, holderId]);

  useEffect(() => {
    setOffer(null);
    setError("");
    if (!name) return;
    let current = true;
    const order = { ...want, kind, name, id, career, recipe, grade: graded ? grade : null };
    invoke<Offer>("offer_item", { draft, order, holder: holderId })
      .then((o) => current && setOffer(o))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [draft, kind, name, id, recipe, career, want, grade, graded, holderId]);

  const categories = useMemo(() => [...new Set(list.map((l) => l.category))].filter(Boolean).sort(), [list]);
  const shown = list.filter(
    (l) =>
      (!category || l.category === category) && l.name.toLowerCase().includes(search.toLowerCase()),
  );

  const pick = (next: string) => {
    setId(next);
    setWant(BLANK);
  };
  const open = (nextKind: string, nextHolder: OwnedItem | null) => {
    setKind(nextKind);
    setHolder(nextHolder);
    setSearch("");
    setCategory("");
    setRecipe(null);
    pick("");
  };
  const add = () => {
    if (!offer) return;
    addItem(offer.item, holderId, offer.cost, offer.also);
    if (recipe) setRecipe(EMPTY);
    pick("");
  };
  const tabs = holder ? partKinds(holder, draft.edition) : kinds.filter(sold);
  const [minRating, maxRating] = offer?.rating_range ?? [0, 0];

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">// {title}</h2>

      {holder && (
        <div className="flex items-center gap-3 mb-3 text-sm text-cyber-text">
          <span>
            Adding to <strong>{holder.name}</strong>.
          </span>
          <button onClick={() => open(kinds[0], null)} className={TAB(false)}>
            Done
          </button>
        </div>
      )}

      <div className="flex gap-2 mb-3 flex-wrap">
        {tabs.map((k) => (
          <button key={k} onClick={() => open(k, holder)} className={TAB(kind === k)}>
            {KINDS[k]}
          </button>
        ))}
      </div>

      {kind === "drugs/drugs" && edition === "SR5" && (
        <button
          onClick={() => {
            setRecipe(recipe ? null : EMPTY);
            pick("");
          }}
          className={`${TAB(recipe !== null)} mb-3`}
        >
          Make your own
        </button>
      )}
      {recipe && (
        <DrugLab
          edition={edition}
          name={ownName}
          recipe={recipe}
          onChange={(next, made) => {
            setOwnName(next);
            setRecipe(made);
          }}
        />
      )}

      <div className="flex gap-2 mb-3 flex-wrap">
        <input
          type="text"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            pick("");
          }}
          placeholder={`Search ${KINDS[kind].toLowerCase()}…`}
          className={`${FIELD} w-44`}
        />
        {categories.length > 1 && (
          <select
            aria-label="Category"
            value={category}
            onChange={(e) => {
              setCategory(e.target.value);
              pick("");
            }}
            className={`${FIELD} w-44`}
          >
            <option value="">All categories</option>
            {categories.map((c) => (
              <option key={c}>{c}</option>
            ))}
          </select>
        )}
        <select
          aria-label={KINDS[kind]}
          value={id}
          onChange={(e) => pick(e.target.value)}
          className={`${FIELD} flex-1 min-w-48`}
        >
          <option value="">Choose from {shown.length}…</option>
          {shown.map((l) => (
            <option key={l.id} value={l.id}>
              {l.label}
            </option>
          ))}
        </select>
        <button
          onClick={add}
          disabled={!offer || busy || undecided(offer.pick, want.choice) || (nuyen !== null && offer.cost > nuyen)}
          className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono transition-all"
        >
          Add
        </button>
      </div>

      {error && <p className="text-cyber-red text-xs font-mono mb-4">{error}</p>}
      {offer && (
        <div className="flex items-center gap-4 flex-wrap text-xs font-mono text-cyber-text-dim mb-4">
          {offer.grades.length > 0 && (
            <label className="flex items-center gap-2">
              Grade
              <select
                value={offer.item.grade?.name ?? grade}
                onChange={(e) => setGrade(e.target.value)}
                className={FIELD}
              >
                {offer.grades.map((g) => (
                  <option key={g}>{g}</option>
                ))}
              </select>
            </label>
          )}
          {offer?.rating_range && (
            <label className="flex items-center gap-2">
              Rating
              <input
                type="number"
                min={minRating}
                max={maxRating}
                value={offer.item.rating}
                onChange={(e) => setWant({ ...want, rating: Math.min(maxRating, Math.max(minRating, Number(e.target.value))) })}
                className={`${FIELD} w-16`}
              />
            </label>
          )}
          {ware && hasRule(draft.build, "essence_discount") && (
            <label className="flex items-center gap-2">
              Essence off, in %
              <input
                type="number"
                min={0}
                max={100}
                value={want.special.less_essence}
                onChange={(e) => {
                  const less_essence = Math.min(100, Math.max(0, Math.round(Number(e.target.value))));
                  setWant({ ...want, special: { ...want.special, less_essence } });
                }}
                className={`${FIELD} w-16`}
              />
            </label>
          )}
          {kind === "bioware/biowares" && hasRule(draft.build, "custom_transgenics") && (
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={want.special.transgenic}
                onChange={(e) => setWant({ ...want, special: { ...want.special, transgenic: e.target.checked } })}
              />
              As transgenics
            </label>
          )}
          {edition === "SR4" && ofPrograms(draft) && /^(Matrix Programs|Skillsofts|Autosofts)/.test(String(offer.item.data.category ?? "")) && (
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={want.special.inherent}
                onChange={(e) => setWant({ ...want, special: { ...want.special, inherent: e.target.checked } })}
              />
              Part of the character itself
            </label>
          )}
          {inNumbers(kind, edition) && offer && (
            <label className="flex items-center gap-2">
              Quantity
              <input
                type="number"
                min={1}
                value={want.quantity}
                onChange={(e) => setWant({ ...want, quantity: Math.max(1, Number(e.target.value)) })}
                className={`${FIELD} w-20`}
              />
            </label>
          )}
          {offer?.price_range && (
            <label className="flex items-center gap-2">
              Price ({offer.price_range[0].toLocaleString()}–{offer.price_range[1].toLocaleString()}¥)
              <input
                type="number"
                value={want.price ?? offer.price_range[0]}
                onChange={(e) => setWant({ ...want, price: Math.round(Number(e.target.value)) })}
                className={`${FIELD} w-28`}
              />
            </label>
          )}
          {offer && offer.mounts.length > 0 && (
            <label className="flex items-center gap-2">
              Mount
              <select
                value={want.mount}
                onChange={(e) => setWant({ ...want, mount: e.target.value })}
                className={FIELD}
              >
                <option value="">Any free one</option>
                {offer.mounts.map((m) => (
                  <option key={m}>{m}</option>
                ))}
              </select>
            </label>
          )}
          {offer && holderId && kind === "vehicles/weaponmounts" && (
            <MountOptions
              draft={draft}
              size={name}
              holder={holderId}
              mount={offer.item}
              onChange={(choice) => setWant({ ...want, choice })}
            />
          )}
          {offer?.pick && (
            <ChoiceField
              pick={offer.pick}
              value={want.choice}
              onChange={(choice) => setWant({ ...want, choice })}
            />
          )}
          {offer.dealers.length > 0 && (
            <label className="flex items-center gap-2">
              10% off from
              <select
                value={want.dealer}
                onChange={(e) => setWant({ ...want, dealer: e.target.value })}
                className={FIELD}
              >
                <option value="">Nobody</option>
                {offer.dealers.map((d) => (
                  <option key={d}>{d}</option>
                ))}
              </select>
            </label>
          )}
          {offer && (
            <span>
              Cost: <span className="text-cyber-blue">{offer.cost.toLocaleString()}¥</span>
            </span>
          )}
          {offer?.availability && (
            <span>
              Availability: <span className="text-cyber-blue">{offer.availability}</span>
            </span>
          )}
          {offer && offer.essence !== 0 && (
            <span>
              Essence: <span className="text-cyber-blue">{(offer.essence / 100).toFixed(2)}</span>
            </span>
          )}
        </div>
      )}

      {offer && offer.also.length > 0 && (
        <p className="text-xs text-cyber-text-dim mb-4">
          With {[offer.item, ...offer.also].map((i) => [i.name, i.rating > 0 && i.rating].filter(Boolean).join(" ")).join(", ")}
        </p>
      )}
      {offer && nuyen !== null && offer.cost > nuyen && (
        <p className="text-cyber-red text-xs font-mono mb-4">Only {nuyen.toLocaleString()}¥ left.</p>
      )}
      {offer?.notes.map((n) => (
        <p key={n} className="text-cyber-yellow text-xs mb-4">
          {n}
        </p>
      ))}

      <ItemTree kinds={kinds} onFit={(item) => open(partKinds(item, draft.edition)[0], item)} />
      <Unapplied unapplied={unapplied} />
    </div>
  );
}
