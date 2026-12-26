import type { Dispatch, SetStateAction } from "react";
import { type ComputedCharacter } from "../../store/characterStore";
import { t } from "../../lang";

export default function NotesSection({
  base,
  showNotes,
  setShowNotes,
  notesText,
  setNotesText,
  notesSaving,
  setNotesSaving,
  updateNotes,
  characterId,
}: {
  base: ComputedCharacter["base"];
  showNotes: boolean;
  setShowNotes: Dispatch<SetStateAction<boolean>>;
  notesText: string | null;
  setNotesText: Dispatch<SetStateAction<string | null>>;
  notesSaving: boolean;
  setNotesSaving: Dispatch<SetStateAction<boolean>>;
  updateNotes: (characterId: string, notes: string) => Promise<void>;
  characterId: string;
}) {
  return (
    <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 mb-4">
      <button
        onClick={() => {
          if (!showNotes && notesText === null) setNotesText(base.notes ?? "");
          setShowNotes((s) => !s);
        }}
        className="text-lg font-semibold text-cyber-heading font-mono flex items-center gap-2 w-full text-left"
      >
        // {t("Character Notes")}
        <span className="text-xs text-cyber-text-dim ml-auto">{showNotes ? t("▲ collapse") : t("▼ expand")}</span>
      </button>

      {showNotes && (
        <div className="mt-3">
          <textarea
            value={notesText ?? ""}
            onChange={(e) => setNotesText(e.target.value)}
            placeholder={t("Backstory, run log, contacts encountered…")}
            rows={8}
            className="w-full bg-cyber-surface border border-cyber-border rounded px-3 py-2 text-sm text-cyber-text placeholder-cyber-text-dim focus:border-cyber-green outline-none resize-y font-mono"
          />
          <div className="flex items-center gap-3 mt-2">
            <button
              onClick={async () => {
                setNotesSaving(true);
                try { await updateNotes(characterId, notesText ?? ""); }
                finally { setNotesSaving(false); }
              }}
              disabled={notesSaving}
              className="px-3 py-1.5 rounded bg-cyber-green/10 border border-cyber-green text-cyber-green text-sm hover:bg-cyber-green/20 disabled:opacity-40 transition-colors"
            >
              {notesSaving ? t("Saving…") : t("Save Notes")}
            </button>
            <span className="text-xs text-cyber-text-dim">{t("Auto-saved on blur is not enabled — click Save.")}</span>
          </div>
        </div>
      )}
    </div>
  );
}
