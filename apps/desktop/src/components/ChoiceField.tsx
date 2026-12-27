import { useId } from "react";
import { useCharacterStore } from "../store/characterStore";
import type { Contact } from "../store/types";
import { anything, k, t } from "../lang";
import { shownBeside } from "./Suggest";

const NOBODY: Contact[] = [];

/** What can be picked for a quality, power or item that asks. */
export interface Pick {
  options: string[];
  /** Anything else can be written too. */
  open: boolean;
  /** Several picks, written after each other, instead of one of `options`. */
  parts: string[][];
  /** One of the character's contacts first, and then what else there is to pick. */
  contact?: boolean;
  /** It can also be left without: so far only ammunition can. */
  optional?: boolean;
  /** What it is called when nothing is picked. Empty: plain rounds. */
  without?: string;
}

export default function ChoiceField({
  pick,
  value,
  onChange,
}: {
  pick: Pick;
  value: string;
  onChange: (value: string) => void;
}) {
  const list = useId();
  const field =
    "bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text w-48";
  const contacts = useCharacterStore((s) => (s.draft ?? s.savedCharacter?.base)?.contacts ?? NOBODY);
  if (pick.contact) {
    const names = contacts.map((c) => c.name).filter(Boolean);
    const who = names.find((n) => value === n || value.startsWith(`${n}, `)) ?? "";
    const what = who ? value.slice(who.length + 2) : value;
    const set = (name: string, text: string) => onChange([name, text].filter(Boolean).join(", "));
    return (
      <span className="flex flex-wrap items-center gap-2">
        {names.length === 0 && t("It needs a contact with a name first.")}
        <select aria-label={t("Contact")} value={who} onChange={(e) => set(e.target.value, what)} className={field}>
          <option value="">{t("Choose a contact…")}</option>
          {names.map((n) => <option key={n} value={n}>{n}</option>)}
        </select>
        {pick.open && (
          <input type="text" value={what} onChange={(e) => set(who, e.target.value)} placeholder={t("Your choice…")} className={field} />
        )}
      </span>
    );
  }
  if (pick.parts.length > 0) {
    const chosen = value.split(", ");
    const set = (part: number, to: string) =>
      onChange(pick.parts.map((_, i) => (i === part ? to : chosen[i] ?? "")).join(", "));
    return (
      <span className="flex flex-wrap items-center gap-2">
        {t("For which ones?")}
        {pick.parts.map((options, i) => (
          <select
            key={i}
            aria-label={t("Choice {n}", { n: i + 1 })}
            value={chosen[i] ?? ""}
            onChange={(e) => set(i, e.target.value)}
            className={field.replace("w-48", "max-w-48")}
          >
            <option value="">{t("Choose…")}</option>
            {options.map((o) => <option key={o} value={o}>{anything(o)}</option>)}
          </select>
        ))}
      </span>
    );
  }
  return (
    <label className="flex items-center gap-2">
      {t("For which one?")}
      {pick.open ? (
        <>
          <input
            type="text"
            list={list}
            value={value}
            onChange={(e) => onChange(e.target.value)}
            placeholder={t("Your choice…")}
            className={field}
          />
          <datalist id={list}>
            {pick.options.map((o) => <option key={o} value={o} label={shownBeside(o)} />)}
          </datalist>
        </>
      ) : (
        <select value={value} onChange={(e) => onChange(e.target.value)} className={field}>
          <option value="">{pick.optional ? t(pick.without || k("Plain rounds")) : t("Choose…")}</option>
          {pick.options.map((o) => <option key={o} value={o}>{anything(o).replace(/[{}]/g, "")}</option>)}
        </select>
      )}
    </label>
  );
}

/** Whether a choice that can only come from the list is still to be made. */
export const undecided = (pick: Pick | null | undefined, choice: string) =>
  !!pick && !pick.optional && (!pick.open || !!pick.contact) && (choice === "" || choice.split(", ").filter(Boolean).length < pick.parts.length);
