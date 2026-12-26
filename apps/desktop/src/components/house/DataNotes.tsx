import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition, HouseRules } from "../../store/types";
import { said, t, type Said } from "../../lang";
import { fmtErr } from "../../utils";

/** Which custom data these rules use, and what is wrong with it on this computer. */
export default function DataNotes({ edition, house }: { edition: Edition; house: HouseRules }) {
  const [notes, setNotes] = useState<Said[]>([]);
  useEffect(() => {
    let current = true;
    const show = (notes: Said[]) => current && setNotes(notes);
    if (house.data.length === 0) show([]);
    else invoke<Said[]>("custom_data_notes", { edition, house }).then(show).catch((err) => show([{ english: fmtErr(err) }]));
    return () => void (current = false);
  }, [edition, house]);
  if (house.data.length === 0) return null;
  return (
    <div className="mt-2 text-xs">
      <p className="text-cyber-text-dim">{t("Custom data: {names}", { names: house.data.map((d) => d.name).join(", ") })}</p>
      {notes.map((n) => <p key={n.english} className="text-cyber-yellow">{said(n)}</p>)}
    </div>
  );
}
