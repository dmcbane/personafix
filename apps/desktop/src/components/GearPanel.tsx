import { useState } from "react";
import {
  useCharacterStore,
  type DraftWeapon,
  type DraftArmor,
  type DraftVehicle,
} from "../store/characterStore";
import { QuoteLine, useQuote } from "./Quote";
import { useGameDataStore } from "../store/gameDataStore";

type Section = "Weapons" | "Armor" | "Vehicles";

const SECTION_BTN = (active: boolean) =>
  `px-3 py-1 text-xs font-mono rounded border transition-colors ${
    active
      ? "border-cyber-blue text-cyber-blue bg-cyber-blue/10"
      : "border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
  }`;

const CAT_BTN = (active: boolean) =>
  `px-2.5 py-1 rounded text-xs font-mono transition-all ${
    active
      ? "bg-cyber-green-dim border border-cyber-green text-cyber-green shadow-glow"
      : "bg-cyber-card border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright"
  }`;

export default function GearPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const addWeapon = useCharacterStore((s) => s.addWeapon);
  const removeWeapon = useCharacterStore((s) => s.removeWeapon);
  const budget = useCharacterStore((s) => s.budget);
  const addArmor = useCharacterStore((s) => s.addArmor);
  const removeArmor = useCharacterStore((s) => s.removeArmor);
  const addVehicle = useCharacterStore((s) => s.addVehicle);
  const removeVehicle = useCharacterStore((s) => s.removeVehicle);
  const gameWeapons = useGameDataStore((s) => s.weapons);
  const gameArmor = useGameDataStore((s) => s.armor);
  const gameVehicles = useGameDataStore((s) => s.vehicles);

  const [section, setSection] = useState<Section>("Weapons");
  const [search, setSearch] = useState("");
  const [catFilter, setCatFilter] = useState("All");
  const [selected, setSelected] = useState("");

  const kind = { Weapons: "weapons/weapons", Armor: "armor/armors", Vehicles: "vehicles/vehicles" }[section];
  const quoted = useQuote(draft?.edition ?? "", kind, selected);

  if (!draft) return null;

  const nuyenSpent = budget.find((b) => b.label === "¥")?.spent ?? 0;
  const weaponCategories = Array.from(new Set(gameWeapons.map((w) => w.category))).sort();

  const availableWeapons = gameWeapons.filter((w) => {
    if (catFilter !== "All" && w.category !== catFilter) return false;
    if (search && !w.name.toLowerCase().includes(search.toLowerCase())) return false;
    return true;
  });

  const availableArmor = gameArmor.filter((a) => {
    if (search && !a.name.toLowerCase().includes(search.toLowerCase())) return false;
    return true;
  });

  const availableVehicles = gameVehicles.filter((v) => {
    if (search && !v.name.toLowerCase().includes(search.toLowerCase())) return false;
    return true;
  });

  const handleAddWeapon = () => {
    const gw = availableWeapons.find((w) => w.name === selected);
    if (!gw || !quoted.quote) return;
    const weapon: DraftWeapon = {
      id: crypto.randomUUID(),
      name: gw.name,
      category: gw.category,
      damage: gw.damage,
      ap: gw.ap,
      mode: gw.mode,
      recoil_comp: parseInt(gw.recoil_comp) || 0,
      ammo: gw.ammo,
      availability: gw.availability,
      cost: quoted.cost,
      source: gw.source,
      page: gw.page,
    };
    addWeapon(weapon);
    setSelected("");
  };

  const handleAddArmor = () => {
    const ga = availableArmor.find((a) => a.name === selected);
    if (!ga || !quoted.quote) return;
    const armor: DraftArmor = {
      id: crypto.randomUUID(),
      name: ga.name,
      armor_value: parseInt(ga.armor_value) || 0,
      availability: ga.availability,
      cost: quoted.cost,
      source: ga.source,
      page: ga.page,
    };
    addArmor(armor);
    setSelected("");
  };

  const handleAddVehicle = () => {
    const gv = availableVehicles.find((v) => v.name === selected);
    if (!gv || !quoted.quote) return;
    const vehicle: DraftVehicle = {
      id: crypto.randomUUID(),
      name: gv.name,
      handling: gv.handling,
      speed: parseInt(gv.speed) || 0,
      acceleration: parseInt(gv.acceleration) || 0,
      body: parseInt(gv.body) || 0,
      armor: parseInt(gv.armor) || 0,
      pilot: parseInt(gv.pilot) || 0,
      sensor: parseInt(gv.sensor) || 0,
      availability: gv.availability,
      cost: quoted.cost,
      source: gv.source,
      page: gv.page,
    };
    addVehicle(vehicle);
    setSelected("");
  };

  const handleAdd =
    section === "Weapons" ? handleAddWeapon
    : section === "Armor" ? handleAddArmor
    : handleAddVehicle;

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // Gear
      </h2>

      {/* Stats */}
      <div className="flex gap-4 text-sm text-cyber-text-dim mb-4 font-mono">
        <span>
          Nuyen spent:{" "}
          <span className="text-cyber-text">¥{nuyenSpent.toLocaleString()}</span>
        </span>
        {draft.weapons.length > 0 && (
          <span>Weapons: <span className="text-cyber-text">{draft.weapons.length}</span></span>
        )}
        {draft.armor.length > 0 && (
          <span>Armor: <span className="text-cyber-text">{draft.armor.length}</span></span>
        )}
        {draft.vehicles.length > 0 && (
          <span>Vehicles: <span className="text-cyber-text">{draft.vehicles.length}</span></span>
        )}
      </div>

      {/* Section tabs */}
      <div className="flex gap-2 mb-3">
        {(["Weapons", "Armor", "Vehicles"] as Section[]).map((s) => (
          <button
            key={s}
            onClick={() => { setSection(s); setCatFilter("All"); setSearch(""); setSelected(""); }}
            className={SECTION_BTN(section === s)}
          >
            {s} ({s === "Weapons" ? gameWeapons.length : s === "Armor" ? gameArmor.length : gameVehicles.length})
          </button>
        ))}
      </div>

      {/* Category filter (weapons only) */}
      {section === "Weapons" && (
        <div className="flex gap-1.5 mb-3 flex-wrap">
          <button onClick={() => { setCatFilter("All"); setSelected(""); }} className={CAT_BTN(catFilter === "All")}>
            All
          </button>
          {weaponCategories.map((c) => (
            <button key={c} onClick={() => { setCatFilter(c); setSelected(""); }}
              className={CAT_BTN(catFilter === c)}>
              {c}
            </button>
          ))}
        </div>
      )}

      {/* Search + select + Add */}
      <div className="flex gap-2 mb-3">
        <input
          type="text"
          value={search}
          onChange={(e) => { setSearch(e.target.value); setSelected(""); }}
          placeholder={`Search ${section.toLowerCase()}…`}
          className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm w-44"
        />
        <select
          value={selected}
          onChange={(e) => setSelected(e.target.value)}
          className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm flex-1 text-cyber-text"
        >
          <option value="">Select {section === "Weapons" ? "a weapon" : section === "Armor" ? "armor" : "a vehicle"}…</option>
          {section === "Weapons"
            ? availableWeapons.map((w) => (
                <option key={w.id} value={w.name}>
                  {w.name} ({w.category}, {w.damage}, {w.mode})
                </option>
              ))
            : section === "Armor"
            ? availableArmor.map((a) => (
                <option key={a.id} value={a.name}>
                  {a.name} (Armor {a.armor_value || "—"})
                </option>
              ))
            : availableVehicles.map((v) => (
                <option key={v.id} value={v.name}>
                  {v.name} (Body {v.body}, Pilot {v.pilot})
                </option>
              ))}
        </select>
        <button
          onClick={handleAdd}
          disabled={!quoted.quote}
          className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono transition-all"
        >
          Add
        </button>
      </div>

      <QuoteLine quoted={quoted} />

      {/* Equipped list */}
      {draft.weapons.length === 0 && draft.armor.length === 0 && draft.vehicles.length === 0 ? (
        <p className="text-cyber-text-dim text-sm font-mono">No gear equipped.</p>
      ) : (
        <div className="space-y-1">
          {draft.weapons.map((w) => (
            <div
              key={w.id}
              className="flex items-center gap-2 bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
            >
              <div className="flex-1 min-w-0">
                <span className="text-cyber-text font-medium">{w.name}</span>
                <span className="text-cyber-text-dim font-mono text-xs ml-2">{w.category}</span>
              </div>
              <span className="font-mono text-xs text-cyber-text-dim shrink-0">
                {w.damage} / {w.mode} · {w.cost.toLocaleString()}¥
              </span>
              <button
                onClick={() => removeWeapon(w.id)}
                className="text-cyber-red hover:text-cyber-red/80 transition-colors ml-1 shrink-0"
              >
                X
              </button>
            </div>
          ))}
          {draft.armor.map((a) => (
            <div
              key={a.id}
              className="flex items-center gap-2 bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
            >
              <div className="flex-1 min-w-0">
                <span className="text-cyber-text font-medium">{a.name}</span>
                <span className="text-cyber-text-dim font-mono text-xs ml-2">Armor</span>
              </div>
              <span className="font-mono text-xs text-cyber-blue shrink-0">
                {a.armor_value} · {a.cost.toLocaleString()}¥
              </span>
              <button
                onClick={() => removeArmor(a.id)}
                className="text-cyber-red hover:text-cyber-red/80 transition-colors ml-1 shrink-0"
              >
                X
              </button>
            </div>
          ))}
          {draft.vehicles.map((v) => (
            <div
              key={v.id}
              className="flex items-center gap-2 bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
            >
              <div className="flex-1 min-w-0">
                <span className="text-cyber-text font-medium">{v.name}</span>
                <span className="text-cyber-text-dim font-mono text-xs ml-2">Vehicle</span>
              </div>
              <span className="font-mono text-xs text-cyber-text-dim shrink-0">
                Bod {v.body} / Pil {v.pilot} · {v.cost.toLocaleString()}¥
              </span>
              <button
                onClick={() => removeVehicle(v.id)}
                className="text-cyber-red hover:text-cyber-red/80 transition-colors ml-1 shrink-0"
              >
                X
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
