import { useCharacterStore } from "../../store/characterStore";
import { withLife } from "../../store/sr6Draft";
import type { LifeContact } from "../../store/types";
import { change, field, row, Stepper, Title } from "./ui";

/** The contacts that a life gave, and what karma adds. */
export default function LifeContacts() {
  const draft = useCharacterStore((s) => s.draft);
  const life = useCharacterStore((s) => s.life?.life);
  if (!draft || !life) return null;
  const { charisma } = draft.attributes;
  const update = (id: string, next: Partial<LifeContact>) =>
    change((d) => withLife(d, ({ contacts }) => ({ contacts: contacts.map((c) => (c.id === id ? { ...c, ...next } : c)) })));
  return (
    <div>
      <Title>Contacts</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        Contacts come with the life path. A point more costs 1 karma, up to your Charisma, which is {charisma}.
      </p>
      <div className="space-y-1">
        {draft.contacts.map((c) => {
          const own = life.contacts.find((o) => o.id === c.id);
          if (!own) return null;
          return (
            <div key={c.id} className={row}>
              <input aria-label="Name of the contact" value={own.name} onChange={(e) => update(c.id, { name: e.target.value })} className={field} />
              <span className="flex-1 text-xs font-mono text-cyber-text-dim">{c.archetype}</span>
              <span className="font-mono text-xs text-cyber-blue">Connection {c.connection}</span>
              <Stepper
                name={`Connection of ${c.name}`} unit="karma" value={own.connection_karma} canRaise={c.connection < charisma}
                onChange={(by) => update(c.id, { connection_karma: own.connection_karma + by })}
              />
              <span className="font-mono text-xs text-cyber-green">Loyalty {c.loyalty}</span>
              <Stepper
                name={`Loyalty of ${c.name}`} unit="karma" value={own.loyalty_karma} canRaise={c.loyalty < charisma}
                onChange={(by) => update(c.id, { loyalty_karma: own.loyalty_karma + by })}
              />
            </div>
          );
        })}
        {draft.contacts.length === 0 && <p className="text-sm text-cyber-text-dim">None yet.</p>}
      </div>
    </div>
  );
}
