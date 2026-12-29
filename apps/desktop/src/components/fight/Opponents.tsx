import { About } from "../BookText";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition, HouseRules, Opponent } from "../../store/types";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import { name, t, tn } from "../../lang";
import { BlockEditor, blank } from "./Block";
import { Count, small } from "./parts";

/** Opponents from the books, saved ones and new ones. Each can be changed before it comes into the fight. */
export default function Opponents({ campaign, edition, house, onAdd, onCharacter }: {
  campaign: string;
  edition: Edition;
  house: HouseRules;
  onAdd: (block: Opponent, count: number) => void;
  /** To make a character of it. */
  onCharacter: (block: Opponent) => void;
}) {
  const [all, setAll] = useState<{ books: Opponent[]; own: Opponent[] } | null>(null);
  const [error, setError] = useState("");
  const [told, setTold] = useState("");
  const [search, setSearch] = useState("");
  const [block, setBlock] = useState(() => blank(edition));
  const [count, setCount] = useState(1);
  const load = () =>
    invoke<{ books: Opponent[]; own: Opponent[] }>("list_opponents", { campaignId: campaign, edition, house }).then(setAll, (err) => setError(fmtErr(err)));
  useEffect(() => void load(), [campaign, edition]);

  const run = async (work: () => Promise<unknown>, done: string) => {
    setTold("");
    try {
      await work();
      await load();
      setError("");
      setTold(done);
    } catch (err) {
      setError(fmtErr(err));
    }
  };
  const mine = all?.own.some((o) => o.id === block.id) ?? false;
  const ready = block.name.trim() !== "";
  const trimmed = { ...block, name: block.name.trim(), category: block.category.trim() };
  const save = () => {
    const saved = mine ? trimmed : { ...trimmed, id: crypto.randomUUID(), source: "", page: "" };
    void run(async () => {
      await invoke("save_opponent", { campaignId: campaign, opponent: saved });
      setBlock(saved);
    }, t("{name} is saved.", { name: saved.name }));
  };
  const fits = (o: Opponent) => `${o.name} ${o.category}`.toLowerCase().includes(search.trim().toLowerCase());
  const shown = (o: Opponent) => `${o.name}${o.category && !o.name.startsWith(o.category) ? ` – ${o.category}` : ""}${o.source ? ` (${name("books/books", o.source)})` : ""}`;
  const books = all?.books.filter(fits) ?? [];
  const ratings = [...new Set(books.map((o) => o.rating))];
  const choose = (id: string) => {
    setTold("");
    setBlock(structuredClone([...(all?.own ?? []), ...(all?.books ?? [])].find((o) => o.id === id) ?? blank(edition)));
  };
  return (
    <div className="space-y-3 border-t border-cyber-border pt-3">
      <div className="flex flex-wrap items-end gap-3">
        <label className={`${small} flex flex-col gap-1`}>
          {t("Search")}
          <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder={t("Name or group")} className={field} />
        </label>
        <label className={`${small} flex flex-col gap-1 flex-1 min-w-40`}>
          {t("Begin with")}
          <select aria-label={t("Begin with")} value={block.id} onChange={(e) => choose(e.target.value)} className={`${field} w-full`}>
            <option value="">{t("Someone new")}</option>
            {!!all?.own.length && <optgroup label={t("Your own")}>{all.own.filter(fits).map((o) => <option key={o.id} value={o.id}>{shown(o)}</option>)}</optgroup>}
            {ratings.map((r) => (
              <optgroup key={r} label={t("Professional Rating {n}", { n: r })}>
                {books.filter((o) => o.rating === r).map((o) => <option key={o.id} value={o.id}>{shown(o)}</option>)}
              </optgroup>
            ))}
          </select>
        </label>
        {block.source && <About of={{ edition, kinds: "opponents/opponents", id: block.id, name: block.name, source: block.source }} />}
      </div>
      {all?.books.length === 0 && (
        <p className={small}>{t("The game data has no opponents from books. What you need for those of your own books is in docs/game-master.md.")}</p>
      )}
      <BlockEditor edition={edition} block={block} onChange={(next) => { setTold(""); setBlock(next); }} />
      {error && <p role="alert" className="text-sm text-cyber-red break-words">{error}</p>}
      {told && <p role="status" className="text-sm text-cyber-green break-words">{told}</p>}
      <div className="flex flex-wrap items-end gap-3">
        <Count label={t("How many")} value={count} least={1} most={20} onChange={setCount} />
        <button className={button} disabled={!ready} onClick={() => onAdd(trimmed, count)}>{t("Add to the fight")}</button>
        <button className={button} disabled={!ready} onClick={save}>{mine ? t("Save the changes") : t("Save for later")}</button>
        <button className={button} disabled={!ready} onClick={() => onCharacter(trimmed)}>{t("Make a character of them…")}</button>
        {mine && <button className={button} onClick={() => run(async () => { await invoke("delete_opponent", { campaignId: campaign, id: block.id }); setBlock(blank(edition)); }, t("{name} is deleted.", { name: block.name }))}>{t("Delete it")}</button>}
      </div>
      <p className={small}>{tn(count, "{n} opponent in the group that is named above. Their rating is also their Edge.", "{n} opponents in the group that is named above. Their rating is also their Edge.")}</p>
    </div>
  );
}
