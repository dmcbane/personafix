import { useState } from "react";
import { useCharacterStore, type Contact } from "../store/characterStore";

const ARCHETYPES = [
  "Fixer", "Street Doc", "Decker", "Rigger", "Face", "Weapons Dealer",
  "Gang Leader", "Corp Contact", "Law Enforcement", "Smuggler", "Other",
];

export default function ContactPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const addContact = useCharacterStore((s) => s.addContact);
  const removeContact = useCharacterStore((s) => s.removeContact);
  const validate = useCharacterStore((s) => s.validate);

  const [name, setName] = useState("");
  const [archetype, setArchetype] = useState(ARCHETYPES[0]);
  const start = draft?.edition === "SR6" ? 1 : 2;
  const [connection, setConnection] = useState(start);
  const [loyalty, setLoyalty] = useState(start);
  const [groupRating, setGroupRating] = useState(0);
  const [enemy, setEnemy] = useState(false);

  if (!draft) return null;

  const isSR4 = draft.edition === "SR4";
  // Ratings can't be above Charisma, and there is nothing to buy over the free points.
  const isSR6 = draft.edition === "SR6";
  const highest = isSR6 ? draft.attributes.charisma : 6;
  const isKarma = !isSR4 || draft.build?.method === "Karma";
  const costUnit = isSR6 ? "points" : isKarma ? "karma" : "BP";
  /** SR4 karma characters pay twice as much per point. */
  const pointCost = isSR4 && isKarma ? 2 : 1;

  const points = (c: Contact) => c.connection + c.loyalty + c.group_rating;
  const total = (enemies: boolean) =>
    draft.contacts
      .filter((c) => c.enemy === enemies && !c.free)
      .reduce((sum, c) => sum + points(c), 0);
  const totalContactPoints = total(false);

  // SR5: Charisma × 3 (or as the preset says) free contact points; overflow costs 1 karma per point
  const multiplier = draft.build?.contact_multiplier ?? 3;
  const sr5FreePool = isSR4 ? 0 : draft.attributes.charisma * multiplier;
  const sr5Overflow = isSR4 ? 0 : Math.max(0, totalContactPoints - sr5FreePool);

  const handleAdd = () => {
    if (!name.trim()) return;
    const contact: Contact = {
      id: `${name.toLowerCase().replace(/\s+/g, "_")}_${Date.now()}`,
      name: name.trim(),
      connection,
      loyalty,
      archetype,
      notes: "",
      group_rating: isSR4 ? groupRating : 0,
      enemy: isSR4 && enemy,
      free: false,
    };
    addContact(contact);
    validate();
    setName("");
    setConnection(start);
    setLoyalty(start);
    setGroupRating(0);
    setEnemy(false);
  };

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // Contacts
      </h2>
      <div className="text-sm text-cyber-text-dim font-mono mb-4">
        {isSR4 ? (
          <>
            Contacts:{" "}
            <span className="text-cyber-blue">{totalContactPoints * pointCost}</span> {costUnit}
            {total(true) > 0 && (
              <span className="text-cyber-green ml-2">
                Enemies: −{total(true) * pointCost} {costUnit}
              </span>
            )}
            <span className="text-cyber-text-dim">
              {" "}({pointCost} per point of connection, loyalty and group rating)
            </span>
          </>
        ) : (
          <>
            Contact pool:{" "}
            <span className={totalContactPoints > sr5FreePool ? "text-cyber-yellow" : "text-cyber-blue"}>
              {totalContactPoints}
            </span>
            <span className="text-cyber-text-dim">/{sr5FreePool} free (CHA × {multiplier})</span>
            {!isSR6 && sr5Overflow > 0 && (
              <span className="text-cyber-yellow ml-2">
                +{sr5Overflow} karma overflow
              </span>
            )}
          </>
        )}
      </div>

      {/* Current contacts */}
      {draft.contacts.length > 0 && (
        <div className="space-y-1 mb-4">
          {draft.contacts.map((c) => (
            <div
              key={c.id}
              className="flex items-center gap-3 bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
            >
              <div className="flex-1 min-w-0">
                <span className="text-cyber-text font-medium">{c.name}</span>
                <span className="text-cyber-text-dim font-mono text-xs ml-2">
                  {[c.archetype, c.enemy && "Enemy", c.group_rating > 0 && `Group ${c.group_rating}`]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              <div className="flex items-center gap-2 font-mono text-xs shrink-0">
                <span title="Connection" className="text-cyber-blue">
                  CON {c.connection}
                </span>
                <span className="text-cyber-border">·</span>
                <span title="Loyalty" className="text-cyber-green">
                  LOY {c.loyalty}
                </span>
                <span className="text-cyber-text-dim">
                  {c.free ? "(free)" : `(${c.enemy ? "−" : ""}${points(c) * pointCost} ${costUnit})`}
                </span>
              </div>
              <button
                disabled={c.free}
                title={c.free ? "Comes with a life module" : undefined}
                onClick={() => { removeContact(c.id); validate(); }}
                className="disabled:opacity-30 text-cyber-red hover:text-cyber-red/80 transition-colors ml-1"
              >
                X
              </button>
            </div>
          ))}
        </div>
      )}

      {/* Add contact form */}
      <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
        <h3 className="text-sm font-mono text-cyber-text-dim">Add Contact</h3>
        <div className="grid grid-cols-2 gap-3">
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleAdd()}
            placeholder="Contact name"
            className="col-span-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm"
          />
          <div>
            <label className="text-xs text-cyber-text-dim block mb-1 font-mono">
              Archetype
            </label>
            <select
              value={archetype}
              onChange={(e) => setArchetype(e.target.value)}
              className="w-full bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm"
            >
              {ARCHETYPES.map((a) => (
                <option key={a} value={a}>
                  {a}
                </option>
              ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-2">
            <div>
              <label className="text-xs text-cyber-text-dim block mb-1 font-mono">
                Connection (1–{highest})
              </label>
              <input
                type="number"
                min={1}
                max={highest}
                value={connection}
                onChange={(e) =>
                  setConnection(Math.max(1, Math.min(highest, Number(e.target.value))))
                }
                className="w-full bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm text-center"
              />
            </div>
            <div>
              <label className="text-xs text-cyber-text-dim block mb-1 font-mono">
                Loyalty (1–{highest})
              </label>
              <input
                type="number"
                min={1}
                max={highest}
                value={loyalty}
                onChange={(e) =>
                  setLoyalty(Math.max(1, Math.min(highest, Number(e.target.value))))
                }
                className="w-full bg-cyber-surface border border-cyber-border rounded px-2 py-1.5 text-sm text-center"
              />
            </div>
          </div>
        </div>
        {isSR4 && (
          <div className="flex items-center gap-4 text-xs text-cyber-text-dim font-mono">
            <label className="flex items-center gap-2">
              Group rating
              <input
                type="number"
                min={0}
                max={20}
                value={groupRating}
                onChange={(e) => setGroupRating(Math.min(20, Math.max(0, Number(e.target.value))))}
                className="w-16 bg-cyber-surface border border-cyber-border rounded px-2 py-1 text-center"
              />
            </label>
            <label className="flex items-center gap-2">
              <input type="checkbox" checked={enemy} onChange={(e) => setEnemy(e.target.checked)} />
              Enemy
            </label>
          </div>
        )}
        <div className="flex items-center justify-between">
          <span className="text-xs text-cyber-text-dim font-mono">
            {isSR4
              ? <>Cost: <span className="text-cyber-blue">{enemy && "−"}
                {(connection + loyalty + groupRating) * pointCost} {costUnit}</span></>
              : <>{connection + loyalty} contact points {!isSR6 && sr5Overflow > 0 ? <span className="text-cyber-yellow">(may cost karma)</span> : null}</>
            }
          </span>
          <button
            onClick={handleAdd}
            disabled={!name.trim()}
            className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green disabled:opacity-40 rounded text-sm font-medium text-cyber-green transition-all"
          >
            Add Contact
          </button>
        </div>
      </div>
    </div>
  );
}
