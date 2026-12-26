import { useCharacterStore } from "../store/characterStore";
import DraftItems from "./DraftItems";
import ItemShop from "./ItemShop";

const KINDS = ["cyberware/cyberwares", "bioware/biowares", "cyberware/suites", "bioware/suites"];

export default function AugmentationPanel() {
  const essence = useCharacterStore((s) => s.essence);
  return (
    <div>
      <p className="text-sm text-cyber-text-dim mb-4 font-mono">
        Essence:{" "}
        <span className={essence <= 0 ? "text-cyber-red" : "text-cyber-blue"}>
          {(essence / 100).toFixed(2)}
        </span>
      </p>
      <DraftItems>
        <ItemShop title="Augmentations" kinds={KINDS} />
      </DraftItems>
    </div>
  );
}
