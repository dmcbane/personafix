import { useCharacterStore } from "../store/characterStore";
import DraftItems from "./DraftItems";
import ItemShop from "./ItemShop";
import { num, t } from "../lang";

const KINDS = ["cyberware/cyberwares", "bioware/biowares", "cyberware/suites", "bioware/suites"];

export default function AugmentationPanel() {
  const essence = useCharacterStore((s) => s.essence);
  return (
    <div>
      <p className="text-sm text-cyber-text-dim mb-4 font-mono">
        {t("Essence")}:{" "}
        <span className={essence <= 0 ? "text-cyber-red" : "text-cyber-blue"}>
          {num(essence / 100, 2)}
        </span>
      </p>
      <DraftItems>
        <ItemShop title={t("Augmentations")} kinds={KINDS} />
      </DraftItems>
    </div>
  );
}
