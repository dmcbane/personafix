import AugmentationPanel from "../AugmentationPanel";
import ContactPanel from "../ContactPanel";
import { useCharacterStore } from "../../store/characterStore";
import { lifePath } from "../../store/sr6Draft";
import DraftMagic from "../magic/DraftMagic";
import AttributePanel from "./AttributePanel";
import GearPanel from "./GearPanel";
import PriorityPanel from "./PriorityPanel";
import LifeContacts from "./LifeContacts";
import LifePanel from "./LifePanel";
import { DraftForms } from "./Resonance";
import QualityPanel from "./QualityPanel";
import SkillPanel from "./SkillPanel";
import { Title } from "./ui";
import { t } from "../../lang";

function MagicTab() {
  const talent = useCharacterStore((s) => s.draft?.magic_tradition);
  if (talent === "Technomancer") return <DraftForms />;
  return (
    <div>
      <Title>{t("Magic")}</Title>
      {talent ? <DraftMagic /> : <p className="text-sm text-cyber-text-dim">{t("Choose a talent on the first tab.")}</p>}
    </div>
  );
}

/** What a tab of the builder shows for an SR6 character. */
export default function Builder({ tab }: { tab: string }) {
  const life = useCharacterStore((s) => !!lifePath(s.draft?.build ?? null));
  const critter = useCharacterStore((s) => !!s.draft?.racial_limits?.critter);
  switch (tab) {
    case "priority":
      if (critter) return <p className="text-sm text-cyber-text-dim">{t("A critter is made as the book has it, without priorities.")}</p>;
      return life ? <LifePanel /> : <PriorityPanel />;
    case "attributes":
      return <AttributePanel />;
    case "skills":
      return <SkillPanel />;
    case "qualities":
      return <QualityPanel />;
    case "contacts":
      return life ? <LifeContacts /> : <ContactPanel />;
    case "gear":
      return <GearPanel />;
    case "augmentations":
      return <AugmentationPanel />;
    default:
      return <MagicTab />;
  }
}
