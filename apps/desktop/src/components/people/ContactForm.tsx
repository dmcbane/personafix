import { useState, type ReactNode } from "react";
import type { Contact, Edition, GroupReach } from "../../store/types";
import Suggest from "../Suggest";
import { Check, Count, FIELD, Problem, Text, useAnswer } from "../magic/parts";
import { REACH, most, reachTotal } from "./contact";
import { t, tIn } from "../../lang";

interface Suggestions {
  known: { name: string; page: string; connection: number; relation: string; also: string; reach: GroupReach | null }[];
  relations: string[];
  payments: string[];
  hobbies: string[];
  lives: string[];
  ages: string[];
  genders: string[];
}

/** Everything about one contact. `limit` is the highest rating while creating an SR6 character. */
export default function ContactForm({
  edition,
  contact,
  onChange,
  limit,
  enemies = edition === "SR4",
  children,
}: {
  edition: Edition;
  contact: Contact;
  onChange: (contact: Contact) => void;
  limit?: number;
  /** Whether a contact can be an enemy. */
  enemies?: boolean;
  children: ReactNode;
}) {
  const [more, setMore] = useState(false);
  const { answer, error } = useAnswer<Suggestions>("suggest_contacts", { edition });
  const set = (change: Partial<Contact>) => onChange({ ...contact, ...change });
  const [connection, most_loyalty] = most(edition);
  const loyalty = edition === "SR6" && contact.group ? 8 : most_loyalty;
  const sr6Group = edition === "SR6" && contact.group;
  const least = contact.pet ? 0 : 1;
  // A quality can add to the Connection, on top of any limit.
  const raised = contact.raised ?? 0;
  /** A new character gets the contact of a quality as the quality says. */
  const given = limit !== undefined && !!contact.brought_by;

  const setReach = (key: keyof GroupReach, value: number) => {
    const reach = { ...contact.reach, [key]: value };
    const total = reachTotal(reach);
    set(edition === "SR4" ? { reach, group_rating: total } : { reach, connection: Math.min(connection, Math.max(1, total)) + raised });
  };
  const setRole = (archetype: string) => {
    const known = answer?.known.find((one) => one.name === archetype);
    if (edition !== "SR6" || !known) return set({ archetype });
    set({
      archetype,
      relation: known.relation,
      connection: given ? contact.connection : Math.min(known.connection || contact.connection - raised, known.reach ? connection : (limit ?? connection)) + raised,
      group: !!known.reach,
      ...(known.reach && { reach: known.reach }),
    });
  };
  const picked = answer?.known.find((one) => one.name === contact.archetype);

  const text = (key: "metatype" | "gender" | "age" | "payment" | "hobby" | "personal_life" | "location" | "group_name" | "file" | "relation", label: string, options: string[] = []) => (
    <Suggest value={contact[key]} onChange={(value) => set({ [key]: value })} options={options} placeholder={label} />
  );

  return (
    <div className="space-y-3">
      <Problem text={error} />
      <div className="flex gap-2 flex-wrap">
        <input
          type="text"
          value={contact.name}
          onChange={(e) => set({ name: e.target.value })}
          placeholder={t("Contact name")}
          className={`${FIELD} flex-1 min-w-40`}
        />
        <Suggest value={contact.archetype} onChange={setRole} options={answer?.known.map((one) => one.name) ?? []} placeholder={t("What the contact does")} />
      </div>
      {picked?.page.trim() && (
        <Text>
          {picked.page}
          {picked.also && t(". Can also be: {also}", { also: picked.also })}
        </Text>
      )}
      <div className="flex gap-4 flex-wrap">
        {given && <Text>{t("Connection {connection} and Loyalty {loyalty}, from the quality", { connection: contact.connection, loyalty: contact.loyalty })}</Text>}
        {!sr6Group && !given && (
          <Count
            label={t("Connection")}
            value={contact.connection}
            min={least + raised}
            max={Math.max(limit ?? connection, 1) + raised}
            onChange={(n) => set({ connection: n })}
          />
        )}
        {given ? null : contact.fixed_loyalty > 0 ? (
          <Text>{t("Loyalty {loyalty}, which can't change", { loyalty: contact.loyalty })}</Text>
        ) : (
          <Count label={t("Loyalty")} value={contact.loyalty} min={least} max={Math.max(limit ?? loyalty, 1)} onChange={(n) => set({ loyalty: n })} />
        )}
        {edition === "SR6" && !sr6Group && <Count label={t("Favours owed to you")} value={contact.favors} min={-24} max={48} onChange={(favors) => set({ favors })} />}
        {(enemies || contact.enemy) && <Check checked={contact.enemy} onChange={(enemy) => set({ enemy, pet: false })}>{t("Enemy")}</Check>}
        {edition === "SR5" && (
          <>
            <Check checked={contact.family} onChange={(family) => set({ family })}>{t("Family")}</Check>
            <Check checked={contact.blackmail} onChange={(blackmail) => set({ blackmail })}>{t("Blackmail")}</Check>
          </>
        )}
        {edition !== "SR4" && (
          <Check checked={contact.group} disabled={!!contact.brought_by} onChange={(group) => set({ group })}>
            {t("Group")}
          </Check>
        )}
        {edition !== "SR6" && (
          <>
            <Check checked={contact.pet} onChange={(pet) => set({ pet, enemy: false })}>{t("Pet")}</Check>
            <Check checked={contact.free} disabled={!!contact.brought_by} onChange={(free) => set({ free })}>{tIn("contact", "Free")}</Check>
          </>
        )}
      </div>
      {(sr6Group || edition === "SR4") && (
        <div className="flex gap-3 flex-wrap items-center">
          <Text>{sr6Group ? t("Group, Connection {connection}:", { connection: contact.connection }) : t("Group, +{n}:", { n: contact.group_rating })}</Text>
          {REACH.filter((r) => sr6Group || r.sr4.length > 0).map((r) => (
            <label key={r.key} className="flex items-center gap-1 text-xs font-mono text-cyber-text-dim">
              {t(r.label)}
              <select
                aria-label={t(r.label)}
                value={contact.reach[r.key]}
                onChange={(e) => setReach(r.key, Number(e.target.value))}
                className={FIELD}
              >
                {(sr6Group ? [0, 1, 2, 3] : r.sr4).map((n) => <option key={n} value={n}>{n}</option>)}
              </select>
            </label>
          ))}
        </div>
      )}
      <button onClick={() => setMore(!more)} className="text-xs font-mono text-cyber-text-dim hover:text-cyber-green">
        {more ? t("▲ less") : t("▼ more about the contact")}
      </button>
      {more && (
        <>
          <div className="flex gap-2 flex-wrap">
            {text("relation", edition === "SR6" ? t("Type, or two with a comma") : t("How you know each other"), answer?.relations)}
            {text("metatype", t("Metatype"))}
            {text("gender", t("Gender"), answer?.genders)}
            {text("age", t("Age"), answer?.ages)}
            {text("payment", t("Preferred payment"), answer?.payments)}
            {text("hobby", t("Hobby or vice"), answer?.hobbies)}
            {text("personal_life", t("Personal life"), answer?.lives)}
            {text("location", t("Location"))}
            {text("group_name", t("Name of the group"))}
            {text("file", t("Its character file"))}
          </div>
          <textarea
            value={contact.notes}
            onChange={(e) => set({ notes: e.target.value })}
            placeholder={t("Notes about the contact")}
            rows={3}
            className={`${FIELD} w-full`}
          />
        </>
      )}
      <div className="flex gap-2 flex-wrap items-center">{children}</div>
    </div>
  );
}
