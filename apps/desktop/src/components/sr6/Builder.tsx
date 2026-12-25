import AugmentationPanel from "../AugmentationPanel";
import ContactPanel from "../ContactPanel";
import { useCharacterStore } from "../../store/characterStore";
import DraftMagic from "../magic/DraftMagic";
import AttributePanel from "./AttributePanel";
import GearPanel from "./GearPanel";
import PriorityPanel from "./PriorityPanel";
import QualityPanel from "./QualityPanel";
import SkillPanel from "./SkillPanel";
import { NotYet, Title } from "./ui";

function MagicTab() {
  const talent = useCharacterStore((s) => s.draft?.magic_tradition);
  if (talent === "Technomancer") return <NotYet what="Complex forms are" />;
  return (
    <div>
      <Title>Magic</Title>
      {talent ? <DraftMagic /> : <p className="text-sm text-cyber-text-dim">Choose a talent with the magic priority first.</p>}
    </div>
  );
}

/** What a tab of the builder shows for an SR6 character. */
export default function Builder({ tab }: { tab: string }) {
  switch (tab) {
    case "priority":
      return <PriorityPanel />;
    case "attributes":
      return <AttributePanel />;
    case "skills":
      return <SkillPanel />;
    case "qualities":
      return <QualityPanel />;
    case "contacts":
      return <ContactPanel />;
    case "gear":
      return <GearPanel />;
    case "augmentations":
      return <AugmentationPanel />;
    default:
      return <MagicTab />;
  }
}
