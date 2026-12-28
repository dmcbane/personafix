import { useState } from "react";
import type { Contact } from "../store/types";
import { hasRule } from "../store/houseRules";
import { isSr4Priority, useCharacterStore } from "../store/characterStore";
import ContactForm from "./people/ContactForm";
import { describe, nameOf, newContact } from "./people/contact";
import { Button, Line, Remove, Text } from "./magic/parts";
import { t } from "../lang";

export default function ContactPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const budget = useCharacterStore((s) => s.budget);
  const costs = useCharacterStore((s) => s.contactCosts);
  const saveContact = useCharacterStore((s) => s.saveContact);
  const removeContact = useCharacterStore((s) => s.removeContact);
  const validate = useCharacterStore((s) => s.validate);
  const start = draft?.edition === "SR6" ? 1 : 2;
  const [contact, setContact] = useState<Contact>(() => newContact(start, start));
  if (!draft) return null;

  const { edition, contacts } = draft;
  const changing = contacts.some((c) => c.id === contact.id);
  const priority = isSr4Priority(draft);
  const unit = priority ? t("points") : edition === "SR4" && draft.build?.method !== "Karma" ? t("BP") : edition === "SR4" ? t("karma") : t("points");
  const line = budget.find((b) => b.key === "contacts");
  const over = line?.available != null ? Math.max(0, line.spent - line.available) : 0;

  const enemies = edition === "SR4" || hasRule(draft.build, "enemies");
  const done = () => setContact(newContact(start, start));
  const save = () => {
    saveContact(contact);
    validate();
    done();
  };
  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">// {t("Contacts")}</h2>
      {line && (
        <div className="text-sm text-cyber-text-dim font-mono mb-4">
          {t("Contacts")}: {line.spent}
          {line.available != null && `/${line.available}`} {unit}
          {edition === "SR5" && over > 0 && <span className="text-cyber-yellow ml-2">{t("+{n} karma", { n: over })}</span>}
          {edition === "SR5" && ` · ${t("groups count as positive qualities")}`}
          {enemies && !priority && ` · ${edition === "SR4" ? t("enemies give points back") : t("enemies give karma")}`}
        </div>
      )}

      <div className="mb-4">
        {contacts.map((c) => (
          <Line key={c.id} name={nameOf(c)} details={describe(c)}>
            <span className="font-mono text-xs text-cyber-blue">{t("CON {n}", { n: c.connection })}</span>
            <span className="font-mono text-xs text-cyber-green">{t("LOY {n}", { n: c.loyalty })}</span>
            <Text>{c.free ? t("free") : `${costs[c.id] ?? 0} ${c.enemy && edition === "SR5" ? t("karma") : unit}`}</Text>
            <Button label={t("Change {name}", { name: nameOf(c) })} onClick={() => setContact(c)}>{t("Change")}</Button>
            {c.brought_by ? (
              <Text>{t("comes with a quality")}</Text>
            ) : (
              <Remove name={nameOf(c)} disabled={false} onClick={() => { removeContact(c.id); validate(); }} />
            )}
          </Line>
        ))}
      </div>

      <div className="bg-cyber-card border border-cyber-border rounded-lg p-4">
        <h3 className="text-sm font-mono text-cyber-text-dim mb-3">{changing ? t("Change {name}", { name: nameOf(contact) }) : t("New contact")}</h3>
        <ContactForm
          edition={edition}
          contact={contact}
          onChange={setContact}
          limit={edition === "SR6" ? draft.attributes.charisma : undefined}
          enemies={enemies}
        >
          <Button onClick={save} disabled={!contact.name.trim() && !contact.archetype.trim()}>
            {changing ? t("Save Contact") : t("Add Contact")}
          </Button>
          {changing && <Button onClick={done}>{t("Cancel")}</Button>}
        </ContactForm>
      </div>
    </div>
  );
}
