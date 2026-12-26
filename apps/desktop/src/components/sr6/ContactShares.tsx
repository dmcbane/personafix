import { useState } from "react";
import { useCharacterStore } from "../../store/characterStore";
import { bought, lifePath, NO_LIFE, withLife } from "../../store/sr6Draft";
import type { ContactShare } from "../../store/types";
import { button, change, field, RemoveButton, row, Stepper } from "./ui";
import { name, t, within } from "../../lang";

/** Contact points from one part of the life. `place`: in the player's language. */
export default function ContactShares({ place, shares, points, types, event = false, single = false, onChange }: {
  place: string;
  shares: ContactShare[];
  points: number;
  types: string[];
  /** Its points only improve contacts, of any type. */
  event?: boolean;
  /** For one contact only. */
  single?: boolean;
  onChange: (shares: ContactShare[]) => void;
}) {
  const draft = useCharacterStore((s) => s.draft);
  const [typed, setTyped] = useState("");
  const [known, setKnown] = useState("");
  if (!draft || points === 0) return null;
  const { contacts } = bought(draft).life ?? NO_LIFE;
  const kinds = types.includes("Any") ? lifePath(draft.build)?.contact_types ?? [] : types;
  const spent = shares.reduce((sum, s) => sum + s.connection + s.loyalty, 0);
  const update = (i: number, next: Partial<ContactShare>) =>
    onChange(shares.map((s, n) => (n === i ? { ...s, ...next } : s)));
  const others = contacts.filter((c) => !shares.some((s) => s.contact === c.id));
  const add = () => {
    const contact = { id: crypto.randomUUID(), name: typed.trim(), connection_karma: 0, loyalty_karma: 0 };
    // Without this part's points the contact would be forgotten, so both go in at once.
    change((d) => withLife(d, (life) => ({ contacts: [...life.contacts, contact] })));
    onChange([...shares, { contact: contact.id, connection: 1, loyalty: 1, kind: kinds[0] ?? "" }]);
    setTyped("");
  };
  const step = (share: ContactShare, i: number, what: "connection" | "loyalty") => (
    <Stepper
      name={contacts.find((c) => c.id === share.contact)?.name ?? within(t("Contact"))} unit={what === "connection" ? t("connection") : t("loyalty")} value={share[what]}
      canRaise={spent < points} onChange={(by) => update(i, { [what]: share[what] + by })}
    />
  );
  const room = spent < points && !(single && shares.length > 0);
  return (
    <div className={row}>
      <span className="text-xs text-cyber-text-dim">
        {t("Contact points: {spent} of {points} ({types})", {
          spent, points, types: event ? t("only for contacts you have") : types.map((k) => (k === "Any" ? t("Any") : name("", k))).join(", "),
        })}
      </span>
      {shares.map((share, i) => (
        <span key={share.contact} className="flex items-center gap-2">
          <span className="text-cyber-blue">{contacts.find((c) => c.id === share.contact)?.name}</span>
          {step(share, i, "connection")}
          {step(share, i, "loyalty")}
          {!event && (
            <select
              aria-label={t("Type of contact from {place}", { place })} value={share.kind}
              onChange={(e) => update(i, { kind: e.target.value })} className={field}
            >
              <option value="">{t("No new type")}</option>
              {kinds.map((k) => <option key={k} value={k}>{name("", k)}</option>)}
            </select>
          )}
          <RemoveButton name={t("contact points from {place}", { place })} onClick={() => onChange(shares.filter((_, n) => n !== i))} />
        </span>
      ))}
      {room && others.length > 0 && (
        <span className="flex items-center gap-2">
          <select aria-label={t("Contact to improve, {place}", { place })} value={known} onChange={(e) => setKnown(e.target.value)} className={field}>
            <option value="">{t("Improve a contact…")}</option>
            {others.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <button
            aria-label={t("Improve contact, {place}", { place })} disabled={!known} className={button}
            onClick={() => {
              onChange([...shares, { contact: known, connection: 1, loyalty: 0, kind: "" }]);
              setKnown("");
            }}
          >
            {t("Improve")}
          </button>
        </span>
      )}
      {room && !event && points - spent >= 2 && (
        <span className="flex items-center gap-2">
          <input
            aria-label={t("New contact, {place}", { place })} placeholder={t("New contact")} value={typed}
            onChange={(e) => setTyped(e.target.value)} className={field}
          />
          <button aria-label={t("Add contact, {place}", { place })} disabled={!typed.trim()} onClick={add} className={button}>{t("Add")}</button>
        </span>
      )}
    </div>
  );
}
