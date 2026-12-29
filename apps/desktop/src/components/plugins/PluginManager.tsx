import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type { InstalledPlugin, PluginOffer, Want } from "../../store/plugins";
import type { Edition } from "../../store/types";
import { fmtErr } from "../../utils";
import { button, field } from "../sr6/ui";
import { k, rich, said, t, tn, type Said } from "../../lang";

const WANTS: Record<Want, string> = {
  read_character: k("Wants to read all of a character, with its notes and contacts"),
  propose_changes: k("Wants to propose changes to a character, which only happen when you say yes"),
  keep_data: k("Wants to keep data of its own about a character in the campaign"),
  during_creation: k("Also runs while a character is being made"),
};

/** Installs plugins and switches them on for the open campaign. */
export default function PluginManager({ campaign, edition, onBack }: {
  campaign: string;
  edition: Edition;
  onBack: () => void;
}) {
  // None: not known yet.
  const [all, setAll] = useState<InstalledPlugin[] | null>(null);
  const [path, setPath] = useState("");
  const [offer, setOffer] = useState<{ path: string; plugin: PluginOffer } | null>(null);
  const [notes, setNotes] = useState<Said[]>([]);
  const [asked, setAsked] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    setNotes([]);
    try {
      await work();
      setError("");
    } catch (err) {
      setError(fmtErr(err));
    }
    setBusy(false);
  };
  const load = async () => setAll(await invoke<InstalledPlugin[]>("list_plugins"));
  useEffect(() => {
    void run(load);
  }, []);

  const browse = (directory: boolean) =>
    run(async () => {
      const found = await open({
        title: directory ? t("Folder with a plugin") : t("Zip file with a plugin"),
        directory,
        multiple: false,
        ...(directory ? {} : { filters: [{ name: t("Zip file"), extensions: ["zip"] }] }),
      });
      if (found) setPath(found);
    });
  const look = () =>
    run(async () => {
      setOffer(null);
      const from = path.trim();
      setOffer({ path: from, plugin: await invoke<PluginOffer>("look_at_plugin", { path: from }) });
    });
  const install = ({ path, plugin }: { path: string; plugin: PluginOffer }) =>
    run(async () => {
      try {
        const notes = await invoke<Said[]>("install_plugin", { path, print: plugin.print });
        setOffer(null);
        setPath("");
        setNotes([{ english: t("{name} is installed.", { name: plugin.manifest.name }) }, ...notes]);
      } finally {
        await load();
      }
    });
  const turn = (id: string, print: string, on: boolean) =>
    run(async () => {
      await invoke("switch_plugin", { id, print, on });
      await load();
    });
  const remove = (id: string) =>
    run(async () => {
      await invoke("remove_plugin", { id });
      setAsked("");
      await load();
    });

  return (
    <div className="min-h-screen p-8">
      <div className="max-w-2xl mx-auto space-y-4">
        <div className="flex items-center justify-between">
          <h1 className="text-2xl font-bold text-cyber-heading">{t("Plugins")}</h1>
          <button className={button} onClick={onBack}>← {t("Back")}</button>
        </div>
        <p className="text-sm text-cyber-text-dim">
          {t("Plugins add sheets, custom data and panels on the character. They can't open files or use the network, and can't change a character without your click.")}
        </p>

        <div className="bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
          <h2 className="text-sm font-mono text-cyber-text-dim">// {t("Install a plugin")}</h2>
          <div className="flex gap-2">
            <input className={`${field} flex-1`} placeholder={t("Path of a folder or zip file")} value={path} onChange={(e) => setPath(e.target.value)} />
            <button className={button} disabled={busy} onClick={() => browse(true)}>{t("Folder…")}</button>
            <button className={button} disabled={busy} onClick={() => browse(false)}>{t("Zip file…")}</button>
            <button className={button} disabled={busy || !path.trim()} onClick={look}>{t("Look at it")}</button>
          </div>
          {error && <p className="text-sm text-cyber-red break-words">{error}</p>}
          {notes.map((n) => <p key={n.english} className="text-sm text-cyber-green break-words">{said(n)}</p>)}
          {offer && (
            <div className="border border-cyber-yellow/60 rounded p-3 space-y-3">
              <About plugin={offer.plugin} />
              {offer.plugin.replaces !== null && (
                <p className="text-sm text-cyber-yellow">
                  {t("It takes the place of {replaces}. Then switch it on again where you use it.", { replaces: offer.plugin.replaces })}
                </p>
              )}
              <div className="flex gap-2">
                <button className={button} disabled={busy} onClick={() => install(offer)}>{t("Install")}</button>
                <button className={button} disabled={busy} onClick={() => setOffer(null)}>{t("Don't install")}</button>
              </div>
            </div>
          )}
        </div>

        {all?.map(({ id, plugin, broken, state }) => (
          <div key={id} className="bg-cyber-card border border-cyber-border rounded-lg p-4 space-y-3">
            {plugin && <About plugin={plugin} />}
            {broken !== null && <p className="text-sm text-cyber-red break-words">{t("{id} can't be used: {broken}", { id, broken: said(broken) })}</p>}
            {state.is === "stopped" && (
              <p className="text-sm text-cyber-red break-words">{t("It was switched off, because {why}.", { why: said(state.why) })}</p>
            )}
            {state.is === "changed" && (
              <p className="text-sm text-cyber-yellow">{t("It isn't the one that you switched on, so it is off.")}</p>
            )}
            {plugin && plugin.manifest.editions.length > 0 && !plugin.manifest.editions.includes(edition) && (
              <p className="text-sm text-cyber-yellow">{t("It isn't made for {edition}, so it shows nothing here.", { edition })}</p>
            )}
            <div className="flex flex-wrap items-center gap-3">
              {plugin && (plugin.has_module || plugin.sheets > 0) && (
                <label className="flex-1 basis-60 flex items-center gap-2 text-sm">
                  <input
                    type="checkbox"
                    aria-label={t("Use {name}", { name: plugin.manifest.name })}
                    checked={state.is === "on"}
                    disabled={busy}
                    onChange={(e) => turn(id, plugin.print, e.target.checked)}
                  />
                  {t("Use it in {campaign}", { campaign })}
                </label>
              )}
              {asked === id ? (
                <>
                  <span className="text-xs text-cyber-text-dim">{t("What it kept about characters stays.")}</span>
                  <button className={button} disabled={busy} onClick={() => remove(id)}>{t("Remove it")}</button>
                  <button className={button} onClick={() => setAsked("")}>{t("Keep it")}</button>
                </>
              ) : (
                <button className={button} disabled={busy} aria-label={t("Remove {name}", { name: plugin?.manifest.name ?? id })} onClick={() => setAsked(id)}>
                  {t("Remove…")}
                </button>
              )}
            </div>
          </div>
        ))}
        {all?.length === 0 && <p className="text-sm text-cyber-text-dim">{t("No plugins are installed.")}</p>}
      </div>
    </div>
  );
}

