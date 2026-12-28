import { About as InBook } from "../BookText";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useCharacterStore } from "../../store/characterStore";
import type { MartialArts as Known, OwnedItem } from "../../store/types";
import { fmtErr } from "../../utils";
import { anything, name, num, sorted, t } from "../../lang";
import { button, field, pageShown, RemoveButton, row, Title } from "./ui";

const ART = "martialarts/martialarts";
const small = "text-xs font-mono text-cyber-text-dim";

interface Line {
  text?: string;
  edge?: number;
}

const shown = (item: OwnedItem) =>
  item.choice ? t("{name} ({choice})", { name: name(item.kind, item.name), choice: anything(item.choice) }) : name(item.kind, item.name);

const same = (a: OwnedItem, b: OwnedItem) => a.catalog_id === b.catalog_id && a.choice === b.choice;
const key = (item: OwnedItem) => `${item.catalog_id}|${item.choice}`;

/** What it does, in the words of the game data, and where to read about it. */
function About({ item }: { item: OwnedItem }) {
  const lines = (item.data.play as { lines?: Line[] } | undefined)?.lines ?? [];
  const texts = lines.map((l) =>
    [l.edge ? t("+{n} Edge", { n: l.edge }) : "", (l.text ?? "").replace("{choice}", item.choice || "…")].filter(Boolean).join(" "));
  return <p className={small}>{[...texts, `${item.data.source} ${pageShown(String(item.data.page))}`].join(" · ")}</p>;
}

/** Styles, each with what it teaches. The rules engine checks it all, prices included. */
export default function MartialArts({
  items, less, karma, nuyen, busy = false, onAdd, onRemove,
}: {
  items: OwnedItem[];
  /** How much less karma each costs than the book says. */
  less: number;
  /** What can still be spent. */
  karma?: number;
  nuyen?: number;
  busy?: boolean;
  onAdd: (item: OwnedItem, styleId: string | null, price: { karma: number; nuyen: number }) => void;
  /** Left out once it is paid for. */
  onRemove?: (item: OwnedItem) => void;
}) {
  const [known, setKnown] = useState<Known | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    invoke<Known>("list_martial_arts", { edition: "SR6" })
      .then((all) => current && setKnown(all))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, []);

  if (error) return <p className="text-cyber-red text-xs font-mono">{error}</p>;
  if (!known) return null;
  const mine = items.filter((i) => i.kind === ART);
  const learned = mine.flatMap((s) => s.children);
  if (known.arts.length === 0 && mine.length === 0) {
    return <p className={small}>{t("The game data has no martial arts. They come from Firing Squad.")}</p>;
  }
  const price = (item: OwnedItem) => ({
    karma: Math.max(0, ((item.data.art as { karma?: number } | undefined)?.karma ?? 0) - less),
    nuyen: Number(item.data.cost ?? 0),
  });
  const add = (item: OwnedItem, styleId: string | null) => {
    const children = item.children.map((c) => ({ ...c, id: crypto.randomUUID() }));
    onAdd({ ...item, id: crypto.randomUUID(), children }, styleId, price(item));
  };
  const reason = (item: OwnedItem) => {
    const cost = price(item);
    if (karma !== undefined && cost.karma > karma) return t("Not enough karma");
    if (nuyen !== undefined && cost.nuyen > nuyen) return t("Not enough nuyen");
    return "";
  };
  const shared = { price, reason, busy };
  return (
    <div className="space-y-2">
      <Choose
        label={t("Learn a style")}
        options={known.arts.map((a) => a.item).filter((a) => !mine.some((m) => m.catalog_id === a.catalog_id))}
        {...shared}
        onPick={(style) => add(style, null)}
      />
      {mine.map((style) => (
        <div key={style.id} className="bg-cyber-card border border-cyber-border rounded px-3 py-2 space-y-1.5" data-style={style.name}>
          <div className="flex items-center gap-2 text-sm text-cyber-text">
            <span className="flex-1">{shown(style)}<InBook of={{ kinds: style.kind, id: style.catalog_id, name: style.name }} /></span>
            {onRemove && <RemoveButton name={shown(style)} onClick={() => onRemove(style)} />}
          </div>
          {style.children.map((technique) => (
            <div key={technique.id} className="ml-3">
              <div className="flex items-center gap-2 text-sm text-cyber-blue">
                <span>{shown(technique)}<InBook of={{ kinds: technique.kind, id: technique.catalog_id, name: technique.name }} /></span>
                {technique.included
                  ? <span className={small}>{t("comes with the style")}</span>
                  : onRemove && <RemoveButton name={shown(technique)} onClick={() => onRemove(technique)} />}
              </div>
              <About item={technique} />
            </div>
          ))}
          <Choose
            label={t("Technique of {name}", { name: shown(style) })}
            options={(known.arts.find((a) => a.item.catalog_id === style.catalog_id)?.options ?? []).filter((o) => !learned.some((l) => same(l, o)))}
            {...shared}
            onPick={(technique) => add(technique, style.id)}
          />
        </div>
      ))}
    </div>
  );
}

function Choose({ label, options, price, reason, busy, onPick }: {
  label: string;
  options: OwnedItem[];
  price: (item: OwnedItem) => { karma: number; nuyen: number };
  /** Why it can't be had now, or "". */
  reason: (item: OwnedItem) => string;
  busy: boolean;
  onPick: (item: OwnedItem) => void;
}) {
  const [chosen, setChosen] = useState("");
  const item = options.find((o) => key(o) === chosen);
  if (options.length === 0) return null;
  const why = item ? reason(item) : "";
  const cost = item && price(item);
  return (
    <div className="space-y-1">
      <div className={row}>
        <select aria-label={label} value={item ? chosen : ""} onChange={(e) => setChosen(e.target.value)} className={`${field} flex-1 min-w-0`}>
          <option value="">{label}…</option>
          {sorted(options, shown).map((o) => <option key={key(o)} value={key(o)}>{shown(o)}</option>)}
        </select>
        {item && <InBook of={{ kinds: item.kind, id: item.catalog_id, name: item.name }} />}
        {cost && <span className={small}>{t("{karma} karma", { karma: cost.karma })} · {num(cost.nuyen)}¥</span>}
        <button
          aria-label={t("Confirm: {label}", { label })}
          disabled={!item || busy || why !== ""}
          title={why || undefined}
          onClick={() => {
            if (!item) return;
            onPick(item);
            setChosen("");
          }}
          className={button}
        >
          {t("Learn")}
        </button>
      </div>
      {item && item.children.map((c) => <p key={key(c)} className={small}>{t("Comes with {name}", { name: shown(c) })}</p>)}
      {item && <About item={item.children[0] ?? item} />}
    </div>
  );
}

/** While the character is made. */
export function DraftMartialArts() {
  const draft = useCharacterStore((s) => s.draft);
  const learning = useCharacterStore((s) => s.learning);
  const addItem = useCharacterStore((s) => s.addItem);
  const removeItem = useCharacterStore((s) => s.removeItem);
  if (!draft) return null;
  return (
    <div className="mt-8">
      <Title>{t("Martial Arts")}</Title>
      <MartialArts
        items={draft.items}
        less={learning?.martial_arts.less ?? 0}
        onAdd={(item, styleId) => addItem(item, styleId)}
        onRemove={(item) => removeItem(item.id)}
      />
    </div>
  );
}
