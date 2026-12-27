import { useCharacterStore } from "../../store/characterStore";
import { withLife } from "../../store/sr6Draft";
import type { LifeContact } from "../../store/types";
import { change, field, row, Stepper, Title } from "./ui";
import { anything, name, t } from "../../lang";

/** The contacts that a life gave, and what karma adds. */
export default function LifeContacts() {
  const draft = useCharacterStore((s) => s.draft);
  const life = useCharacterStore((s) => s.life?.life);
  if (!draft || !life) return null;
  const { charisma } = draft.attributes;
  const update = (id: string, next: Partial<LifeContact>) =>
    change((d) => withLife(d, ({ contacts }) => ({ contacts: contacts.map((c) => (c.id === id ? { ...c, ...next } : c)) })));
  const rename = (id: string, name: string) =>
    change((d) => ({ ...d, contacts: d.contacts.map((c) => (c.id === id ? { ...c, name } : c)) }));
  return (
    <div>
      <Title>{t("Contacts")}</Title>
      <p className="text-sm text-cyber-text-dim mb-4">
        {t("Contacts come with the life path. A point more costs 1 karma, up to your Charisma, which is {charisma}.", { charisma })}
      </p>
      <div className="space-y-1">
        {draft.contacts.map((c) => {
          const own = life.contacts.find((o) => o.id === c.id);
          // Its name isn't part of the life, so it is kept with the contact.
          if (!own) return (
            <div key={c.id} className={row}>
              <input aria-label={t("Name of the contact")} value={c.name} onChange={(e) => rename(c.id, e.target.value)} className={field} />
              <span className="flex-1 text-xs font-mono text-cyber-text-dim">{anything(c.archetype)} · {t("comes with a quality")}</span>
              <span className="font-mono text-xs text-cyber-blue">{t("Connection {connection}", { connection: c.connection })}</span>
              <span className="font-mono text-xs text-cyber-green">{t("Loyalty {loyalty}", { loyalty: c.loyalty })}</span>
            </div>
          );
          const connection = c.connection - (c.raised ?? 0);
          return (
            <div key={c.id} className={row}>
              <input aria-label={t("Name of the contact")} value={own.name} onChange={(e) => update(c.id, { name: e.target.value })} className={field} />
              <span className="flex-1 text-xs font-mono text-cyber-text-dim">{c.archetype.split(", ").map((kind) => name("", kind)).join(", ")}</span>
              <span className="font-mono text-xs text-cyber-blue">{t("Connection {connection}", { connection: c.connection })}</span>
              <Stepper
                name={t("Connection of {name}", { name: c.name })} unit={t("karma")} value={own.connection_karma} canRaise={connection < charisma}
                onChange={(by) => update(c.id, { connection_karma: own.connection_karma + by })}
              />
              <span className="font-mono text-xs text-cyber-green">{t("Loyalty {loyalty}", { loyalty: c.loyalty })}</span>
              <Stepper
                name={t("Loyalty of {name}", { name: c.name })} unit={t("karma")} value={own.loyalty_karma} canRaise={c.loyalty < charisma}
                onChange={(by) => update(c.id, { loyalty_karma: own.loyalty_karma + by })}
              />
            </div>
          );
        })}
        {draft.contacts.length === 0 && <p className="text-sm text-cyber-text-dim">{t("None yet.")}</p>}
      </div>
    </div>
  );
}
