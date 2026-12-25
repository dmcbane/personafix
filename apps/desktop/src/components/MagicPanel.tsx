import { useState } from "react";
import { useCharacterStore, isPointBuy, type DraftComplexForm } from "../store/characterStore";
import { useGameDataStore } from "../store/gameDataStore";
import DraftMagic from "./magic/DraftMagic";
import { Stepper } from "./magic/parts";

export default function MagicPanel() {
  const draft = useCharacterStore((s) => s.draft);
  const addComplexForm = useCharacterStore((s) => s.addComplexForm);
  const removeComplexForm = useCharacterStore((s) => s.removeComplexForm);
  const setFormRating = useCharacterStore((s) => s.setFormRating);
  const gameComplexForms = useGameDataStore((s) => s.complexForms);

  const [formSearch, setFormSearch] = useState("");
  const [selectedForm, setSelectedForm] = useState("");

  if (!draft) return null;

  const tradition = draft.magic_tradition;
  const showComplexForms = tradition === "Technomancer";

  const resonanceRating = draft.attributes.resonance ?? 0;
  const formCap = draft.edition === "SR4" ? draft.attributes.logic * 2 : resonanceRating;
  const equippedFormIds = new Set(draft.complex_forms.map((f) => f.id));
  const availableForms = gameComplexForms.filter((f) => {
    if (equippedFormIds.has(f.id)) return false;
    if (formSearch && !f.name.toLowerCase().includes(formSearch.toLowerCase())) return false;
    return true;
  });

  const handleAddForm = () => {
    const gf = availableForms.find((f) => f.name === selectedForm);
    if (!gf) return;
    const form: DraftComplexForm = {
      id: gf.id,
      name: gf.name,
      target: gf.target,
      duration: gf.duration,
      fading: gf.fading,
      source: gf.source,
      page: gf.page,
      rating: draft.edition === "SR4" ? 1 : 0,
      category: gf.category,
    };
    addComplexForm(form);
    setSelectedForm("");
  };

  // SR5 with no tradition: show guidance
  if (draft.edition === "SR5" && !tradition) {
    return (
      <div>
        <h2 className="text-xl font-semibold mb-4 text-cyber-heading">// Magic</h2>
        <div className="text-cyber-yellow text-sm font-mono bg-cyber-yellow-dim/20 border border-cyber-yellow/30 rounded px-3 py-2">
          {isPointBuy(draft)
            ? "Take the Magician, Adept, Mystic Adept or Technomancer quality to unlock Magic options."
            : "Choose an awakened tradition in the Priority tab to unlock Magic options."}
        </div>
      </div>
    );
  }

  return (
    <div>
      <h2 className="text-xl font-semibold mb-4 text-cyber-heading">
        // Magic
        {tradition && (
          <span className="ml-2 text-sm text-cyber-blue font-mono">
            [{tradition}]
          </span>
        )}
      </h2>

      {/* Warning if not awakened (SR4 only) */}
      {draft.edition === "SR4" && !tradition && (
        <div className="text-cyber-yellow text-sm font-mono mb-4 bg-cyber-yellow-dim/20 border border-cyber-yellow/30 rounded px-3 py-2">
          Take the Magician, Adept, Mystic Adept or Technomancer quality to use magic or resonance
        </div>
      )}

      {tradition && !showComplexForms && <DraftMagic />}

      {/* Complex forms section */}
      {showComplexForms && (
        <div className="mb-6">
          <div className="flex items-center gap-4 mb-3">
            <p className="text-cyber-blue font-mono text-sm font-semibold">Complex Forms</p>
            <span className={`text-xs font-mono ${draft.complex_forms.length > formCap && formCap > 0 ? "text-cyber-red" : "text-cyber-text-dim"}`}>
              {draft.complex_forms.length}
              {formCap > 0 && `/${formCap} (${draft.edition === "SR4" ? "Logic × 2" : "Resonance"})`}
              {draft.complex_forms.length > formCap && formCap > 0 && (
                <span className="text-cyber-red ml-1">over cap</span>
              )}
            </span>
          </div>

          {/* Search + select + Add */}
          <div className="flex gap-2 mb-4">
            <input
              type="text"
              value={formSearch}
              onChange={(e) => { setFormSearch(e.target.value); setSelectedForm(""); }}
              placeholder="Search forms…"
              className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm w-40"
            />
            <select
              value={selectedForm}
              onChange={(e) => setSelectedForm(e.target.value)}
              className="bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-sm flex-1 text-cyber-text"
            >
              <option value="">Select a complex form…</option>
              {availableForms.map((f) => (
                <option key={f.id} value={f.name}>
                  {f.name} ({f.category || [f.target, f.duration, f.fading].join(", ")})
                </option>
              ))}
            </select>
            <button
              onClick={handleAddForm}
              disabled={!selectedForm}
              className="px-4 py-1.5 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm disabled:opacity-50 text-cyber-green font-mono transition-all"
            >
              Add
            </button>
          </div>

          {/* Equipped complex forms list */}
          {draft.complex_forms.length === 0 ? (
            <p className="text-cyber-text-dim text-sm font-mono">No complex forms learned.</p>
          ) : (
            <div className="space-y-1">
              {draft.complex_forms.map((f) => (
                <div
                  key={f.id}
                  className="flex items-center gap-2 bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
                >
                  <div className="flex-1 min-w-0">
                    <span className="text-cyber-text font-medium">{f.name}</span>
                    <span className="text-cyber-text-dim font-mono text-xs ml-2">
                      {f.category || [f.target, f.duration].filter(Boolean).join(" · ")}
                    </span>
                  </div>
                  {f.rating > 0 ? (
                    <Stepper
                      name={f.name}
                      value={f.rating}
                      min={1}
                      max={Math.min(
                        resonanceRating,
                        gameComplexForms.find((g) => g.id === f.id)?.max_rating ?? resonanceRating,
                      )}
                      onChange={(r) => setFormRating(f.id, r)}
                    />
                  ) : (
                    <span className="font-mono text-xs text-cyber-blue shrink-0">{f.fading}</span>
                  )}
                  <button
                    onClick={() => removeComplexForm(f.id)}
                    className="text-cyber-red hover:text-cyber-red/80 transition-colors ml-1 shrink-0"
                  >
                    X
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
