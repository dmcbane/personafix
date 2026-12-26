import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition, HouseRules } from "../../store/types";
import type { Book } from "../../store/houseRules";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import BookList from "./BookList";
import CustomDataList from "./CustomDataList";
import RuleList from "./RuleList";
import { t } from "../../lang";

/** A window to change house rules in. */
export default function HouseRulesEditor({ edition, start, save, saveLabel, note, more, onClose }: {
  edition: Edition;
  start: HouseRules;
  save: (house: HouseRules) => Promise<void>;
  saveLabel: string;
  note?: string;
  /** Further buttons. */
  more?: ReactNode;
  onClose: () => void;
}) {
  const [house, setHouse] = useState(start);
  const [books, setBooks] = useState<Book[]>([]);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const set = (change: Partial<HouseRules>) => setHouse((h) => ({ ...h, ...change }));

  useEffect(() => {
    invoke<Book[]>("list_books", { edition, data: house.data }).then(setBooks).catch((err) => setError(fmtErr(err)));
  }, [edition, house.data]);

  const handleSave = async () => {
    setSaving(true);
    setError("");
    try {
      await save(house);
    } catch (err) {
      setError(fmtErr(err));
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-6">
      <div className="absolute inset-0 bg-cyber-bg/80 backdrop-blur-sm" onClick={onClose} />
      <div
        role="dialog"
        aria-label={t("House rules")}
        className="relative z-10 w-full max-w-3xl max-h-full flex flex-col bg-cyber-card border border-cyber-border rounded-lg shadow-glow"
      >
        <div className="p-5 pb-3 space-y-2">
          <h2 className="text-cyber-heading font-semibold font-mono">{t("// House rules for {edition}", { edition })}</h2>
          {note && <p className="text-xs text-cyber-text-dim">{note}</p>}
          <input
            className={`${field} w-full`}
            placeholder={t("Name of these rules")}
            value={house.name}
            onChange={(e) => set({ name: e.target.value })}
          />
        </div>
        <div className="px-5 flex-1 overflow-y-auto space-y-5">
          <RuleList edition={edition} value={house.rules} onChange={(rules) => set({ rules })} />
          <BookList books={books} value={house.books} onChange={(books) => set({ books })} />
          <CustomDataList edition={edition} value={house.data} onChange={(data) => set({ data })} />
        </div>
        <div className="p-5 pt-3 flex items-center gap-2">
          <p className="flex-1 text-xs text-cyber-red">{error}</p>
          {more}
          <button className={button} onClick={onClose}>{t("Cancel")}</button>
          <button className={button} disabled={saving} onClick={handleSave}>{saveLabel}</button>
        </div>
      </div>
    </div>
  );
}