function About({ plugin }: { plugin: PluginOffer }) {
  const { name, version, author, description, editions, wants } = plugin.manifest;
  return (
    <div className="space-y-1 text-sm">
      <h3 className="font-semibold text-cyber-heading">{name} {version}</h3>
      <p className="text-xs text-cyber-text-dim">
        {author && <>{rich("By {author}", { author: <q>{author}</q> })} · </>}
        {editions.length > 0 ? editions.join(", ") : t("All editions")}
      </p>
      {description && <p className="whitespace-pre-line line-clamp-6">{description}</p>}
      <ul className="list-disc ml-5 text-xs">
        {plugin.sheets > 0 && <li>{tn(plugin.sheets, "Brings a character sheet", "Brings {n} character sheets")}</li>}
        {plugin.custom_data.length > 0 && (
          <li>{t("Brings custom data for {join}, which you choose in the house rules", { join: plugin.custom_data.join(", ") })}</li>
        )}
        {plugin.has_module && <li>{t("Shows a panel on the character")}</li>}
        {wants.map((w) => <li key={w} className="text-cyber-yellow">{t(WANTS[w])}</li>)}
      </ul>
      {plugin.notes.map((n) => <p key={n.english} className="text-xs text-cyber-yellow break-words">{said(n)}</p>)}
    </div>
  );
}
