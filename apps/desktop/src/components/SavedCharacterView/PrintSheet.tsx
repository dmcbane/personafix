import { powerLabel } from "../CritterPowers";
import { movementLabel, movementText } from "../MovementLines";
import { initiativeText, martialArts, powersNow, qualityLabel, situationalText, softwareKnowledge, sr6Knowledge, traditionLabel } from "../../store/helpers";
import { armorText, partsText, essenceText } from "./items";
import { formDetails, formLabel, formNumbers, initiativeLine, learnedLines } from "../resonance/text";
import { sr6Stats } from "../sr6/Sheet";
import { magicLines } from "../sr6/magicText";
import { Fragment } from "react";
import { weaponNumbers } from "../weaponNumbers";
import { metatypeLabel, type ComputedCharacter } from "../../store/characterStore";

export default function PrintSheet({
  base,
  saved,
  attrs,
  tradition,
  hasSpells,
  hasPowers,
  hasForms,
}: {
  base: ComputedCharacter["base"];
  saved: ComputedCharacter;
  attrs: ComputedCharacter["computed_attributes"];
  tradition: ComputedCharacter["base"]["magic_tradition"];
  hasSpells: boolean;
  hasPowers: boolean;
  hasForms: boolean;
}) {
  const { belongings, pools, resonance } = saved;
  const arts = martialArts(base.items);
  const software = softwareKnowledge(saved);
  const trained = pools.skills.filter((s) => !s.knowledge && s.rating > 0);
  return (
    <div id="print-sheet" style={{ display: "none" }}>
      <h1>{base.name}</h1>
      <p style={{ color: "#555", fontSize: "0.85rem", marginBottom: "0.5rem" }}>
        {base.edition} · {metatypeLabel(base.metatype, base.racial_limits?.metavariant)}{tradition ? ` · ${traditionLabel(tradition)}${base.tradition_name ? ` (${base.tradition_name})` : ""}` : ""}
      </p>

      <h2>Attributes</h2>
      <div className="grid-2">
        {([
          ["Body", attrs.body], ["Agility", attrs.agility], ["Reaction", attrs.reaction],
          ["Strength", attrs.strength], ["Willpower", attrs.willpower], ["Logic", attrs.logic],
          ["Intuition", attrs.intuition], ["Charisma", attrs.charisma], ["Edge", attrs.edge],
        ] as [string, number][]).map(([label, value]) => (
          <div key={label} className="attr-box">
            <div className="attr-label">{label}</div>
            <div className="attr-value">{value}</div>
          </div>
        ))}
        <div className="attr-box"><div className="attr-label">Essence</div><div className="attr-value">{(attrs.essence / 100).toFixed(2)}</div></div>
        {attrs.magic !== null && <div className="attr-box"><div className="attr-label">Magic</div><div className="attr-value">{attrs.magic}</div></div>}
        {attrs.resonance !== null && <div className="attr-box"><div className="attr-label">Resonance</div><div className="attr-value">{attrs.resonance}</div></div>}
      </div>

      <h2>Derived Stats</h2>
      <div className="grid-2">
        <div className="attr-box"><div className="attr-label">Physical CM</div><div className="attr-value">{saved.physical_condition_monitor}</div></div>
        <div className="attr-box"><div className="attr-label">Stun CM</div><div className="attr-value">{saved.stun_condition_monitor}</div></div>
        <div className="attr-box"><div className="attr-label">Initiative</div><div className="attr-value">{initiativeText(saved)}</div></div>
        <div className="attr-box"><div className="attr-label">Karma / Nuyen</div><div className="attr-value">{saved.total_karma_earned - saved.total_karma_spent}k / ¥{saved.nuyen.toLocaleString()}</div></div>
        {sr6Stats(saved).map(([label, value]) => (
          <div key={label} className="attr-box"><div className="attr-label">{label}</div><div className="attr-value">{value}</div></div>
        ))}
        {pools.limits.map((l) => (
          <div key={l.name} className="attr-box"><div className="attr-label">{l.name} limit</div><div className="attr-value">{l.value}</div></div>
        ))}
        {belongings.armor.length > 0 && <div className="attr-box"><div className="attr-label">Effective Armor</div><div className="attr-value">{armorText(saved)}</div></div>}
        {saved.arms.special_armor.map((a) => (
          <div key={a.against} className="attr-box"><div className="attr-label">Armor vs {a.against}</div><div className="attr-value">{a.rating}</div></div>
        ))}
      </div>

      {saved.critter.powers.length > 0 && (<>
        <h2>Critter Powers</h2>
        {saved.critter.powers.map((p, i) => (
          <div key={p.item_id || i} className="item-row"><span>{powerLabel(p)}</span><span>{p.details}</span></div>
        ))}
      </>)}

      {saved.movement.length > 0 && (<>
        <h2>Movement per combat turn</h2>
        {saved.movement.map((m) => (
          <div key={m.form + m.way} className="item-row"><span>{movementLabel(m)}</span><span>{movementText(m)}</span></div>
        ))}
      </>)}

      {base.qualities.length > 0 && (<>
        <h2>Qualities</h2>
        {base.qualities.map((q) => (
          <div key={q.id} className="item-row"><span>{qualityLabel(q)}</span><span>{q.quality_type} ({q.free ? "free" : `${q.cost} ${base.edition === "SR4" ? "BP" : "karma"}`})</span></div>
        ))}
      </>)}

      {belongings.augmentations.length > 0 && (<>
        <h2>Augmentations</h2>
        {belongings.augmentations.map((a) => (
          <div key={a.id} className="item-row"><span>{a.name}{partsText(belongings, a.id)}</span><span>{a.augmentation_type} · {a.grade} · {essenceText(a)}E</span></div>
        ))}
      </>)}

      {trained.length > 0 && (<>
        <h2>Skills</h2>
        {trained.map((s) => (
          <div key={s.name}>
            <div className="item-row"><span>{s.name}</span><span>{s.pool ?? "–"} dice ({s.attribute}, rating {s.rating})</span></div>
            {s.specializations.map((sp) => (
              <div key={sp.name} style={{ paddingLeft: "1rem", fontSize: "0.8em", color: "#555" }}>↳ {sp.name} (+{sp.bonus})</div>
            ))}
            {s.situational.length > 0 && (
              <div style={{ paddingLeft: "1rem", fontSize: "0.8em", color: "#555" }}>{situationalText(s.situational)}</div>
            )}
          </div>
        ))}
      </>)}

      {base.skill_groups.length > 0 && (<>
        <h2>Skill Groups</h2>
        {base.skill_groups.map((g) => (
          <div key={g.name} className="item-row"><span>{g.name} ({g.skills.join(", ")})</span><span>{g.rating}</span></div>
        ))}
      </>)}

      {arts.length > 0 && (<>
        <h2>Martial Arts</h2>
        {arts.map((a) => (
          <div key={a.id} className="item-row"><span>{a.name}</span><span>{a.teaches}</span></div>
        ))}
      </>)}

      {base.knowledge_skills.length + software.length > 0 && (<>
        <h2>Knowledge &amp; Language Skills</h2>
        {base.knowledge_skills.map((k) => (
          <div key={k.name} className="item-row"><span>{[k.name, ...k.specializations.map((s) => s.name)].join(", ")}</span><span>{base.edition === "SR6" ? sr6Knowledge(k) : k.native ? "Native" : k.rating} ({k.category})</span></div>
        ))}
        {software.map((k) => (
          <div key={k.name} className="item-row"><span>{k.name}</span><span>{k.rating} (software)</span></div>
        ))}
      </>)}

      {!saved.sr6 && hasSpells && base.spells.length > 0 && (<>
        <h2>Spells</h2>
        {base.spells.map((s) => {
          const casting = saved.magic.spells.find((c) => c.id === s.id);
          const dice = casting && casting.pool !== null ? `${casting.pool} dice · ` : "";
          return (
            <div key={s.id} className="item-row"><span>{s.name}</span><span>{s.category} · {dice}drain {casting?.drain ?? s.drain}</span></div>
          );
        })}
      </>)}

      {!saved.sr6 && hasPowers && base.adept_powers.length > 0 && (<>
        <h2>Adept Powers</h2>
        {powersNow(saved).map((p) => (
          <div key={p.id} className="item-row"><span>{p.name}{p.levels ? ` ${p.level}` : ""}</span><span>{(p.cost / 100).toFixed(2)} PP</span></div>
        ))}
      </>)}

      {magicLines(saved.sr6?.magic ?? null).map(([title, lines]) => (
        <Fragment key={title}>
          <h2>{title}</h2>
          {lines.map(([name, details], i) => <div key={i} className="item-row"><span>{name}</span><span>{details}</span></div>)}
        </Fragment>
      ))}

      {hasForms && base.complex_forms.length > 0 && (<>
        <h2>Complex Forms</h2>
        {base.complex_forms.map((f) => (
          <div key={f.id} className="item-row"><span>{formLabel(f)}</span><span>{[formDetails(f), ...formNumbers(resonance.forms.find((d) => d.id === f.id))].join(" · ")}</span></div>
        ))}
      </>)}

      {resonance.persona && (<>
        <h2>Living Persona</h2>
        {resonance.persona.attributes.map((a) => (
          <div key={a.name} className="item-row"><span>{a.name}</span><span>{a.value}</span></div>
        ))}
        {resonance.persona.initiatives.map((i) => (
          <div key={i.name} className="item-row"><span>Matrix initiative, {i.name.toLowerCase()}</span><span>{initiativeLine(i, base.edition)}</span></div>
        ))}
      </>)}

      {hasForms && learnedLines(base.items).length > 0 && (<>
        <h2>Stream, Sprites and Echoes</h2>
        {learnedLines(base.items).map((l) => (
          <div key={l.id} className="item-row"><span>{l.name}</span><span>{l.details}</span></div>
        ))}
      </>)}

      {base.contacts.length > 0 && (<>
        <h2>Contacts</h2>
        {base.contacts.map((c) => (
          <div key={c.id} className="item-row"><span>{c.name || "Contact"} {c.archetype ? `(${c.archetype})` : ""}</span><span>C{c.connection}/L{c.loyalty}</span></div>
        ))}
      </>)}

      {saved.sr6 && (<>
        <h2>Weapons</h2>
        {saved.sr6.weapons.map((w, i) => (
          <div key={i} className="item-row">
            <span>{w.name}{w.parts.length > 0 && ` (${w.parts.join(", ")})`}</span>
            <span>
              {w.pool ?? "—"} dice, AR {w.attack_ratings.map((r) => r ?? "—").join("/")}, {w.damage}
              {w.modes.length > 0 && `, ${w.modes.map((m) => m.name).join("/")}`}
              {w.magazines.length > 0 && `, ${w.magazines.join(" or ")}`}
            </span>
          </div>
        ))}
        {saved.sr6.matrix.persona && <h2>Matrix</h2>}
        {saved.sr6.matrix.resonance?.in_use && (
          <div className="item-row">
            <span>Living persona</span>
            <span>A/S/D/F {saved.sr6.matrix.persona?.attributes.map((x) => x.value).join("/")}, submersion grade {saved.submersion_grade}</span>
          </div>
        )}
        {saved.sr6.matrix.devices.map((d) => (
          <div key={d.id} className="item-row">
            <span>{d.name}{d.programs.length > 0 && ` (${d.programs.map((p) => p.name).join(", ")})`}</span>
            <span>Device Rating {d.device_rating}, A/S/D/F {d.attributes.join("/")}, {d.condition_monitor} boxes</span>
          </div>
        ))}
        {saved.sr6.vehicles.length > 0 && <h2>Vehicles</h2>}
        {saved.sr6.vehicles.map((v) => (
          <div key={v.id} className="item-row">
            <span>{v.name}{v.parts.length > 0 && ` (${v.parts.join(", ")})`}</span>
            <span>
              {v.stats.map((s) => `${s.name} ${s.value}`).join(", ")}, AR {v.drivers[0].attack_rating}, DR {v.drivers[0].defense_rating}, {v.condition_monitor} boxes
              {v.weapons.length > 0 && `; ${v.weapons.map((w) => `${w.name} ${w.damage}`).join(", ")}`}
            </span>
          </div>
        ))}
      </>)}
      {saved.arms.weapons.length > 0 && (<>
        <h2>Weapons</h2>
        {saved.arms.weapons.map((w, i) => (
          <div key={i} className="item-row">
            <span>{w.name}{w.parts.length > 0 && ` (with ${w.parts.join(", ")})`}</span>
            <span>
              {[w.pool === null ? "" : `${w.pool} dice`, ...weaponNumbers(w).map(([label, value]) => `${label} ${value}`),
                w.loadable.find((a) => a.id === w.loaded)?.label ?? ""]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </div>
        ))}
      </>)}

      {belongings.armor.length > 0 && (<>
        <h2>Armor</h2>
        {belongings.armor.map((a) => (
          <div key={a.id} className="item-row"><span>{a.name}{partsText(belongings, a.id)}</span><span>Armor {a.armor_value}</span></div>
        ))}
      </>)}

      {saved.matrix.devices.filter((d) => d.active).map((d) => (
        <p key={d.item_id}>
          <strong>Matrix, {d.name}:</strong> {d.attributes.map((a) => `${a.name} ${a.value}`).join(", ")}
          {"; "}{saved.matrix.initiative.map((m) => `${m.mode} initiative ${base.edition === "SR4" ? `${m.score} (${m.dice} passes)` : `${m.score}+${m.dice}d6`}`).join(", ")}
          {d.running.length > 0 && `; running ${d.running.join(", ")}`}
        </p>
      ))}
      {saved.drugs.map((d) => (
        <p key={d.item_id}><strong>{d.name}:</strong> {d.facts.join("; ")}</p>
      ))}
      {saved.vehicles.length > 0 && (<>
        <h2>Vehicles</h2>
        {saved.vehicles.map((v) => (
          <div key={v.item_id} className="item-row"><span>{v.name}{partsText(belongings, v.item_id)}</span><span>Bod {v.stats.body} / Arm {v.stats.armor} / Han {v.stats.handling} / Pil {v.stats.pilot} / Sen {v.stats.sensor}</span></div>
        ))}
      </>)}

      {belongings.gear.length > 0 && (<>
        <h2>Gear</h2>
        {belongings.gear.map((g) => (
          <div key={g.id} className="item-row">
            <span>{g.name}{partsText(belongings, g.id)}</span>
            <span>{g.category}{g.rating !== null && g.rating !== undefined ? ` R${g.rating}` : ""}</span>
          </div>
        ))}
      </>)}

      {base.notes && (<>
        <h2>Notes</h2>
        <p style={{ whiteSpace: "pre-wrap", fontSize: "0.85rem" }}>{base.notes}</p>
      </>)}
    </div>
  );
}
