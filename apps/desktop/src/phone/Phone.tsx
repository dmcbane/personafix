import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { fmtErr } from "../utils";
import { metatypeLabel, useCharacterStore, type Edition } from "../store/characterStore";
import { FONT_SIZE_PX, useSettingsStore } from "../store/settingsStore";
import { LANGUAGES, t, useLanguage } from "../lang";
import Character from "./Character";

interface Campaign { id: string; name: string; edition: Edition }
interface Known { path: string; name: string }

const button = "w-full min-h-12 px-4 py-3 text-left border border-cyber-border rounded-lg bg-cyber-card text-cyber-text disabled:opacity-50";

/** The companion for players: their characters, to read at the table. */
export default function Phone() {
  const { characters, savedCharacter, listCharacters, loadCharacter, reset } = useCharacterStore();
  const { theme, font, fontSize, language, setLanguage } = useSettingsStore();
  const [known, setKnown] = useState<Known[]>([]);
  const [campaign, setCampaign] = useState<Campaign | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useLanguage(language, campaign?.edition ?? "SR5", false);

  useEffect(() => {
    const html = document.documentElement;
    html.setAttribute("data-theme", theme);
    if (font === "mono") html.removeAttribute("data-font");
    else html.setAttribute("data-font", font);
    html.style.fontSize = FONT_SIZE_PX[fontSize];
  }, [theme, font, fontSize]);

  /** One thing at a time, and nothing goes wrong silently. */
  const run = useCallback(async (what: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await what();
    } catch (err) {
      setError(fmtErr(err));
    } finally {
      setBusy(false);
    }
  }, []);

  const list = useCallback(async () => setKnown(await invoke<Known[]>("get_recent_campaigns")), []);
  useEffect(() => void run(list), [run, list]);

  const enter = async (path: string) => {
    const opened = await invoke<Campaign>("open_campaign", { path });
    await listCharacters(opened.id);
    setCampaign(opened);
    history.pushState(null, "");
  };
  const bring = () =>
    run(async () => {
      // Phones don't know the kind of file, so all of them are offered.
      const file = await open({ multiple: false });
      if (file) await enter(await invoke<string>("take_in_campaign", { file }));
    });
  const read = async (id: string) => {
    await loadCharacter(id);
    history.pushState(null, "");
  };

  // The phone's own way of going back does the same as the button.
  useEffect(() => {
    const back = () => {
      setError(null);
      if (savedCharacter) return reset();
      setCampaign(null);
      void run(list);
    };
    window.addEventListener("popstate", back);
    return () => window.removeEventListener("popstate", back);
  }, [savedCharacter, reset, run, list]);

  return (
    <div className="min-h-screen mx-auto max-w-2xl px-4 pt-[max(1rem,env(safe-area-inset-top))] pb-[max(1rem,env(safe-area-inset-bottom))]" data-testid="phone">
      {campaign && (
        <button onClick={() => history.back()} className="min-h-12 pr-4 text-cyber-green font-mono">← {savedCharacter ? campaign.name : t("Campaigns")}</button>
      )}
      {error && <p role="alert" className="my-3 text-cyber-red text-sm break-words">{error}</p>}
      {savedCharacter ? (
        <Character saved={savedCharacter} />
      ) : (
        <>
          <h1 className="text-2xl font-bold text-cyber-heading mb-4 break-words">{campaign ? campaign.name : "personafix"}</h1>
          <div className="space-y-3">
            {campaign
              ? characters.map((c) => (
                <button key={c.id} disabled={busy} className={button} onClick={() => run(() => read(c.id))}>
                  <span className="block text-cyber-heading font-semibold break-words">{c.name}</span>
                  <span className="text-sm text-cyber-text-dim">{metatypeLabel(c.metatype, c.metavariant)}</span>
                </button>
              ))
              : known.map((k) => (
                <button key={k.path} disabled={busy} className={button} onClick={() => run(() => enter(k.path))}>{k.name}</button>
              ))}
            {campaign && characters.length === 0 && <p className="text-cyber-text-dim">{t("There are no characters in this campaign.")}</p>}
          </div>
          {!campaign && (
            <>
              <button disabled={busy} onClick={bring} className="mt-6 w-full min-h-12 px-4 py-3 rounded-lg border border-cyber-green text-cyber-green disabled:opacity-50">
                {t("Open a campaign file")}
              </button>
              <p className="mt-2 text-sm text-cyber-text-dim">{t("Send yourself the .srx file of a campaign from your computer. The app works on a copy of its own.")}</p>
              <label className="mt-6 flex items-center gap-3 text-sm text-cyber-text-dim">
                {t("Language")}
                <select value={language} onChange={(e) => setLanguage(e.target.value)} className="min-h-12 flex-1 bg-cyber-surface border border-cyber-border rounded px-3 text-cyber-text">
                  {LANGUAGES.map((l) => <option key={l.code} value={l.code}>{l.name}</option>)}
                </select>
              </label>
            </>
          )}
        </>
      )}
    </div>
  );
}
