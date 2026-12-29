import { Fragment, useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { fmtErr } from "./utils";
import {
  useCharacterStore,
  type Edition,
  metatypeLabel,
  type MetatypeOption,
  type BuildPreset,
} from "./store/characterStore";
import { dataChanged, useGameDataStore } from "./store/gameDataStore";
import { useSettingsStore, FONT_SIZE_PX } from "./store/settingsStore";
import { About } from "./components/BookText";
import BuilderShell from "./components/BuilderShell";
import SavedCharacterView from "./components/SavedCharacterView";
import ImportSettings, { type NamedSettings } from "./components/house/ImportSettings";
import PlayView from "./components/PlayView";
import { button } from "./components/sr6/ui";
import SettingsPanel from "./components/SettingsPanel";
import DataEditor from "./components/editor/DataEditor";
import NewCritter from "./components/NewCritter";
import FightView from "./components/fight/FightView";
import SheetView from "./components/sheets/SheetView";
import PluginManager from "./components/plugins/PluginManager";
import DeleteCharacter from "./components/hub/DeleteCharacter";
import HubsView from "./components/hub/HubsView";
import { useHubStore, type Sent } from "./store/hubs";
import MakePackage from "./components/package/MakePackage";
import OpenPackage from "./components/package/OpenPackage";
import { KIND, methodShown, type Contents } from "./components/package/parts";
import HouseRulesPicker from "./components/house/HouseRulesPicker";
import { BOOK_RULES, keyOf, NO_START, same, type Start } from "./store/houseRules";
import type { CharacterSummary, HouseRules } from "./store/types";
import { name, said, t, tn, useLanguage, type Said } from "./lang";

interface Campaign {
  id: string;
  name: string;
  edition: Edition;
}

interface RecentCampaign {
  path: string;
  name: string;
  last_opened: string;
}

const EDITIONS: Edition[] = ["SR4", "SR5", "SR6"];

/** Those that the players know, if there are any: they aren't printed together with the others. */
function firstOnPaper(all: CharacterSummary[]) {
  const known = all.filter((c) => !c.gm_only);
  return (known.length > 0 ? known : all).slice(0, 10).map((c) => c.id);
}

function App() {
  const draft = useCharacterStore((s) => s.draft);
  const savedCharacter = useCharacterStore((s) => s.savedCharacter);
  const characters = useCharacterStore((s) => s.characters);
  const startNewCharacter = useCharacterStore((s) => s.startNewCharacter);
  const listCharacters = useCharacterStore((s) => s.listCharacters);
  const loadCharacter = useCharacterStore((s) => s.loadCharacter);

  const gameDataLoaded = useGameDataStore((s) => s.loaded);
  const gameDataFile = useGameDataStore((s) => s.file);
  const gameDataMissing = useGameDataStore((s) => s.missing);
  const gameDataLoading = useGameDataStore((s) => s.loading);
  const gameDataError = useGameDataStore((s) => s.error);
  const gameLoadMessage = useGameDataStore((s) => s.loadMessage);
  const loadGameData = useGameDataStore((s) => s.loadGameData);
  const follow = useGameDataStore((s) => s.follow);

  const { theme, font, fontSize, language } = useSettingsStore();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [playMode, setPlayMode] = useState(false);
  const [editing, setEditing] = useState(false);
  const [sheets, setSheets] = useState(false);
  const [fighting, setFighting] = useState(false);
  const [plugins, setPlugins] = useState(false);
  const [hubsOpen, setHubsOpen] = useState(false);
  const [deleting, setDeleting] = useState<CharacterSummary | null>(null);
  const { hubs, error: hubError, load: loadHubs } = useHubStore();

  /** A Chummer file whose settings are asked for. */
  const [importing, setImporting] = useState<{ path: string; named: NamedSettings } | null>(null);
  /** What wasn't taken over from them. */
  const [told, setTold] = useState<Said | null>(null);
  const [campaign, setCampaign] = useState<Campaign | null>(null);
  const [packing, setPacking] = useState(false);
  /** Where the last player package was saved. */
  const [packed, setPacked] = useState("");
  /** What a game master has sent, before it is opened. */
  const [sent, setSent] = useState<{ path: string; contents: Contents } | null>(null);
  /** Where a character still is that was just marked. */
  const [stillShared, setStillShared] = useState("");
  const [recents, setRecents] = useState<RecentCampaign[]>([]);
  const [recentErrors, setRecentErrors] = useState<Record<string, string>>({});
  const [campaignsDir, setCampaignsDir] = useState<string | null>(null);
  const [campaignName, setCampaignName] = useState("My Campaign");
  const [charName, setCharName] = useState("Street Samurai");
  const [edition, setEdition] = useState<Edition>("SR4");
  const [metatypes, setMetatypes] = useState<MetatypeOption[]>([]);
  const [metatypeIndex, setMetatypeIndex] = useState(0);
  const [presets, setPresets] = useState<BuildPreset[]>([]);
  /** The name of the build method. null: the first one there is. */
  const [method, setMethod] = useState<string | null>(null);
  const [start, setStart] = useState<Start>(NO_START);
  /** For new characters. null: what the build method says. */
  const [house, setHouse] = useState<HouseRules | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** What the player types, or what didn't load. Empty: the app looks for the file itself. */
  const [gameDataPath, setGameDataPath] = useState("");

  // Apply theme, font, and font-size to the html element on every change.
  useEffect(() => {
    const html = document.documentElement;
    html.setAttribute("data-theme", theme);
    if (font === "mono") {
      html.removeAttribute("data-font");
    } else {
      html.setAttribute("data-font", font);
    }
    html.style.fontSize = FONT_SIZE_PX[fontSize];
  }, [theme, font, fontSize]);

  // Offer the metatypes of the current edition; the list grows once game data is loaded.
  const activeEdition = campaign?.edition ?? edition;
  const namesError = useLanguage(language, activeEdition, gameDataFile);
  const inUse = (savedCharacter?.base.build ?? draft?.build)?.house;
  const own = savedCharacter || draft ? (inUse ?? BOOK_RULES) : house;
  const ownKey = own && keyOf(own);
  // The build methods there are, with the rules of a table's own if it has any.
  useEffect(() => {
    let current = true;
    setPresets([]);
    const load = async () => {
      if (own) await follow(savedCharacter?.base.edition ?? activeEdition, own);
      if (!current) return;
      const options = await invoke<BuildPreset[]>("list_build_presets", { edition: activeEdition, house: own });
      if (!current) return;
      setPresets(options);
    };
    load().catch((err) => {
      if (!current) return;
      setPresets([]);
      setError(fmtErr(err));
    });
    return () => {
      current = false;
    };
  }, [activeEdition, gameDataFile, ownKey, editing]);
  // And what they leave in the lists.
  const chosen = presets.findIndex((p) => p.settings.name === method);
  const presetIndex = Math.max(0, chosen);
  const preset = presets[presetIndex];
  const rules = own ?? preset?.settings.house ?? BOOK_RULES;
  const rulesKey = keyOf(rules);
  useEffect(() => {
    let current = true;
    setMetatypes([]);
    if (!own && !preset) return;
    const load = async () => {
      await follow(savedCharacter?.base.edition ?? activeEdition, rules);
      if (!current) return;
      const options = await invoke<MetatypeOption[]>("list_metatypes", { edition: activeEdition });
      if (!current) return;
      setMetatypes(options);
      setMetatypeIndex(0);
    };
    load().catch((err) => {
      if (!current) return;
      setMetatypes([]);
      setError(fmtErr(err));
    });
    return () => {
      current = false;
    };
  }, [activeEdition, gameDataFile, rulesKey, editing, !own && !preset]);

  // Load recent campaigns and campaigns directory on mount.
  useEffect(() => {
    void loadHubs();
    invoke<RecentCampaign[]>("get_recent_campaigns").then(setRecents).catch((err) => setError(fmtErr(err)));
    invoke<string>("get_campaigns_dir").then(setCampaignsDir).catch((err) => setError(fmtErr(err)));
  }, []);

  // Auto-load game data on mount, whenever the edition selector changes, and for each campaign its own.
  const campaignId = campaign?.id ?? null;
  useEffect(() => {
    setGameDataPath("");
    void loadGameData(null, campaignId, edition, rules);
  }, [edition, campaignId]);

  // Refresh character list whenever we return to the campaign screen.
  useEffect(() => {
    if (campaign && !draft && !savedCharacter) {
      setPlayMode(false);
      listCharacters(campaign.id).catch((err) => setError(fmtErr(err)));
    }
  }, [campaign, draft, savedCharacter]);

  // All hooks must be above this line — React requires consistent hook order.

  if (playMode && savedCharacter) {
    return <PlayView campaignId={campaign?.id} onBack={() => setPlayMode(false)} />;
  }

  if (savedCharacter) {
    return (
      <>
        <SavedCharacterView onPlayMode={() => setPlayMode(true)} />
        {settingsOpen && <SettingsPanel onClose={() => setSettingsOpen(false)} />}
      </>
    );
  }

  if (draft && campaign) {
    return (
      <>
        <BuilderShell campaignId={campaign.id} onSettingsOpen={() => setSettingsOpen(true)} />
        {settingsOpen && <SettingsPanel onClose={() => setSettingsOpen(false)} />}
      </>
    );
  }

  if (editing) {
    const back = () => {
      dataChanged();
      setEditing(false);
    };
    return <DataEditor edition={activeEdition} onBack={back} />;
  }

  if (sheets && campaign) {
    return <SheetView people={characters} first={firstOnPaper(characters)} onBack={() => setSheets(false)} />;
  }

  if (fighting && campaign) {
    const open = (id: string) => {
      setFighting(false);
      loadCharacter(id).then(() => setError(null), (err) => setError(fmtErr(err)));
    };
    return <FightView campaign={{ ...campaign, edition: activeEdition }} house={rules} people={characters} onOpen={open} onBack={() => setFighting(false)} />;
  }

  if (hubsOpen) return <HubsView onBack={() => setHubsOpen(false)} />;
  const toDelete = hubs?.reduce((n, hub) => n + hub.pending, 0) ?? 0;

  if (plugins && campaign) {
    return <PluginManager campaign={campaign.name} edition={campaign.edition} onBack={() => setPlugins(false)} />;
  }

  /** The backend has opened it already. */
  const enter = async (opened: Campaign) => {
    const start = await invoke<Start>("campaign_start");
    setCampaign(opened);
    setPacked("");
    setStillShared("");
    setEdition(opened.edition);
    setHouse(start.house);
    setMethod(start.method);
    setStart(start);
    await listCharacters(opened.id);
    invoke<RecentCampaign[]>("get_recent_campaigns").then(setRecents).catch((err) => setError(fmtErr(err)));
  };

  const handleOpenCampaign = async () => {
    try {
      const selected = await open({
        title: t("Open Campaign"),
        filters: [{ name: t("Campaign File"), extensions: ["srx"] }],
        multiple: false,
        directory: false,
        ...(campaignsDir ? { defaultPath: campaignsDir } : {}),
      });
      if (!selected) return;
      const result = await invoke<Campaign>("open_campaign", { path: selected });
      await enter(result);
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleOpenPackage = async () => {
    try {
      const path = await open({
        title: t("Open a player package"),
        filters: [{ name: t("Player package"), extensions: [KIND] }],
        multiple: false,
        directory: false,
      });
      if (!path) return;
      setSent({ path, contents: await invoke<Contents>("look_at_player_package", { path }) });
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleOpenRecent = async (path: string) => {
    try {
      setRecentErrors((prev) => { const n = { ...prev }; delete n[path]; return n; });
      const result = await invoke<Campaign>("open_campaign", { path });
      await enter(result);
      setError(null);
    } catch (err) {
      setRecentErrors((prev) => ({ ...prev, [path]: fmtErr(err) }));
    }
  };

  const handleImportCharacter = async () => {
    if (!campaign) return;
    try {
      const selected = await open({
        title: t("Import Character JSON"),
        filters: [{ name: t("JSON File"), extensions: ["json"] }],
        multiple: false,
        directory: false,
      });
      if (!selected) return;
      await invoke<string>("import_character_json", {
        campaignId: campaign.id,
        filePath: selected,
      });
      await listCharacters(campaign.id);
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleImportChummer = async () => {
    if (!campaign) return;
    try {
      const selected = await open({
        title: t("Import Chummer Character"),
        filters: [{ name: t("Chummer File"), extensions: ["chum5", "chum"] }],
        multiple: false,
        directory: false,
      });
      if (!selected) return;
      const named = await invoke<NamedSettings>("chummer_settings", { chumPath: selected });
      if (named.known || !named.name) await importChummer(selected, null);
      else setImporting({ path: selected, named });
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const importChummer = async (chumPath: string, settings: string | null) => {
    if (!campaign) return;
    const { told } = await invoke<{ told: Said | null }>("import_chummer_character", {
      campaignId: campaign.id,
      chumPath,
      settings,
    });
    await listCharacters(campaign.id);
    setImporting(null);
    setTold(told);
  };

  const handleCreateCampaign = async () => {
    try {
      const result = await invoke<Campaign>("create_campaign", {
        name: campaignName,
        edition,
      });
      await enter(result);
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleLoadGameData = async () => {
    if (await loadGameData(gameDataPath || null, campaignId, activeEdition, rules)) setGameDataPath("");
  };

  const handleBrowseGameData = async () => {
    try {
      const selected = await open({
        title: t("Select game_data.db"),
        filters: [
          { name: t("SQLite Database"), extensions: ["db", "sqlite", "srx"] },
          { name: t("All Files"), extensions: ["*"] },
        ],
        multiple: false,
        directory: false,
      });
      if (selected) {
        const done = await loadGameData(selected, campaignId, activeEdition, rules);
        // One that doesn't load is only kept to try it again where there is nothing else.
        setGameDataPath(done || gameDataLoaded ? "" : selected);
      }
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleStartBuilder = async () => {
    const characterEdition = activeEdition;
    const chosen = metatypes[metatypeIndex];
    if (!chosen || !preset) {
      setError(t("Choose a metatype and a build method first"));
      return;
    }
    try {
      // Without it the panels use the built-in data, and the home screen says why.
      if (gameDataLoaded) await follow(characterEdition, rules);
      else await loadGameData(null, campaignId, characterEdition, rules);
      await startNewCharacter(characterEdition, chosen.limits, { ...preset.settings, house: rules }, charName);
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleGameMasterOnly = async (characterId: string, only: boolean) => {
    if (!campaign) return;
    try {
      setStillShared("");
      await invoke("set_game_master_only", { characterId, only });
      const before = new Set(characters.filter((c) => c.gm_only).map((c) => c.id));
      await listCharacters(campaign.id);
      // Its spirits and pets are marked with it.
      const marked = only ? useCharacterStore.getState().characters.filter((c) => c.gm_only && !before.has(c.id)) : [];
      const shared: string[] = [];
      for (const one of marked) {
        const { own, elsewhere } = await invoke<{ own: Sent[]; elsewhere: Sent[] }>("hub_to_go", { characterId: one.id });
        const there = [...new Set([...own, ...elsewhere].map((c) => c.hub_name))];
        if (there.length > 0) shared.push(t("A copy of {name} is still on {hubs}, where others may read it. Open the character to delete it there.", { name: one.name, hubs: there.join(", ") }));
      }
      setStillShared(shared.join(" "));
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  const handleLoadCharacter = async (id: string) => {
    try {
      await loadCharacter(id);
      setError(null);
    } catch (err) {
      setError(fmtErr(err));
    }
  };

  return (
    <>
      <div className="min-h-screen flex items-center justify-center p-8">
        {/* Settings button — top-right corner */}
        <button
          onClick={() => setSettingsOpen(true)}
          className="fixed top-4 right-4 z-40 p-2 rounded bg-cyber-card border border-cyber-border text-cyber-text-dim hover:text-cyber-text hover:border-cyber-border-bright transition-colors"
          aria-label={t("Open settings")}
          title={t("Settings")}
        >
          ⚙
        </button>
        <button
          onClick={() => setEditing(true)}
          className="fixed top-4 right-16 z-40 p-2 rounded bg-cyber-card border border-cyber-border text-cyber-text-dim hover:text-cyber-text hover:border-cyber-border-bright transition-colors text-sm"
        >
          {t("Look up and edit data")}
        </button>

        <div className="w-full max-w-md space-y-6">
          <div className="text-center">
            <img
              src="/icon.png"
              alt="personafix"
              className="w-24 h-24 mx-auto mb-4 rounded-2xl shadow-glow"
            />
            <h1 className="text-4xl font-bold mb-2 text-cyber-heading">
              personafix
            </h1>
            <p className="text-cyber-text-dim">{t("Shadowrun Character Manager")}</p>
          </div>

          {!campaign ? (
            <div className="space-y-4">
              <div className="bg-cyber-card border border-cyber-border rounded-lg p-6 space-y-4">
                <h2 className="text-lg font-semibold text-cyber-heading">
                  {t("New Campaign")}
                </h2>
                <input
                  type="text"
                  value={campaignName}
                  onChange={(e) => setCampaignName(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && handleCreateCampaign()}
                  placeholder={t("Campaign name")}
                  className="w-full bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
                />
                <div>
                  <label className="text-xs text-cyber-text-dim block mb-1 font-mono">
                    {t("Edition")}
                  </label>
                  <div className="flex gap-2">
                    {EDITIONS.map((e) => (
                      <button
                        key={e}
                        onClick={() => setEdition(e)}
                        className={`flex-1 py-2 rounded border text-sm font-mono transition-colors ${
                          edition === e
                            ? "border-cyber-green text-cyber-green bg-cyber-green/10"
                            : "border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text"
                        }`}
                      >
                        {e}
                      </button>
                    ))}
                  </div>
                </div>
                <div className="flex gap-2">
                  <button
                    onClick={handleCreateCampaign}
                    className="flex-1 px-4 py-2 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm font-medium text-cyber-green transition-all shadow-glow"
                  >
                    {t("Create")}
                  </button>
                  <button
                    onClick={handleOpenCampaign}
                    className="flex-1 px-4 py-2 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-sm font-medium transition-all"
                  >
                    {t("Open...")}
                  </button>
                </div>
                <button
                  onClick={handleOpenPackage}
                  className="w-full px-4 py-2 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-sm font-medium transition-all"
                >
                  {t("Open a player package…")}
                </button>
                {campaignsDir && (
                  <p className="text-xs text-cyber-text-dim font-mono truncate" title={campaignsDir}>
                    {t("Campaigns saved to: {folder}", { folder: campaignsDir })}
                  </p>
                )}
              </div>

              {recents.length > 0 && (
                <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-2">
                  <h3 className="text-xs font-mono text-cyber-text-dim">// {t("Recent")}</h3>
                  {recents.map((r) => (
                    <div key={r.path}>
                      <button
                        onClick={() => handleOpenRecent(r.path)}
                        className="w-full text-left px-3 py-2 rounded border border-cyber-border text-cyber-text-dim hover:text-cyber-text hover:border-cyber-border-bright transition-colors text-sm"
                      >
                        <div className="font-medium text-cyber-text truncate">{r.name}</div>
                        <div className="text-xs font-mono text-cyber-text-dim truncate mt-0.5">{r.path}</div>
                      </button>
                      {recentErrors[r.path] && (
                        <p className="text-cyber-red text-xs font-mono px-3 pb-1">
                          {recentErrors[r.path]}
                        </p>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>
          ) : (
            <div className="space-y-4">
              {/* Campaign header with back button */}
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-mono text-cyber-text-dim">// {campaign.name}</h2>
                <button
                  onClick={() => setCampaign(null)}
                  className="text-xs font-mono text-cyber-text-dim hover:text-cyber-text transition-colors"
                >
                  ← {t("Home")}
                </button>
              </div>

              {/* Character list */}
              <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
                <h2 className="text-sm font-semibold text-cyber-heading font-mono sr-only">
                  // {campaign.name}
                </h2>
                {stillShared && <p role="alert" className="text-sm text-cyber-yellow break-words">{stillShared}</p>}
                {characters.length > 0 && (
                  <div className="space-y-1">
                    {[...characters.filter((c) => !c.gm_only), ...characters.filter((c) => c.gm_only)].map((c, i, all) => (
                      <Fragment key={c.id}>
                      {c.gm_only && !all[i - 1]?.gm_only && <h3 className="text-xs font-mono text-cyber-yellow pt-2">// {t("Game master only")}</h3>}
                      <div
                        className="flex items-center gap-3 bg-cyber-surface border border-cyber-border rounded px-3 py-2"
                      >
                        <div className="flex-1 min-w-0">
                          <span className="text-cyber-text text-sm font-medium truncate block">
                            {c.name}
                          </span>
                          <span className="text-cyber-text-dim text-xs font-mono">
                            {c.edition} {metatypeLabel(c.metatype, c.metavariant)}
                            {c.owner && ` · ${t("belongs to {name}", { name: characters.find((o) => o.id === c.owner?.character_id)?.name ?? t("someone not here") })}`}
                          </span>
                          <label className="flex items-center gap-1.5 text-xs text-cyber-text-dim mt-0.5">
                            <input
                              type="checkbox"
                              aria-label={t("{name} is for the game master only", { name: c.name })}
                              checked={c.gm_only}
                              disabled={c.gm_only && characters.some((o) => o.id === c.owner?.character_id && o.gm_only)}
                              onChange={(e) => handleGameMasterOnly(c.id, e.target.checked)}
                            />
                            {t("Game master only")}
                          </label>
                        </div>
                        <button
                          onClick={() => handleLoadCharacter(c.id)}
                          className="px-3 py-1 text-xs font-mono border border-cyber-border-bright text-cyber-blue hover:bg-cyber-blue/10 rounded transition-colors shrink-0"
                        >
                          {t("Open")}
                        </button>
                        <button
                          onClick={() => setDeleting(c)}
                          aria-label={t("Delete {name}", { name: c.name })}
                          className="px-3 py-1 text-xs font-mono border border-cyber-border text-cyber-text-dim hover:border-cyber-red hover:text-cyber-red rounded transition-colors shrink-0"
                        >
                          {t("Delete…")}
                        </button>
                      </div>
                      </Fragment>
                    ))}
                  </div>
                )}
                <div className="flex gap-2 pt-1">
                  <button
                    onClick={handleImportCharacter}
                    className="flex-1 px-3 py-1.5 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-xs font-mono transition-colors"
                  >
                    {t("Import JSON…")}
                  </button>
                  <button
                    onClick={handleImportChummer}
                    className="flex-1 px-3 py-1.5 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-xs font-mono transition-colors"
                  >
                    {t("Import Chummer…")}
                  </button>
                  {characters.length > 0 && (
                    <button
                      onClick={() => setSheets(true)}
                      className="flex-1 px-3 py-1.5 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-xs font-mono transition-colors"
                    >
                      {t("Sheets…")}
                    </button>
                  )}
                  <button
                    onClick={() => setFighting(true)}
                    className="flex-1 px-3 py-1.5 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-xs font-mono transition-colors"
                  >
                    {t("Game master…")}
                  </button>
                  <button
                    onClick={() => setPlugins(true)}
                    className="flex-1 px-3 py-1.5 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-xs font-mono transition-colors"
                  >
                    {t("Plugins…")}
                  </button>
                </div>
                {told && !importing && (
                  <p role="status" className="text-xs text-cyber-yellow whitespace-pre-wrap">{said(told)}</p>
                )}
                {importing && (
                  <ImportSettings
                    key={importing.path}
                    named={importing.named}
                    onImport={(settings) => importChummer(importing.path, settings)}
                    onCancel={() => setImporting(null)}
                  />
                )}
              </div>

              <div className="bg-cyber-card border border-cyber-border rounded-lg p-6 space-y-4">
                <div className="text-sm text-cyber-text-dim font-mono flex items-center gap-2">
                  <span className="text-cyber-green">{campaign.name}</span>
                  <span className="px-1.5 py-0.5 rounded bg-cyber-surface border border-cyber-border text-cyber-blue text-xs">
                    {campaign.edition}
                  </span>
                </div>
                <h2 className="text-lg font-semibold text-cyber-heading">
                  {t("New Character")}
                </h2>
                <input
                  type="text"
                  value={charName}
                  onChange={(e) => setCharName(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && handleStartBuilder()}
                  placeholder={t("Character name")}
                  className="w-full bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
                />
                <div>
                  <label className="text-xs text-cyber-text-dim inline-block mb-1 font-mono">
                    {t("Metatype")}
                  </label>
                  {metatypes[metatypeIndex] && (
                    <About of={{
                      edition: activeEdition,
                      kinds: "metatypes/metatypes",
                      name: metatypes[metatypeIndex].limits.metavariant ?? metatypes[metatypeIndex].limits.metatype,
                      source: metatypes[metatypeIndex].source,
                    }} />
                  )}
                  <select
                    value={metatypeIndex}
                    onChange={(e) => setMetatypeIndex(Number(e.target.value))}
                    className="w-full bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
                  >
                    {metatypes.map((m, i) => (
                      <option key={i} value={i}>
                        {metatypeLabel(m.limits.metatype, m.limits.metavariant)}
                        {activeEdition === "SR4" && !preset?.settings.sr4 ? ` · ${t("{cost} BP", { cost: m.limits.cost })}` : ""}
                      </option>
                    ))}
                  </select>
                  {(metatypes[metatypeIndex]?.qualities.length ?? 0) > 0 && (
                    <p className="text-xs text-cyber-text-dim mt-1">
                      {t("Comes with: {names}", { names: metatypes[metatypeIndex].qualities.map((q) => name("qualities/qualities", q)).join(", ") })}
                    </p>
                  )}
                </div>

                <div>
                  <label className="text-xs text-cyber-text-dim block mb-1 font-mono">
                    {t("Build method")}
                  </label>
                  <select
                    value={presetIndex}
                    onChange={(e) => setMethod(presets[Number(e.target.value)].settings.name)}
                    className="w-full bg-cyber-card border border-cyber-border rounded px-3 py-2 text-sm"
                  >
                    {presets.map((p, i) => (
                      <option key={i} value={i}>
                        {methodShown(activeEdition, p.settings.name)}
                      </option>
                    ))}
                  </select>
                  {method !== null && presets.length > 0 && chosen < 0 && (
                    <p role="status" className="text-xs text-cyber-yellow mt-1">
                      {t("This campaign uses the build method “{method}”, which your game data doesn't have. Ask your game master.", { method: methodShown(activeEdition, method) })}
                    </p>
                  )}
                  {(presets[presetIndex]?.ignored.length ?? 0) > 0 && (
                    <p className="text-xs text-cyber-yellow mt-1">
                      {t("House rules not applied yet: {names}", { names: presets[presetIndex].ignored.join(", ") })}
                    </p>
                  )}
                  {activeEdition === "SR4" && presets.length > 0 && !presets.some((p) => p.settings.sr4) && (
                    <p className="text-xs text-cyber-text-dim mt-1">
                      {t("Priorities aren't offered: their table (Runner's Companion p. 38-39) isn't in the game data. docs/sr4-priorities.md says how to add it from your own book.")}
                    </p>
                  )}
                </div>

                <HouseRulesPicker edition={activeEdition} house={house} usual={preset?.settings.house ?? BOOK_RULES} method={method ?? preset?.settings.name ?? null} start={start} onStart={setStart} onChange={setHouse} />

                <div>
                  <button className={button} onClick={() => setPacking(true)}>{t("Make a player package…")}</button>
                  {packed && <p role="status" className="text-xs text-cyber-green mt-1 break-words">{t("Saved to {path}", { path: packed })}</p>}
                </div>

                {/* Game data status */}
                <div className="border-t border-cyber-border pt-3">
                  {gameDataLoading && (
                    <p className="text-cyber-text-dim text-xs font-mono">
                      {t("Loading game data…")}
                    </p>
                  )}
                  {gameDataLoaded && !gameDataLoading && (
                    <div className="flex items-center gap-2">
                      <p className="flex-1 text-cyber-green text-xs font-mono truncate" title={gameDataFile ?? undefined}>
                        {gameLoadMessage ? said(gameLoadMessage) : t("Game data loaded")}
                      </p>
                      <button
                        onClick={handleBrowseGameData}
                        className="px-3 py-1.5 rounded text-xs font-mono border border-cyber-border bg-cyber-card text-cyber-text-dim hover:border-cyber-border-bright transition-all"
                      >
                        {t("Use another file…")}
                      </button>
                    </div>
                  )}
                  {gameDataMissing && !gameDataLoading && (
                    <p role="status" className="mt-2 text-cyber-yellow text-xs break-words">
                      {t("This campaign's own game data isn't there, so another file is used: {file}", { file: gameDataMissing })}
                    </p>
                  )}
                  {gameDataError && gameDataLoaded && (
                    <pre role="alert" className="mt-2 text-cyber-red text-xs font-mono whitespace-pre-wrap">
                      {gameDataError}
                    </pre>
                  )}
                  {gameDataError && !gameDataLoaded && (
                    <details className="text-cyber-text-dim text-xs font-mono">
                      <summary className="cursor-pointer text-cyber-yellow">
                        {t("Game data not found — using built-in data")}
                      </summary>
                      <div className="mt-2 space-y-2">
                        <div className="flex items-center gap-2">
                          <input
                            type="text"
                            value={gameDataPath}
                            onChange={(e) => setGameDataPath(e.target.value)}
                            placeholder={t("Path to game_data.db")}
                            className="flex-1 bg-cyber-card border border-cyber-border rounded px-3 py-1.5 text-xs font-mono"
                          />
                          <button
                            onClick={handleBrowseGameData}
                            className="px-3 py-1.5 rounded text-xs font-mono border border-cyber-border bg-cyber-card text-cyber-text-dim hover:border-cyber-border-bright transition-all"
                          >
                            {t("Browse")}
                          </button>
                        </div>
                        <button
                          onClick={handleLoadGameData}
                          disabled={gameDataLoading}
                          className="w-full px-3 py-1.5 rounded text-xs font-mono border border-cyber-border bg-cyber-card text-cyber-text-dim hover:border-cyber-border-bright transition-all"
                        >
                          {t("Retry Load")}
                        </button>
                        <pre className="text-cyber-red text-xs font-mono whitespace-pre-wrap">
                          {gameDataError}
                        </pre>
                      </div>
                    </details>
                  )}
                </div>

                <button
                  onClick={handleStartBuilder}
                  disabled={!preset || metatypes.length === 0}
                  className="w-full px-4 py-2 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green rounded text-sm font-medium text-cyber-green transition-all shadow-glow disabled:opacity-50"
                >
                  {t("Start Building")}
                </button>
              </div>

              {gameDataLoaded && <NewCritter edition={campaign.edition} house={rules} characters={characters} />}
            </div>
          )}

          {!campaign && (
            <button onClick={() => setHubsOpen(true)} className="block mx-auto text-xs font-mono text-cyber-text-dim hover:text-cyber-text transition-colors">
              {t("Online hubs…")}
              {toDelete > 0 && <span className="text-cyber-yellow"> ({tn(toDelete, "{n} copy still to be deleted", "{n} copies still to be deleted")})</span>}
            </button>
          )}

          {(error || namesError || hubError) && (
            <div className="bg-cyber-red-dim/30 border border-cyber-red/50 rounded p-3 text-cyber-red text-sm">
              {error ?? (namesError || hubError)}
            </div>
          )}
        </div>
      </div>

      {deleting && campaign && (
        <DeleteCharacter
          key={deleting.id}
          character={deleting}
          companions={characters.filter((c) => c.owner?.character_id === deleting.id).map((c) => c.name)}
          onGone={() => listCharacters(campaign.id).catch((err) => setError(fmtErr(err)))}
          onClose={() => setDeleting(null)}
        />
      )}
      {packing && campaign && (
        <MakePackage
          method={presets[0]?.settings.name ?? null}
          unsaved={!(house && start.house ? same(house, start.house) : house === start.house) || (method !== null && method !== start.method)}
          onMade={(path) => { setPacked(path); setPacking(false); }}
          onClose={() => setPacking(false)}
        />
      )}
      {sent && !campaign && (
        <OpenPackage<Campaign>
          path={sent.path}
          contents={sent.contents}
          hasGameData={gameDataLoaded}
          onOpened={async (opened) => { await enter(opened); setSent(null); }}
          onClose={() => setSent(null)}
        />
      )}
      {settingsOpen && (
        <SettingsPanel
          onClose={() => setSettingsOpen(false)}
          onHubs={hubs?.length ? () => { setSettingsOpen(false); setHubsOpen(true); } : undefined}
        />
      )}
    </>
  );
}

export default App;
