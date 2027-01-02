import { useEffect, useState } from "react";
import { useReadable } from "../appearance";
import { isPointBuy, isSr4Priority, metatypeLabel, useCharacterStore } from "../store/characterStore";
import AttributePanel from "./AttributePanel";
import SkillPanel from "./SkillPanel";
import QualityPanel from "./QualityPanel";
import ContactPanel from "./ContactPanel";
import AugmentationPanel from "./AugmentationPanel";
import GearPanel from "./GearPanel";
import KitPanel from "./KitPanel";
import LifeModulePanel from "./LifeModulePanel";
import MagicPanel from "./MagicPanel";
import PriorityPanel from "./PriorityPanel";
import Sr6Builder from "./sr6/Builder";
import OtherBooks from "./house/OtherBooks";
import SummaryBar from "./SummaryBar";
import PluginSection from "./plugins/PluginSection";
import { useDraftPlugins } from "./plugins/usePlugins";
import { k, t, tn } from "../lang";
import { fmtErr } from "../utils";

type Tab =
  | "priority"
  | "attributes"
  | "skills"
  | "qualities"
  | "augmentations"
  | "gear"
  | "magic"
  | "contacts"
  | "life"
  | "kits"
  | "plugins";

/** The first tab, where the SR6 method isn't about priorities. */
const SR6_START: Record<string, string> = { PointBuy: k("Points"), LifeModules: k("Life") };

