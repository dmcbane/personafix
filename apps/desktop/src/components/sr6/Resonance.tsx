import { About } from "../BookText";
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
import { anything, name as named, rich, said, sorted, t } from "../../lang";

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

const KINDS = ["complexforms/complexforms", ECHO];
const shownName = (n: Named) => named(KINDS, n.name);
const label = (n: Named) => (n.choice ? `${shownName(n)}: ${anything(n.choice)}` : shownName(n));

/** Picks an entry, and what it is for. */
function Learn<T extends Named>({ what, label: spoken, all, action, blocked, onLearn }: {
  /** What is learned, and what the button says to those who can't see it. */
  what: string;
  label: string;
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
  const reason = entry ? (found.pick && !entry.choice ? t("Choose what it is for.") : blocked(entry)) : "";
  return (
    <div className="flex flex-wrap items-center gap-3 mb-3 text-xs font-mono text-cyber-text-dim">
      <select aria-label={what} value={name} onChange={(e) => { setName(e.target.value); setChoice(""); }} className={field}>
        <option value="">{t("Choose…")}</option>
        {sorted(all, (a) => shownName(a.entry)).map((a) => (
          <option key={a.entry.name} value={a.entry.name}>{shownName(a.entry)}</option>
        ))}
      </select>
      {found && <About of={{ kinds: KINDS, name: found.entry.name }} />}
      {found?.pick && <ChoiceField pick={found.pick} value={choice} onChange={setChoice} />}
      <button
        aria-label={spoken}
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
  forms.some((f) => f.name === form.name && (f.choice ?? "") === form.choice) ? t("Known already.") : "";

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
  const counts = { used: forms.length, most: budget?.available ?? 0 };
  return (
    <div>
      <Title>{t("Complex Forms")}</Title>
      <p className="text-sm text-cyber-text-dim mb-3">
        {byPriority
          ? t("{used} of {most}: two for each point of Resonance in the priority table.", counts)
          : t("{used} of {most}: two for each point of Resonance.", counts)}
        {free !== null && ` ${t("{free} of them cost no karma, each other costs {cost}.", { free, cost: FORM })}`}
        {" "}{t("More of them, echoes and sprites come in play.")}
      </p>
      {error && <p className="text-cyber-red text-xs font-mono mb-3">{error}</p>}
      <Learn
        what={t("Complex form")}
        label={t("Learn complex form")}
        all={list?.forms ?? []}
        action={t("Add")}
        blocked={(form) => known(forms, form) || (full ? t("That is all there can be to start with.") : "")}
        onLearn={(form) => change((d) => ({ ...d, complex_forms: [...d.complex_forms, form] }))}
      />
      {forms.map((f) => (
        <div key={f.id} className={`${row} mb-1`}>
          <span className="flex-1 text-cyber-text">{label(f)}<About of={{ kinds: KINDS, name: f.name }} /></span>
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
    return same < Number(e.data.most) ? "" : t("The character has it already.");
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
        // {t("Resonance")}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {open && (
        <div className="mt-4 space-y-4">
          <p className="text-xs text-cyber-text-dim font-mono">
            {rich("Available: {karma} karma", { karma: <span className="text-cyber-green">{left}</span> })}
          </p>
          {error && <p className="text-cyber-red text-xs font-mono">{error}</p>}
          <section>
            <h3 className="text-sm font-mono text-cyber-heading mb-2">{t("Complex forms")}</h3>
            <Learn
              what={t("Complex form")}
        label={t("Learn complex form")}
              all={list?.forms ?? []}
              action={t("Learn ({cost} karma)", { cost: FORM })}
              blocked={(form) => known(forms, form) || (left < FORM ? t("Not enough karma.") : "") || (applying ? t("Saving…") : "")}
              onLearn={(form) => void apply({ FormChanged: { form, karma_cost: FORM } })}
            />
            <p className="text-sm text-cyber-text">{forms.map(label).join(", ")}</p>
          </section>
          <section>
            <h3 className="text-sm font-mono text-cyber-heading mb-2">{t("Submersion: grade {grade}", { grade: saved.submersion_grade })}</h3>
            <div className="flex flex-wrap items-center gap-3 mb-3 text-xs font-mono">
              <button
                aria-label={t("Submerge")}
                disabled={applying || r.blocked.english !== "" || left < r.next_grade}
                onClick={() => void apply(submerge)}
                className={button}
              >
                {t("To grade {grade} ({cost} karma)", { grade: saved.submersion_grade + 1, cost: r.next_grade })}
              </button>
              {r.blocked.english && <span className="text-cyber-yellow">{said(r.blocked)}</span>}
              <span className="text-cyber-text-dim">{t("Resonance can go to {most}.", { most: 6 + r.grade })}</span>
            </div>
            {r.echoes_left > 0 && (
              <Learn
                what={t("Echo")}
                label={t("Learn echo")}
                all={list?.echoes ?? []}
                action={t("Take")}
                blocked={(e) => again(e) || (applying ? t("Saving…") : "")}
                onLearn={(item) => void apply({ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: 0 } })}
              />
            )}
            {echoes.map((e) => {
              const { summary } = (e.data.matrix ?? {}) as { summary?: string };
              return (
                <div key={e.id} className={`${row} mb-1`}>
                  <span className="text-cyber-text">{label(e)}<About of={{ kinds: KINDS, name: e.name }} /></span>
                  <span className="text-xs font-mono text-cyber-text-dim">{summary}, {t("p. {page}", { page: String(e.data.page) })}</span>
                </div>
              );
            })}
          </section>
        </div>
      )}
    </div>
  );
}
