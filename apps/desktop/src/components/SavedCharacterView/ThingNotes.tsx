import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import type { ComputedCharacter } from "../../store/types";
import { qualityShown } from "../../store/helpers";
import { formLabel } from "../resonance/text";
import { name, t } from "../../lang";
import { fmtErr } from "../../utils";

const BUTTON = "text-xs font-mono hover:underline disabled:opacity-30";

type Thing = [id: string, called: string];

/** What the player wrote about qualities, spells, powers and complex forms. Items have theirs with
 *  them. */
export default function ThingNotes({ base }: { base: ComputedCharacter["base"] }) {
  const [open, setOpen] = useState(false);
  const [notes, setNotes] = useState<Record<string, string> | null>(null);
  const [writing, setWriting] = useState<{ id: string; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const characterId = base.id;

  const load = useCallback(
    async () => setNotes(await invoke<Record<string, string>>("get_thing_notes", { characterId })),
    [characterId],
  );
  useEffect(() => {
    if (open) load().catch((e) => setError(fmtErr(e)));
  }, [open, load]);

  const save = async () => {
    if (!writing) return;
    setBusy(true);
    setError("");
    try {
      await invoke("save_thing_note", { characterId, id: writing.id, note: writing.text.trim() });
      await load();
      setWriting(null);
    } catch (e) {
      setError(fmtErr(e));
    } finally {
      setBusy(false);
    }
  };

  const parts: [string, Thing[]][] = [
    [t("Qualities"), base.qualities.map((q) => [q.id, qualityShown(q)])],
    [t("Spells"), base.spells.map((s) => [s.id, name("spells/spells", s.name)])],
    [
      t("Adept Powers"),
      base.adept_powers.map((p) => [p.id, name("powers/powers", p.name) + (p.choice ? ` (${p.choice})` : "")]),
    ],
    [t("Complex Forms"), base.complex_forms.map((f) => [f.id, formLabel(f)])],
  ];
  const some = parts.filter(([, things]) => things.length > 0);
  if (some.length === 0) return null;

  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => setOpen((o) => !o)}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {t("Notes on Qualities and Magic")}
        <span className="text-xs text-cyber-text-dim ml-auto">{open ? t("▲ collapse") : t("▼ expand")}</span>
      </button>
      {error && <p className="text-cyber-red text-sm mt-2">{error}</p>}
      {open && notes && (
        <div className="mt-3 space-y-3">
          {some.map(([title, things]) => (
            <section key={title}>
              <h4 className="text-xs text-cyber-text-dim font-mono mb-1">{title}</h4>
              <ul className="space-y-1">
                {things.map(([id, called]) => (
                  <li key={id} className="bg-cyber-surface border border-cyber-border rounded px-3 py-1.5 text-sm">
                    <div className="flex items-center gap-2">
                      <span className="flex-1 text-cyber-text">{called}</span>
                      {writing?.id === id ? (
                        <>
                          <button onClick={save} disabled={busy} className={`${BUTTON} text-cyber-green`}>{t("Save")}</button>
                          <button onClick={() => setWriting(null)} className={`${BUTTON} text-cyber-text-dim`}>{t("Cancel")}</button>
                        </>
                      ) : (
                        <button
                          aria-label={t("Write about {name}", { name: called })}
                          disabled={writing !== null}
                          onClick={() => setWriting({ id, text: notes[id] ?? "" })}
                          className={`${BUTTON} text-cyber-text-dim`}
                        >
                          {t("Notes")}
                        </button>
                      )}
                    </div>
                    {writing?.id === id ? (
                      <textarea
                        autoFocus
                        rows={3}
                        aria-label={t("Notes on {name}", { name: called })}
                        placeholder={t("Notes")}
                        value={writing.text}
                        onChange={(e) => setWriting({ id, text: e.target.value })}
                        className="w-full mt-1 bg-cyber-card border border-cyber-border rounded px-2 py-1 text-sm text-cyber-text focus:border-cyber-green outline-none resize-y"
                      />
                    ) : (
                      notes[id] && <p className="text-xs text-cyber-text-dim whitespace-pre-wrap break-words mt-1">{notes[id]}</p>
                    )}
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      )}
    </div>
  );
}
