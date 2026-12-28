import { About } from "./BookText";
import { TraitChoice, useTrait } from "./useTrait";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CharacterDraft, Quality } from "../store/types";
import { useGameDataStore, type GameQuality } from "../store/gameDataStore";
import { fmtErr } from "../utils";
import { finds, k, name, said, sorted, t, type Said } from "../lang";

interface BlockedQuality {
  name: string;
  reasons: Said[];
}

type Offered = Omit<Quality, "id"> & { game_id?: string } & Partial<Pick<GameQuality, "most" | "double_career">>;

const FALLBACK_QUALITIES: Offered[] = [
  { name: "Ambidextrous", quality_type: "Positive", cost: 5, source: "SR4", page: "90", improvements: [], incompatible_with: [] },
  { name: "Analytical Mind", quality_type: "Positive", cost: 5, source: "SR4", page: "90", improvements: [], incompatible_with: [] },
  { name: "Aptitude", quality_type: "Positive", cost: 10, source: "SR4", page: "90", improvements: [], incompatible_with: [] },
  { name: "Lucky", quality_type: "Positive", cost: 20, source: "SR4", page: "90", improvements: [], incompatible_with: ["bad_luck"] },
  { name: "Toughness", quality_type: "Positive", cost: 10, source: "SR4", page: "90", improvements: [], incompatible_with: [] },
  { name: "High Pain Tolerance", quality_type: "Positive", cost: 5, source: "SR4", page: "90", improvements: [], incompatible_with: [] },
  { name: "Magic Resistance", quality_type: "Positive", cost: 5, source: "SR4", page: "90", improvements: [], incompatible_with: [] },
  { name: "Addiction (Mild)", quality_type: "Negative", cost: 5, source: "SR4", page: "91", improvements: [], incompatible_with: [] },
  { name: "Addiction (Moderate)", quality_type: "Negative", cost: 10, source: "SR4", page: "91", improvements: [], incompatible_with: [] },
  { name: "Bad Luck", quality_type: "Negative", cost: 20, source: "SR4", page: "91", improvements: [], incompatible_with: ["lucky"] },
  { name: "SINner", quality_type: "Negative", cost: 5, source: "SR4", page: "91", improvements: [], incompatible_with: [] },
  { name: "Gremlins", quality_type: "Negative", cost: 5, source: "SR4", page: "91", improvements: [], incompatible_with: [] },
  { name: "Combat Paralysis", quality_type: "Negative", cost: 20, source: "SR4", page: "91", improvements: [], incompatible_with: [] },
];

const QUALITY = "qualities/qualities";
const FILTERS = ["All", "Positive", "Negative"] as const;
const FILTER_NAMES = { All: k("All"), Positive: k("Positive"), Negative: k("Negative") };

const FILTER_BTN = (active: boolean) =>
  `px-2.5 py-1 rounded text-xs font-mono transition-all ${
    active
      ? "bg-cyber-green-dim border border-cyber-green text-cyber-green shadow-glow"
      : "bg-cyber-card border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
  }`;

/** Finds a quality for a character, being built or in play, and says what stands in the way. */
const keyOf = (q: { name: string; source: string }) => `${q.name}|${q.source}`;

