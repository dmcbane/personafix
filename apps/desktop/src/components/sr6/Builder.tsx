import AugmentationPanel from "../AugmentationPanel";
import ContactPanel from "../ContactPanel";
import AttributePanel from "./AttributePanel";
import GearPanel from "./GearPanel";
import PriorityPanel from "./PriorityPanel";
import QualityPanel from "./QualityPanel";
import SkillPanel from "./SkillPanel";
import { NotYet } from "./ui";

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
      return <NotYet what="Spells, powers and complex forms are" />;
  }
}
