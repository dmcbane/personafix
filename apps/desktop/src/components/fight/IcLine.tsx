import { About } from "../BookText";
import { attack, defenseOf, said } from "../../host";
import { woundsOf } from "../../store/initiative";
import type { ComputedCharacter, Edition, Host, Ic } from "../../store/types";
import { name, t } from "../../lang";
import { defenseShown } from "./HostCard";
import { small } from "./parts";

/** What IC rolls, and what those in its host roll against it. `lost`: dice that damage takes in SR4. */
export default function IcLine({ edition, host, ic, lost, targets }: { edition: Edition; host: Host; ic: Ic; lost: number; targets: ComputedCharacter[] }) {
  const sr4 = edition === "SR4";
  const fights = sr4 ? ic.program !== "" : ic.defense !== "";
  const { dice, limit, rating } = attack(edition, host, ic);
  const least = (n: number) => Math.max(0, n);
  return (
    <div className={`${small} space-y-0.5`} data-ic={ic.kind}>
      {fights && (
        <p>
          {t("Attack")} <span className="text-cyber-text">{least(dice - lost)}</span>
          {limit !== null && ` [${limit}]`}
          {rating !== null && ` · ${t("Attack Rating")} ${rating}`}
          {sr4 && ` · ${name("programs/programs", ic.program)} ${ic.program_rating}`}
          {" · "}{t("against {what}", { what: defenseShown(sr4 ? "Response + Firewall" : ic.defense) })}
          {targets.map((c) => {
            const own = defenseOf(c, ic.defense);
            return <span key={c.base.id} data-target={c.base.name}>{" · "}{c.base.name} <span className="text-cyber-text">{own === null ? "—" : least(own + woundsOf(c))}</span></span>;
          })}
        </p>
      )}
      {sr4 && <p>{t("Defends with {defense} dice, resists damage with {dice} and its Armor program", { defense: least(host.response + ic.rating - lost), dice: ic.rating })}</p>}
      {ic.effect && <p>{name("hosts/ic", said(ic.effect, host))}</p>}
      {ic.source && <p>{t("{book}, p. {page}", { book: name("books/books", ic.source), page: ic.page })}<About of={{ edition, kinds: "hosts/ic", name: ic.kind, source: ic.source }} /></p>}
    </div>
  );
}
