import { flees, isDown } from "../../fight";
import type { Edition, Fight, Squad } from "../../store/types";
import { Stepper } from "../sr6/ui";
import { t } from "../../lang";
import { small } from "./parts";

/** The groups of opponents: their Edge, and whether they go on. */
export default function Squads({ edition, fight, onChange }: { edition: Edition; fight: Fight; onChange: (squad: Squad) => void }) {
  return (
    <>
      {fight.squads.map((squad) => {
        const left = fight.fighters.filter((f) => f.squad === squad.id && !f.out && !isDown(f)).length;
        const against = fight.fighters.some((f) => f.squad === squad.id && f.against);
        const edge = Math.max(0, squad.rating - squad.edge_spent);
        // SR6 core p. 203.
        const used = edition === "SR6" && fight.round > 0 && squad.edge_round === fight.round;
        return (
          <div key={squad.id} data-squad={squad.name} className="flex flex-wrap items-center gap-x-4 gap-y-1 border border-cyber-border rounded px-3 py-1">
            <span className={`text-sm break-words min-w-0 ${against ? "text-cyber-red" : "text-cyber-text"}`}>{squad.name}</span>
            <span className={small}>{t("{left} of {size} left", { left, size: squad.size })}</span>
            <Stepper name={squad.name} unit={t("Professional Rating")} value={squad.rating} canRaise={squad.rating < 12} onChange={(by) => onChange({ ...squad, rating: squad.rating + by })} />
            <Stepper name={squad.name} unit={t("Edge")} value={edge} least={used ? edge : 0} canRaise={squad.edge_spent > 0}
              onChange={(by) => onChange({ ...squad, edge_spent: squad.rating - edge - by, edge_round: by < 0 ? fight.round : 0 })} />
            {used && <span className={small}>{t("used Edge in this round")}</span>}
            {flees(edition, squad, left) && <span className="text-xs font-mono text-cyber-yellow">{t("So many are lost that the others give up")}</span>}
          </div>
        );
      })}
    </>
  );
}
