import type { Dispatch, SetStateAction } from "react";
import { type ComputedCharacter } from "../../store/characterStore";
import { qualityLabel, situationalText } from "../../store/helpers";
import ItemName from "./ItemName";
import SheetSection from "./SheetSection";

export default function CharacterSheetSection({
  saved,
  showSheet,
  setShowSheet,
  hasSpells,
  hasPowers,
  hasForms,
}: {
  saved: ComputedCharacter;
  showSheet: boolean;
  setShowSheet: Dispatch<SetStateAction<boolean>>;
  hasSpells: boolean;
  hasPowers: boolean;
  hasForms: boolean;
}) {
  const { base, belongings, unapplied, pools } = saved;
  const trained = pools.skills.filter((s) => !s.knowledge && s.rating > 0);
  const knowledgePool = (name: string) => pools.skills.find((s) => s.knowledge && s.name === name)?.pool;
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button onClick={() => setShowSheet((s) => !s)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left">
        // Character Sheet
        <span className="text-xs text-cyber-text-dim ml-auto">{showSheet ? "▲ collapse" : "▼ expand"}</span>
      </button>

      {showSheet && (
        <div className="mt-4 space-y-4">

          {/* Active Skills */}
          {base.skill_groups.length > 0 && (
            <SheetSection title="Skill Groups">
              <div className="space-y-1">
                {base.skill_groups.map((g) => (
                  <div key={g.name} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="text-cyber-text">{g.name}</span>
                    <span className="flex-1 text-xs font-mono text-cyber-text-dim">{g.skills.join(", ")}</span>
                    <span className="text-xs font-mono text-cyber-blue font-bold">{g.rating}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}
          {trained.length > 0 && (
            <SheetSection title="Active Skills">
              <div className="space-y-1">
                {trained.map((skill) => (
                  <div key={skill.name}>
                    <div className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                      <span className="flex-1 text-cyber-text">{skill.name}</span>
                      <span className="text-xs font-mono text-cyber-text-dim">
                        {skill.attribute} · rating {skill.rating}
                        {skill.bonus !== 0 && ` · ${skill.bonus > 0 ? "+" : ""}${skill.bonus}`}
                      </span>
                      <span className="text-xs font-mono text-cyber-blue font-bold" title="Dice pool">
                        {skill.pool ?? "can't be used"}
                      </span>
                    </div>
                    {skill.specializations.map((sp) => (
                      <div key={sp.name} className="ml-4 text-xs font-mono text-cyber-blue/70 mt-0.5">
                        ↳ {sp.name} <span className="text-cyber-green">(+{sp.bonus})</span>
                      </div>
                    ))}
                    {skill.situational.length > 0 && (
                      <div className="ml-4 text-xs font-mono text-cyber-yellow/80 mt-0.5">
                        {situationalText(skill.situational)}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Qualities */}
          {base.qualities.length > 0 && (
            <SheetSection title="Qualities">
              <div className="space-y-1">
                {base.qualities.map((q) => (
                  <div key={q.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className={`text-xs font-mono px-1.5 py-0.5 rounded shrink-0 ${q.quality_type === "Positive" ? "bg-cyber-green-dim/30 text-cyber-green border border-cyber-green-dim" : "bg-cyber-red-dim/30 text-cyber-red border border-cyber-red-dim"}`}>
                      {q.quality_type === "Positive" ? "+" : "−"}
                    </span>
                    <span className="flex-1 text-cyber-text">{qualityLabel(q)}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{q.free ? "free" : `${q.cost} ${base.edition === "SR4" ? "BP" : "karma"}`}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Augmentations */}
          {belongings.augmentations.length > 0 && (
            <SheetSection title="Augmentations">
              <div className="space-y-1">
                {belongings.augmentations.map((a) => (
                  <div key={a.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="text-xs font-mono px-1.5 py-0.5 rounded shrink-0 bg-cyber-blue/10 border border-cyber-blue/30 text-cyber-blue">
                      {a.augmentation_type.slice(0, 3)}
                    </span>
                    <ItemName item={a} belongings={belongings} />
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{a.grade}</span>
                    <span className="text-cyber-yellow font-mono text-xs shrink-0">
                      {(a.essence_cost / 100).toFixed(2)}E
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Spells */}
          {hasSpells && base.spells.length > 0 && (
            <SheetSection title="Spells">
              <div className="space-y-1">
                {base.spells.map((s) => (
                  <div key={s.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{s.name}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{s.category} · {s.spell_type}</span>
                    <span className="text-cyber-blue font-mono text-xs shrink-0">{s.drain}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Adept Powers */}
          {hasPowers && base.adept_powers.length > 0 && (
            <SheetSection title="Adept Powers">
              <div className="space-y-1">
                {base.adept_powers.map((p) => (
                  <div key={p.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{p.name}</span>
                    {p.levels && <span className="text-cyber-text-dim font-mono text-xs">leveled</span>}
                    <span className="text-cyber-blue font-mono text-xs shrink-0">
                      {(p.cost / 100).toFixed(2)} PP
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Complex Forms */}
          {hasForms && base.complex_forms.length > 0 && (
            <SheetSection title="Complex Forms">
              <div className="space-y-1">
                {base.complex_forms.map((f) => (
                  <div key={f.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{f.name}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{f.category || `${f.target} · ${f.duration}`}</span>
                    <span className="text-cyber-blue font-mono text-xs shrink-0">{f.rating > 0 ? f.rating : f.fading}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Contacts */}
          {base.contacts.length > 0 && (
            <SheetSection title="Contacts">
              <div className="space-y-1">
                {base.contacts.map((c) => (
                  <div key={c.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <div className="flex-1 min-w-0">
                      <span className="text-cyber-text font-medium">{c.name}</span>
                      {c.archetype && <span className="text-cyber-text-dim font-mono text-xs ml-2">{c.archetype}</span>}
                    </div>
                    <span className="text-cyber-blue font-mono text-xs shrink-0">
                      {c.connection}/{c.loyalty}
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Knowledge Skills */}
          {base.knowledge_skills && base.knowledge_skills.length > 0 && (
            <SheetSection title="Knowledge &amp; Language Skills">
              <div className="space-y-1">
                {base.knowledge_skills.map((k) => (
                  <div key={k.name} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{[k.name, ...k.specializations.map((s) => s.name)].join(", ")}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{k.category}</span>
                    <span className="text-cyber-blue font-mono text-xs shrink-0">{k.native ? "Native" : `rating ${k.rating}, ${knowledgePool(k.name)} dice`}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Weapons */}
          {belongings.weapons.length > 0 && (
            <SheetSection title="Weapons">
              <div className="space-y-1">
                {belongings.weapons.map((w) => (
                  <div key={w.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <ItemName item={w} belongings={belongings} />
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{w.category}</span>
                    <span className="text-cyber-yellow font-mono text-xs shrink-0">{w.damage}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Armor */}
          {belongings.armor.length > 0 && (
            <SheetSection title="Armor">
              <div className="space-y-1">
                {belongings.armor.map((a) => (
                  <div key={a.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <ItemName item={a} belongings={belongings} />
                    <span className="text-cyber-blue font-mono text-xs shrink-0">
                      {a.armor_value} armor
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Vehicles */}
          {belongings.vehicles.length > 0 && (
            <SheetSection title="Vehicles">
              <div className="space-y-1">
                {belongings.vehicles.map((v) => (
                  <div key={v.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <ItemName item={v} belongings={belongings} />
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">
                      Bod {v.body} / Han {v.handling} / Pil {v.pilot}
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Gear */}
          {belongings.gear.length > 0 && (
            <SheetSection title="Gear">
              <div className="space-y-1">
                {belongings.gear.map((g) => (
                  <div key={g.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <ItemName item={g} belongings={belongings} />
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{g.category}</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {unapplied.length > 0 && (
            <SheetSection title="Bonuses not applied yet">
              <p className="text-xs text-cyber-text-dim mb-1">
                personafix can't work these out yet, so add them yourself.
              </p>
              <ul className="space-y-1 text-xs font-mono text-cyber-yellow">
                {unapplied.map((u, i) => (
                  <li key={i}>{u}</li>
                ))}
              </ul>
            </SheetSection>
          )}

          {base.qualities.length === 0 && belongings.augmentations.length === 0 &&
           base.spells.length === 0 && base.adept_powers.length === 0 &&
           base.complex_forms.length === 0 && base.contacts.length === 0 &&
           belongings.weapons.length === 0 && belongings.armor.length === 0 &&
           belongings.vehicles.length === 0 && belongings.gear.length === 0 && (
            <p className="text-cyber-text-dim text-sm font-mono">No equipment recorded.</p>
          )}
        </div>
      )}
    </div>
  );
}
