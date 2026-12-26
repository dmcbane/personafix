import { useState } from "react";
import { useCharacterStore } from "../../store/characterStore";
import { bought, lifePath, NO_LIFE, withLife } from "../../store/sr6Draft";
import type { ContactShare } from "../../store/types";
import { button, change, field, RemoveButton, row, Stepper } from "./ui";

/** Contact points from one part of the life. */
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
  const [name, setName] = useState("");
  const [known, setKnown] = useState("");
  if (!draft || points === 0) return null;
  const { contacts } = bought(draft).life ?? NO_LIFE;
  const kinds = types.includes("Any") ? lifePath(draft.build)?.contact_types ?? [] : types;
  const spent = shares.reduce((sum, s) => sum + s.connection + s.loyalty, 0);
  const update = (i: number, next: Partial<ContactShare>) =>
    onChange(shares.map((s, n) => (n === i ? { ...s, ...next } : s)));
  const others = contacts.filter((c) => !shares.some((s) => s.contact === c.id));
  const add = () => {
    const contact = { id: crypto.randomUUID(), name: name.trim(), connection_karma: 0, loyalty_karma: 0 };
    // Without this part's points the contact would be forgotten, so both go in at once.
    change((d) => withLife(d, (life) => ({ contacts: [...life.contacts, contact] })));
    onChange([...shares, { contact: contact.id, connection: 1, loyalty: 1, kind: kinds[0] ?? "" }]);
    setName("");
  };
  const step = (share: ContactShare, i: number, what: "connection" | "loyalty") => (
    <Stepper
      name={contacts.find((c) => c.id === share.contact)?.name ?? "contact"} unit={what} value={share[what]}
      canRaise={spent < points} onChange={(by) => update(i, { [what]: share[what] + by })}
    />
  );
  const room = spent < points && !(single && shares.length > 0);
  return (
    <div className={row}>
      <span className="text-xs text-cyber-text-dim">
        Contact points: {spent} of {points} ({event ? "only for contacts you have" : types.join(", ")})
      </span>
      {shares.map((share, i) => (
        <span key={share.contact} className="flex items-center gap-2">
          <span className="text-cyber-blue">{contacts.find((c) => c.id === share.contact)?.name}</span>
          {step(share, i, "connection")}
          {step(share, i, "loyalty")}
          {!event && (
            <select
              aria-label={`Type of contact from ${place}`} value={share.kind}
              onChange={(e) => update(i, { kind: e.target.value })} className={field}
            >
              <option value="">No new type</option>
              {kinds.map((k) => <option key={k} value={k}>{k}</option>)}
            </select>
          )}
          <RemoveButton name={`contact points from ${place}`} onClick={() => onChange(shares.filter((_, n) => n !== i))} />
        </span>
      ))}
      {room && others.length > 0 && (
        <span className="flex items-center gap-2">
          <select aria-label={`Contact to improve, ${place}`} value={known} onChange={(e) => setKnown(e.target.value)} className={field}>
            <option value="">Improve a contact…</option>
            {others.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <button
            aria-label={`Improve contact, ${place}`} disabled={!known} className={button}
            onClick={() => {
              onChange([...shares, { contact: known, connection: 1, loyalty: 0, kind: "" }]);
              setKnown("");
            }}
          >
            Improve
          </button>
        </span>
      )}
      {room && !event && points - spent >= 2 && (
        <span className="flex items-center gap-2">
          <input
            aria-label={`New contact, ${place}`} placeholder="New contact" value={name}
            onChange={(e) => setName(e.target.value)} className={field}
          />
          <button aria-label={`Add contact, ${place}`} disabled={!name.trim()} onClick={add} className={button}>Add</button>
        </span>
      )}
    </div>
  );
}
