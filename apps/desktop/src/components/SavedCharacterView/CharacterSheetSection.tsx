import { said } from "../../lang";
import type { Dispatch, SetStateAction } from "react";
import { type ComputedCharacter } from "../../store/characterStore";
import { martialArts, powersNow, qualityLabel, situationalText, softwareKnowledge, sr6Knowledge } from "../../store/helpers";
import { CastingNumbers, spellDetails } from "../magic/Spells";
import { PowerLines } from "../CritterPowers";
import DrugList from "../DrugList";
import { HomeNode } from "../Ai";
import MatrixCard from "../MatrixCard";
import { FormNumbers } from "../resonance/Forms";
import { formDetails, formLabel, learnedLines } from "../resonance/text";
import VehicleCard from "../VehicleCard";
import ItemName from "./ItemName";
import { partsOf, essenceText } from "./items";
import SheetSection from "./SheetSection";
import WeaponList from "../WeaponList";
import Sr6Matrix from "../sr6/Matrix";
import Sr6Vehicles from "../sr6/Vehicles";
import { magicLines } from "../sr6/magicText";
import { Line } from "../magic/parts";
import Sr6Weapons from "../sr6/Weapons";
import type { LedgerEvent, WeaponStats } from "../../store/types";

export default function CharacterSheetSection({
  saved,
  showSheet,
  setShowSheet,
  hasSpells,
  hasPowers,
  hasForms,
  applying,
  apply,
  onRoll,
  onLoad,
}: {
  saved: ComputedCharacter;
  showSheet: boolean;
  setShowSheet: Dispatch<SetStateAction<boolean>>;
  hasSpells: boolean;
  hasPowers: boolean;
  hasForms: boolean;
  applying: boolean;
  apply: (events: LedgerEvent[]) => void;
  onRoll: (pool: number, label: string) => void;
  onLoad: (weapon: WeaponStats, ammunition: string) => void;
}) {
  const { base, belongings, unapplied, pools, arms } = saved;
  const arts = martialArts(base.items);
  const software = softwareKnowledge(saved);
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

          {arts.length > 0 && (
            <SheetSection title="Martial Arts">
              <div className="space-y-1">
                {arts.map((a) => (
                  <div key={a.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="text-cyber-text">{a.name}</span>
                    <span className="flex-1 text-right text-xs font-mono text-cyber-text-dim">{a.teaches}</span>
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

          {saved.critter.powers.length > 0 && (
            <SheetSection title="Critter Powers">
              <PowerLines powers={saved.critter.powers} />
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
                      {essenceText(a)}E
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Spells */}
          {!saved.sr6 && hasSpells && base.spells.length > 0 && (
            <SheetSection title="Spells">
              <div className="space-y-1">
                {base.spells.map((s) => (
                  <div key={s.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{s.name}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{spellDetails(s)}</span>
                    <CastingNumbers casting={saved.magic.spells.find((c) => c.id === s.id)} />
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Adept Powers */}
          {!saved.sr6 && hasPowers && base.adept_powers.length > 0 && (
            <SheetSection title="Adept Powers">
              <div className="space-y-1">
                {powersNow(saved).map((p) => (
                  <div key={p.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{p.name}</span>
                    {p.levels && <span className="text-cyber-text-dim font-mono text-xs">level {p.level}</span>}
                    <span className="text-cyber-blue font-mono text-xs shrink-0">
                      {(p.cost / 100).toFixed(2)} PP
                    </span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {magicLines(saved.sr6?.magic ?? null).map(([title, lines]) => (
            <SheetSection key={title} title={title}>
              {lines.map(([name, details], i) => <Line key={i} name={name} details={details} />)}
            </SheetSection>
          ))}

          {/* Complex Forms */}
          {hasForms && base.complex_forms.length > 0 && (
            <SheetSection title="Complex Forms">
              <div className="space-y-1">
                {base.complex_forms.map((f) => (
                  <div key={f.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{formLabel(f)}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{formDetails(f)}</span>
                    <FormNumbers dice={saved.resonance.forms.find((d) => d.id === f.id)} />
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {hasForms && learnedLines(base.items).length > 0 && (
            <SheetSection title="Stream, Sprites and Echoes">
              <div className="space-y-1">
                {learnedLines(base.items).map((l) => (
                  <div key={l.id} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{l.name}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{l.details}</span>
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
                      <span className="text-cyber-text font-medium">{c.name || "Contact"}</span>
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
          {base.knowledge_skills.length + software.length > 0 && (
            <SheetSection title="Knowledge &amp; Language Skills">
              <div className="space-y-1">
                {base.knowledge_skills.map((k) => (
                  <div key={k.name} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{[k.name, ...k.specializations.map((s) => s.name)].join(", ")}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">{k.category}</span>
                    <span className="text-cyber-blue font-mono text-xs shrink-0">{base.edition === "SR6" ? sr6Knowledge(k) : k.native ? "Native" : `rating ${k.rating}, ${knowledgePool(k.name)} dice`}</span>
                  </div>
                ))}
                {software.map((k) => (
                  <div key={k.name} className="flex items-center gap-2 bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <span className="flex-1 text-cyber-text">{k.name}</span>
                    <span className="text-cyber-text-dim font-mono text-xs shrink-0">from software</span>
                    <span className="text-cyber-blue font-mono text-xs shrink-0">rating {k.rating}, {k.pool} dice</span>
                  </div>
                ))}
              </div>
            </SheetSection>
          )}

          {/* Weapons */}
          {saved.sr6 && (
            <SheetSection title="Weapons">
              <Sr6Weapons weapons={saved.sr6.weapons} busy={applying} apply={apply} onRoll={onRoll} />
            </SheetSection>
          )}
          {arms.weapons.length > 0 && (
            <SheetSection title="Weapons">
              <WeaponList arms={arms} busy={applying} onRoll={onRoll} onLoad={onLoad} />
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
          {saved.sr6?.matrix.persona && (
            <SheetSection title="Matrix">
              <Sr6Matrix saved={saved} busy={applying} apply={apply} onRoll={onRoll} />
            </SheetSection>
          )}
          {saved.sr6 && saved.sr6.vehicles.length > 0 && (
            <SheetSection title="Vehicles">
              <Sr6Vehicles saved={saved} busy={applying} apply={apply} onRoll={onRoll} />
            </SheetSection>
          )}
          {saved.vehicles.length > 0 && (
            <SheetSection title="Vehicles">
              <div className="space-y-2">
                {saved.vehicles.map((v) => (
                  <VehicleCard key={v.item_id} vehicle={v} parts={partsOf(belongings, v.item_id)} busy={applying} onLoad={onLoad} />
                ))}
              </div>
            </SheetSection>
          )}

          {saved.ai && (
            <SheetSection title="A.I.">
              <HomeNode saved={saved} busy={applying} apply={apply} />
              {saved.ai.programs.length > 0 && <p className="mt-2 text-xs font-mono text-cyber-text">Knows {saved.ai.programs.map((p) => p.name).join(", ")}</p>}
            </SheetSection>
          )}

          {/* Matrix */}
          {saved.matrix.devices.length > 0 && (
            <SheetSection title="Matrix">
              <MatrixCard saved={saved} busy={applying} apply={apply} onRoll={onRoll} />
            </SheetSection>
          )}

          {/* Drugs */}
          {saved.drugs.length > 0 && (
            <SheetSection title="Drugs">
              <DrugList drugs={saved.drugs} busy={applying} apply={apply} />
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
                  <li key={i}>{said(u)}</li>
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
