import { useState } from "react";
import { hasRule } from "../../store/houseRules";
import { useGameDataStore } from "../../store/gameDataStore";
import type { DraftAdeptPower } from "../../store/types";
import ChoiceField, { undecided, type Pick } from "../ChoiceField";
import { isGranted, useBlocked, useMagicOwner } from "./owner";
import { Block, Button, canPay, Check, Finder, Line, Problem, Remove, Stepper, useAnswer, Value } from "./parts";
import { anything, name as named, num, t } from "../../lang";

const points = (hundredths: number) => num(hundredths / 100, 2);

/** It comes as "0.25". */
const cost = (price: string) => num(Number(price), price.split(".")[1]?.length ?? 0);
const shown = (power: string) => named("powers/powers", power);

export default function Powers() {
  const owner = useMagicOwner();
  const { character, magic, karma, busy, setPower, removePower } = owner;
  const known = useGameDataStore((s) => s.adeptPowers);
  const [name, setName] = useState("");
  const [choice, setChoice] = useState("");
  const { edition } = character;
  const found = useAnswer<{ learned: DraftAdeptPower; pick: Pick | null }>("new_power", name ? { edition, name } : null);
  const blocked = useBlocked("powers/powers");
  const have = magic.power_points ?? { available: 0, used: 0 };
  const most = Math.max(1, character.attributes.magic ?? 0);
  const mystic = character.magic_tradition === "MysticAdept";

  const add = () => {
    if (!found.answer) return;
    setPower({ ...found.answer.learned, choice });
    setName("");
    setChoice("");
  };
  const setLevel = (p: DraftAdeptPower, rating: number) => setPower({ ...p, rating, granted: rating === 0 });
  const options = known.map((p) => ({
    name: p.name,
    shown: shown(p.name),
    details: p.levels ? t("{cost} a level", { cost: cost(p.cost) }) : cost(p.cost),
    blocked: blocked.why(p.name),
  }));
  const over = have.used > have.available;

  return (
    <Block
      title={t("Adept Powers")}
      note={<span className={over ? "text-cyber-red" : ""}>{t("{used} of {available} power points", { used: points(have.used), available: points(have.available) })}</span>}
    >
      {mystic && (karma === null || edition === "SR4") && <Share />}
      <Finder what={t("powers")} kinds="powers/powers" options={options} value={name} onChange={(n) => { setName(n); setChoice(""); }}>
        <Button label={t("Add power")} onClick={add} disabled={busy || !found.answer || !!blocked.why(name) || undecided(found.answer.pick, choice)}>
          {t("Add")}
        </Button>
      </Finder>
      {found.answer?.pick && (
        <div className="mb-3 text-xs font-mono text-cyber-text-dim">
          <ChoiceField pick={found.answer.pick} value={choice} onChange={setChoice} />
        </div>
      )}
      <Problem text={found.error || blocked.error} />
      {character.adept_powers.map((p) => {
        const now = magic.powers.find((m) => m.id === p.id);
        const bought = p.granted ? 0 : Math.max(1, p.rating);
        // Nothing gives it any more.
        if (now?.level === 0) return null;
        return (
          <Line key={p.id} about={{ kinds: "powers/powers", name: p.name, source: p.source }} name={shown(p.name)} details={[p.choice && anything(p.choice), !now?.free ? "" : p.levels ? t("{n} free", { n: now.free }) : t("free")].filter(Boolean).join(" · ")}>
            {isGranted(p.id) && !p.choice && <Purpose power={p} />}
            {(now?.can_discount || p.way) && (
              <Check checked={!!p.way} disabled={busy} onChange={(way) => setPower({ ...p, way })}>{t("Way")}</Check>
            )}
            {edition === "SR4" && (
              <Check checked={!!p.geas} disabled={busy} onChange={(geas) => setPower({ ...p, geas })}>{t("Geas")}</Check>
            )}
            {p.levels && (
              <Stepper name={shown(p.name)} value={bought} min={now?.free ? 0 : 1} max={most} disabled={busy} onChange={(r) => setLevel(p, r)} />
            )}
            {now && p.levels && now.level !== bought && <Value>{t("level {n}", { n: now.level })}</Value>}
            <Value>{t("{points} PP", { points: now ? points(now.cost) : "…" })}</Value>
            {bought > 0 && <Remove name={shown(p.name)} disabled={busy} onClick={() => (now?.free ? setLevel(p, 0) : removePower(p))} />}
          </Line>
        );
      })}
    </Block>
  );
}

/** What a mystic adept puts into powers. */
function Share() {
  const { character, magic, karma, busy, setPowerPoints } = useMagicOwner();
  const sr4 = character.edition === "SR4";
  const chosen = character.purchases.power_points ?? null;
  const needed = Math.ceil((magic.power_points?.used ?? 0) / 100);
  const points = chosen ?? needed;
  // In play the table decides, and what is bought stays.
  const { power_point, power_point_in_play: later } = magic.prices;
  const second = hasRule(character.build, "second_magic");
  if (second && karma === null) return null;
  const cost = karma === null ? 0 : (later ?? 0);
  const fixed = karma !== null && !sr4;
  const most = character.attributes.magic ?? 0;
  return (
    <div className="flex items-center gap-4 mb-3 text-xs font-mono text-cyber-text-dim">
      <span>{sr4 || second ? t("Magic used for powers") : t("Power points, {karma} karma each", { karma: power_point })}</span>
      <Stepper
        name={t("power points")}
        value={points}
        min={fixed ? points : 0}
        max={fixed && later === null ? points : second ? Math.max(most, points + 1) : most}
        disabled={busy || !canPay(karma, cost)}
        onChange={(n) => setPowerPoints(n, cost)}
      />
      {karma === null && (
        <Check checked={chosen === null} onChange={(on) => setPowerPoints(on ? null : needed, 0)}>
          {t("As many as the powers need")}
        </Check>
      )}
      {sr4 && <span>{t("Magic for spells: {n}", { n: magic.magician })}</span>}
    </div>
  );
}

/** Asks what a power that came with something else is for, if that is open. */
function Purpose({ power }: { power: DraftAdeptPower }) {
  const { character, busy, setPower } = useMagicOwner();
  const [choice, setChoice] = useState("");
  const args = { edition: character.edition, kind: "powers/powers", name: power.name };
  const pick = useAnswer<{ pick: Pick | null }>("describe_trait", args).answer?.pick;
  if (!pick) return null;
  return (
    <span className="flex items-center gap-2 text-xs font-mono text-cyber-text-dim">
      <ChoiceField pick={pick} value={choice} onChange={setChoice} />
      <Button label={t("Choose for {name}", { name: shown(power.name) })} disabled={busy || !choice} onClick={() => setPower({ ...power, choice })}>
        {t("Choose")}
      </Button>
    </span>
  );
}