export default function BuilderShell({
  campaignId,
  onSettingsOpen,
}: {
  campaignId: string;
  onSettingsOpen?: () => void;
}) {
  const readable = useReadable();
  const draft = useCharacterStore((s) => s.draft);
  const validationErrors = useCharacterStore((s) => s.validationErrors);
  const saveCharacter = useCharacterStore((s) => s.saveCharacter);
  const cancelDraft = useCharacterStore((s) => s.cancelDraft);
  const validate = useCharacterStore((s) => s.validate);
  const otherBooks = useCharacterStore((s) => s.otherBooks);
  const plugins = useDraftPlugins(draft);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    validate();
  }, [draft, validate]);

  if (!draft) return null;

  const isSR6 = draft.edition === "SR6";
  const isSR5 = draft.edition === "SR5" && !isPointBuy(draft);

  const priority = isSR5 || isSR6 || isSr4Priority(draft);
  const lifeModules = draft.edition === "SR5" && draft.build?.method === "LifeModules";

  const tabs: { key: Tab; label: string }[] = [
    ...(priority ? [{ key: "priority" as Tab, label: t(SR6_START[draft.build?.method ?? ""] ?? "Priority") }] : []),
    ...(lifeModules ? [{ key: "life" as Tab, label: t("Life") }] : []),
    { key: "attributes", label: t("Attributes") },
    { key: "skills", label: t("Skills") },
    { key: "qualities", label: t("Qualities") },
    { key: "augmentations", label: t("Augs") },
    { key: "gear", label: t("Gear") },
    { key: "magic", label: t("Magic") },
    { key: "contacts", label: t("Contacts") },
    { key: "kits", label: t("Kits") },
    ...(plugins.panels.length > 0 || plugins.error ? [{ key: "plugins" as Tab, label: t("Plugins") }] : []),
  ];

  const [activeTab, setActiveTab] = useState<Tab>(
    priority ? "priority" : lifeModules ? "life" : "attributes",
  );

  const handleSave = async () => {
    setSaving(true);
    setSaveError(null);
    await validate();

    const errors = useCharacterStore.getState().validationErrors;
    const realErrors = errors.filter((e) => e.severity === "Error");
    if (realErrors.length > 0) {
      setSaveError(tn(realErrors.length, "Cannot save: {n} validation error", "Cannot save: {n} validation errors"));
      setSaving(false);
      return;
    }

    try {
      await saveCharacter(campaignId);
    } catch (err) {
      setSaveError(fmtErr(err));
    }
    setSaving(false);
  };

  const realErrors = validationErrors.filter((e) => e.severity === "Error");
  const warnings = validationErrors.filter((e) => e.severity === "Warning");

  return (
    <div className="flex flex-col h-screen">
      {/* Header */}
      <div className="px-6 py-4 border-b border-cyber-border flex items-center justify-between bg-cyber-surface">
        <div>
          <h1 className="text-2xl font-bold text-cyber-heading">
            {draft.name}
          </h1>
          <p className="text-cyber-text-dim text-sm font-mono">
            {t("{edition} {metatype} // Character Builder", { edition: draft.edition, metatype: metatypeLabel(draft.metatype, draft.racial_limits?.metavariant) })}
          </p>
        </div>
        <div className="flex items-center gap-3">
          {saveError && (
            <span className="text-cyber-red text-sm">{saveError}</span>
          )}
          <button
            onClick={cancelDraft}
            className="px-3 py-2 border border-cyber-border text-cyber-text-dim hover:border-cyber-border-bright hover:text-cyber-text rounded text-sm font-mono transition-colors"
            title={t("Discard and return to campaign")}
          >
            ← {t("Back")}
          </button>
          {onSettingsOpen && (
            <button
              {...readable}
              onClick={onSettingsOpen}
              className="p-2 rounded bg-cyber-card border border-cyber-border text-cyber-text-dim hover:text-cyber-text hover:border-cyber-border-bright transition-colors"
              aria-label={t("Open settings")}
              title={t("Settings")}
            >
              ⚙
            </button>
          )}
          <button
            onClick={handleSave}
            disabled={saving}
            className="px-5 py-2 bg-cyber-green-dim hover:bg-cyber-green/20 border border-cyber-green-dim hover:border-cyber-green disabled:opacity-50 rounded text-sm font-medium text-cyber-green transition-all shadow-glow"
          >
            {saving ? t("Saving...") : t("Save Character")}
          </button>
        </div>
      </div>

      {/* Tab bar */}
      <div className="flex flex-wrap border-b border-cyber-border bg-cyber-surface">
        {tabs.map((tab) => (
          <button
            key={tab.key}
            onClick={() => setActiveTab(tab.key)}
            className={`px-6 py-2.5 text-sm font-medium font-mono transition-colors ${
              activeTab === tab.key
                ? "text-cyber-green border-b-2 border-cyber-green"
                : "text-cyber-text-dim hover:text-cyber-text"
            }`}
          >
            {tab.label}
            {tab.key !== "priority" &&
              tab.key !== "plugins" &&
              tab.key !== "life" &&
              realErrors.some((e) =>
                e.field.startsWith(
                  tab.key === "attributes"
                    ? "attributes"
                    : tab.key === "skills"
                      ? "skills"
                      : "qualities",
                ),
              ) && (
                <span className="ml-1 text-cyber-red text-xs">!</span>
              )}
            {tab.key === "qualities" &&
              warnings.some(
                (e) =>
                  e.field.includes("incompat") || e.field.includes("qualit"),
              ) && (
                <span className="ml-1 text-cyber-yellow text-xs">~</span>
              )}
          </button>
        ))}
      </div>

      {/* Panel content */}
      <div className="flex-1 overflow-y-auto p-6">
        {activeTab === "plugins" ? (
          <div className="max-w-3xl">
            {plugins.problems.map((p, i) => <p key={i} className="text-sm text-cyber-yellow mb-2">{p}</p>)}
            <PluginSection plugins={plugins} />
          </div>
        ) : activeTab === "kits" ? <KitPanel /> : isSR6 ? <Sr6Builder tab={activeTab} /> : <>
        {activeTab === "priority" && <PriorityPanel />}
        {activeTab === "life" && <LifeModulePanel />}
        {activeTab === "attributes" && <AttributePanel />}
        {activeTab === "skills" && <SkillPanel />}
        {activeTab === "qualities" && <QualityPanel />}
        {activeTab === "augmentations" && <AugmentationPanel />}
        {activeTab === "gear" && <GearPanel />}
        {activeTab === "magic" && <MagicPanel />}
        {activeTab === "contacts" && <ContactPanel />}
        </>}
      </div>

      <OtherBooks books={otherBooks} />

      {/* Summary bar */}
      <SummaryBar />
    </div>
  );
}
