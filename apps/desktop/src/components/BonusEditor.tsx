import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Edition } from "../store/types";
import type { Form } from "../store/editor";
import { fmtErr } from "../utils";
import BonusList from "./editor/BonusList";
import EffectList from "./editor/EffectList";
import { t } from "../lang";

/** What the player adds by hand has this kind. */
export const MADE_UP = "custom/bonuses";
/** Qualities and the like that come with something only do so when it is acquired. */
const BROUGHT = "What comes with it";

/** Puts together what one thing does, or a bonus without a thing. `value` is as in the game data. */
export default function BonusEditor({ edition, kind, value, onChange }: {
  edition: Edition;
  kind: string;
  value: unknown;
  /** null: nothing. */
  onChange: (value: unknown) => void;
}) {
  const [form, setForm] = useState<Form | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    invoke<Form>("entry_form", { edition, kind: MADE_UP })
      .then((f) => current && setForm({ ...f, bonuses: f.bonuses.filter((b) => b.group !== BROUGHT && !b.asks) }))
      .catch((err) => current && setError(fmtErr(err)));
    return () => {
      current = false;
    };
  }, [edition]);
  if (!form) return error ? <p className="text-cyber-red text-xs">{error}</p> : null;
  return edition === "SR6" ? (
    <EffectList edition={edition} kind={kind} form={form} value={value} onChange={onChange} />
  ) : (
    <BonusList edition={edition} kind={MADE_UP} category="" title={t("What it does")} form={form} value={value} onChange={onChange} />
  );
}
