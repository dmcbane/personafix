import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useCharacterStore } from "../../store/characterStore";
import { bought, lifePath } from "../../store/sr6Draft";
import type {
  ComputedCharacter, DraftComplexForm, LedgerEvent, OwnedItem, Sr6Pick, Sr6ResonanceList,
} from "../../store/types";
import { fmtErr } from "../../utils";
import ChoiceField from "../ChoiceField";
import { ECHO } from "../magic/owner";
import { button, change, field, RemoveButton, row, Title } from "./ui";

/** What a technomancer can learn. */
export function useResonanceList() {
  const [list, setList] = useState<Sr6ResonanceList | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<Sr6ResonanceList>("list_sr6_resonance").then(setList).catch((err) => setError(fmtErr(err)));
  }, []);
  return { list, error };
}

interface Named { name: string; choice?: string }

const label = (n: Named) => (n.choice ? `${n.name}: ${n.choice}` : n.name);

/** Picks an entry, and what it is for. */
function Learn<T extends Named>({ what, all, action, blocked, onLearn }: {
  what: string;
  all: { entry: T; pick: Sr6Pick | null }[];
  action: string;
  /** Why this can't be learned. Empty: it can. */
  blocked: (entry: T) => string;
  onLearn: (entry: T) => void;
}) {
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const found = all.find((a) => a.entry.name === name);
  const entry = found && { ...found.entry, choice: found.pick ? choice.trim() : "" };
  const reason = entry ? (found.pick && !entry.choice ? "Choose what it is for." : blocked(entry)) : "";
  return (
    <div className="flex flex-wrap items-center gap-3 mb-3 text-xs font-mono text-cyber-text-dim">
      <select aria-label={what} value={name} onChange={(e) => { setName(e.target.value); setChoice(""); }} className={field}>
        <option value="">Choose…</option>
        {all.map((a) => <option key={a.entry.name}>{a.entry.name}</option>)}
      </select>
      {found?.pick && <ChoiceField pick={found.pick} value={choice} onChange={setChoice} />}
      <button
        aria-label={`Learn ${what.toLowerCase()}`}
        disabled={!entry || reason !== ""}
        onClick={() => { if (entry) onLearn({ ...entry, id: crypto.randomUUID() }); setName(""); setChoice(""); }}
        className={button}
      >
        {action}
      </button>
      {reason && <span className="text-cyber-yellow">{reason}</span>}
    </div>
  );
}

const known = (forms: DraftComplexForm[], form: DraftComplexForm) =>
  forms.some((f) => f.name === form.name && (f.choice ?? "") === form.choice) ? "Known already." : "";

/** Complex forms of a character that is being made. */
export function DraftForms() {
  const forms = useCharacterStore((s) => s.draft?.complex_forms) ?? [];
  const budget = useCharacterStore((s) => s.budget.find((b) => b.key === "forms"));
  const draft = useCharacterStore((s) => s.draft);
  const byPriority = !!draft?.priority_selection;
  const { list, error } = useResonanceList();
  const full = !!budget && forms.length >= (budget.available ?? 0);
  // A life path gives half of what there can be; character points give what they paid for.
  const free = !draft || byPriority ? null : lifePath(draft.build) ? (budget?.available ?? 0) / 2 : bought(draft).learned;
  return (
    <div>
      <Title>Complex Forms</Title>
      <p className="text-sm text-cyber-text-dim mb-3">
        {forms.length} of {budget?.available ?? 0}: two for each point of Resonance{byPriority ? " in the priority table" : ""}.
        {free !== null && ` ${free} of them cost no karma, each other costs 5.`} More of them, echoes and sprites come in play.
      </p>
      {error && <p className="text-cyber-red text-xs font-mono mb-3">{error}</p>}
      <Learn
        what="Complex form"
        all={list?.forms ?? []}
        action="Add"
        blocked={(form) => known(forms, form) || (full ? "That is all there can be to start with." : "")}
        onLearn={(form) => change((d) => ({ ...d, complex_forms: [...d.complex_forms, form] }))}
      />
      {forms.map((f) => (
        <div key={f.id} className={`${row} mb-1`}>
          <span className="flex-1 text-cyber-text">{label(f)}</span>
          <RemoveButton
            name={label(f)}
            onClick={() => change((d) => ({ ...d, complex_forms: d.complex_forms.filter((o) => o.id !== f.id) }))}
          />
        </div>
      ))}
    </div>
  );
}

const FORM = 5;

/** What a technomancer learns in play. */
export function Submersion({ saved, applying, apply }: {
  saved: ComputedCharacter;
  applying: boolean;
  apply: (...events: LedgerEvent[]) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const { list, error } = useResonanceList();
  const r = saved.sr6?.matrix.resonance;
  if (!r) return null;
  const { complex_forms: forms, items } = saved.base;
  const left = saved.total_karma_earned - saved.total_karma_spent;
  const echoes = items.filter((i) => i.kind === ECHO);
  const again = (e: OwnedItem) => {
    const same = echoes.filter((o) => o.name === e.name && o.choice === e.choice).length;
    return same < Number(e.data.most) ? "" : "The character has it already.";
  };
  const submerge: LedgerEvent = {
    Submerged: { new_grade: saved.submersion_grade + 1, karma_cost: r.next_grade },
  };
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // Resonance
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? "▲ collapse" : "▼ expand"}</span>
      </button>
      {open && (
        <div className="mt-4 space-y-4">
          <p className="text-xs text-cyber-text-dim font-mono">
            Available: <span className="text-cyber-green">{left}</span> karma
          </p>
          {error && <p className="text-cyber-red text-xs font-mono">{error}</p>}
          <section>
            <h3 className="text-sm font-mono text-cyber-heading mb-2">Complex forms</h3>
            <Learn
              what="Complex form"
              all={list?.forms ?? []}
              action={`Learn (${FORM} karma)`}
              blocked={(form) => known(forms, form) || (left < FORM ? "Not enough karma." : "") || (applying ? "Saving…" : "")}
              onLearn={(form) => void apply({ FormChanged: { form, karma_cost: FORM } })}
            />
            <p className="text-sm text-cyber-text">{forms.map(label).join(", ")}</p>
          </section>
          <section>
            <h3 className="text-sm font-mono text-cyber-heading mb-2">Submersion: grade {saved.submersion_grade}</h3>
            <div className="flex flex-wrap items-center gap-3 mb-3 text-xs font-mono">
              <button
                aria-label="Submerge"
                disabled={applying || r.blocked !== "" || left < r.next_grade}
                onClick={() => void apply(submerge)}
                className={button}
              >
                To grade {saved.submersion_grade + 1} ({r.next_grade} karma)
              </button>
              {r.blocked && <span className="text-cyber-yellow">{r.blocked}</span>}
              <span className="text-cyber-text-dim">Resonance can go to {6 + r.grade}.</span>
            </div>
            {r.echoes_left > 0 && (
              <Learn
                what="Echo"
                all={list?.echoes ?? []}
                action="Take"
                blocked={(e) => again(e) || (applying ? "Saving…" : "")}
                onLearn={(item) => void apply({ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: 0 } })}
              />
            )}
            {echoes.map((e) => {
              const { summary } = (e.data.matrix ?? {}) as { summary?: string };
              return (
                <div key={e.id} className={`${row} mb-1`}>
                  <span className="text-cyber-text">{label(e)}</span>
                  <span className="text-xs font-mono text-cyber-text-dim">{summary}, p. {String(e.data.page)}</span>
                </div>
              );
            })}
          </section>
        </div>
      )}
    </div>
  );
}