export default function QualityPicker({
  character,
  career = false,
  price,
  affordable = () => true,
  busy = false,
  onAdd,
}: {
  character: CharacterDraft;
  career?: boolean;
  /** What it would cost, worded for display. */
  price: (quality: Offered) => string;
  affordable?: (quality: Offered) => boolean;
  busy?: boolean;
  onAdd: (quality: Quality, offered: Offered) => void;
}) {
  const gameQualities = useGameDataStore((s) => s.qualities);
  const gameDataLoaded = useGameDataStore((s) => s.loaded);

  const [filter, setFilter] = useState<"All" | "Positive" | "Negative">("All");
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState("");
  const [blocked, setBlocked] = useState<Record<string, Said[]>>({});
  const [checkError, setCheckError] = useState<string | null>(null);
  // Two books can have one of the same name.
  const chosen = gameQualities.find((q) => keyOf(q) === selected);
  const picked = useTrait(gameDataLoaded ? character.edition : "", QUALITY, chosen?.name ?? "", chosen?.source);

  // Requirements depend on the whole character, so check again whenever it changes.
  useEffect(() => {
    if (!gameDataLoaded) return;
    let current = true;
    invoke<BlockedQuality[]>("check_entries", { draft: character, kind: QUALITY, career })
      .then((list) => {
        if (!current) return;
        setBlocked(Object.fromEntries(list.map((b) => [b.name, b.reasons])));
        setCheckError(null);
      })
      .catch((err) => {
        if (!current) return;
        setBlocked({});
        setCheckError(fmtErr(err));
      });
    return () => {
      current = false;
    };
  }, [character, career, gameDataLoaded]);

  const all: Offered[] = gameDataLoaded
    ? gameQualities.map((gq) => ({
        game_id: gq.id,
        name: gq.name,
        // Chummer5a XML uses "Metatype Positive" / "Metatype Negative" as category names
        // in addition to plain "Positive" / "Negative" — normalize to the two canonical values.
        quality_type: (gq.quality_type.includes("Positive") ? "Positive" : "Negative") as "Positive" | "Negative",
        cost: gq.cost,
        source: gq.source,
        page: gq.page,
        improvements: [],
        incompatible_with: gq.incompatible_with,
        outside_limit: gq.outside_limit,
        metagenic: gq.metagenic,
        spell_points: gq.spell_points,
        most: gq.most,
        double_career: gq.double_career,
      }))
    : FALLBACK_QUALITIES;

  const owned = (name: string) => character.qualities.filter((q) => q.name === name).length;
  const matching = all.filter(
    (q) =>
      (q.most === null || owned(q.name) < (q.most ?? 1)) &&
      (filter === "All" || q.quality_type === filter) &&
      finds(search, q.name, name(QUALITY, q.name)),
  );

  const available = sorted(matching, (q) => name(QUALITY, q.name));
  const why = (q: Offered) => blocked[q.name]?.map(said).join("; ");
  const offered = available.find((q) => keyOf(q) === selected);
  const tooDear = !!offered && !affordable(offered);

  const handleAdd = () => {
    if (!offered || tooDear || blocked[offered.name]) return;
    const { most: _most, double_career: _double, game_id: _id, ...quality } = offered;
    const id = offered.name.toLowerCase().replace(/ /g, "_").replace(/[()]/g, "");
    const taken = new Set(character.qualities.map((q) => q.id));
    let copy = 1;
    while (taken.has(copy > 1 ? `${id}#${copy}` : id)) copy += 1;
    onAdd(
      {
        ...quality,
        data: picked.trait?.data ?? null,
        choice: picked.choice,
        id: copy > 1 ? `${id}#${copy}` : id,
      },
      offered,
    );
    setSelected("");
  };

  return (
    <div>
      {/* Type filter */}
      <div className="flex gap-1.5 mb-3 flex-wrap">
        {FILTERS.map((f) => (
          <button key={f} onClick={() => { setFilter(f); setSelected(""); }}
            className={FILTER_BTN(filter === f)}>
            {t(FILTER_NAMES[f])}
          </button>
        ))}
      </div>

      {/* Search + select + Add */}
      <div className="flex gap-2 mb-6">
        <input
          type="text"
          value={search}
          onChange={(e) => { setSearch(e.target.value); setSelected(""); }}
          placeholder={t("Search qualities…")}
          className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm w-56"
        />
        <select
          value={selected}
          onChange={(e) => setSelected(e.target.value)}
          className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm flex-1 text-cyber-text"
        >
          <option value="">{t("Select a quality…")}</option>
          {available.map((q) => (
            <option key={keyOf(q)} value={keyOf(q)} disabled={!!blocked[q.name]}>
              {q.quality_type === "Positive" ? "+" : "-"} {name(QUALITY, q.name)} ({price(q)})
              {why(q) ? ` — ${why(q)}` : ""}
            </option>
          ))}
        </select>
        {offered && <span className="self-center"><About of={{ kinds: QUALITY, id: offered.game_id, name: offered.name, source: offered.source }} /></span>}
        <button
          onClick={handleAdd}
          disabled={busy || !selected || tooDear || (gameDataLoaded && !picked.ready)}
          className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono transition-all"
        >
          {t("Add")}
        </button>
      </div>

      {tooDear && offered && (
        <p className="text-cyber-red text-xs font-mono mb-3">{t("Not enough karma: it costs {price}.", { price: price(offered) })}</p>
      )}
      <TraitChoice picked={picked} />

      {checkError && (
        <p className="text-cyber-red text-xs font-mono mb-4">
          {t("Couldn't check quality requirements: {checkError}", { checkError })}
        </p>
      )}

    </div>
  );
}
