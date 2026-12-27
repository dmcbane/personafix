import { useState } from "react";
import type { RollResult } from "../dice";
import { closeCall, type Glitches, pushAfter, secondChance } from "../dice";
import { Button, Check, Text } from "./magic/parts";
import { pageShown } from "./sr6/ui";
import { k, t } from "../lang";

/** The most passes there are in a Combat Turn (SR4 p. 145), and the most Initiative Dice (SR5 p. 159). */
const MOST_PASSES = 4;
export const BLITZ_DICE = 5;

/** What a point of Edge was spent on that lasts for a while. */
export interface Luck {
  /** Edge goes into the next roll. */
  next: boolean;
  first: boolean;
  /** SR4: a pass more in this turn. */
  pass: boolean;
}
export const NO_LUCK: Luck = { next: false, first: false, pass: false };

interface Props {
  sr4: boolean;
  /** The attribute, which is how many dice it brings. */
  rating: number;
  left: number;
  luck: Luck;
  setLuck: (luck: Luck) => void;
  /** Takes a point, or more. */
  spend: (points?: number) => void;
  /** Whether Run & Gun is in use. */
  combat: boolean;
  /** Passes that the character has in SR4, and Initiative Dice in SR5. */
  passes: number;
  /** Whether Initiative was rolled in this turn. */
  rolled: boolean;
  blitz: () => void;
  deadMan: () => void;
  busy: boolean;
  burn: () => void;
}

/** Run & Gun p. 126. Lucky Move is among the actions. */
const LUCK_IN_COMBAT = [
  { name: k("Miracle Shot"), points: 1, text: k("takes up to 4 off the penalty of a called shot") },
  { name: k("Lucky Duck"), points: 2, text: k("an attack that was announced misses a teammate who can be warned") },
  { name: k("Sixth Sense"), points: 1, text: k("a defense against an attack that comes as a surprise") },
  { name: k("Lucky Cover"), points: 1, text: k("finds cover, even against suppressive fire") },
];

function Line({ text, page, book = "", children }: { text: string; page: number; book?: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      {children}
      <Text>{text} ({book && `${book} `}{pageShown(page)})</Text>
    </div>
  );
}

/** What Edge can be spent on besides rolls that were made (SR4 p. 74-75 and 145, SR5 p. 56-57). */
export default function EdgeUses(p: Props) {
  const [open, setOpen] = useState(false);
  const [sure, setSure] = useState(false);
  const { sr4, luck, left } = p;
  const none = left < 1;
  const use = (part: Partial<Luck>) => {
    p.spend();
    p.setLuck({ ...luck, ...part });
  };
  return (
    <div className="mt-3 space-y-2">
      <Line page={sr4 ? 74 : 56} text={sr4 ? t("sixes are rolled again; without any dice, Edge alone is rolled and they aren't") : t("sixes are rolled again, and no limit applies")}>
        <Check checked={luck.next && !none} disabled={none} onChange={(next) => p.setLuck({ ...luck, next })}>
          {t("Edge on the next roll: +{n} dice", { n: p.rating })}
        </Check>
      </Line>
      {luck.first && <div><Text>{sr4 ? t("Goes first in this pass") : t("Goes first in this turn")}</Text></div>}
      {luck.pass && <div><Text>{t("One more pass in this turn")}</Text></div>}
      <button aria-expanded={open} onClick={() => setOpen(!open)} className="text-xs font-mono text-cyber-heading hover:text-cyber-green">
        {open ? "▲" : "▼"} {t("What to spend it on")}
      </button>
      {open && <>
      {!luck.first && (
          <Line page={sr4 ? 145 : 56} text={sr4 ? t("for one pass, whatever the Initiative") : t("for the whole turn, whatever the Initiative")}>
            <Button disabled={none} onClick={() => use({ first: true })}>{t("Go first")}</Button>
          </Line>
      )}
      {sr4 && !luck.pass && (
          <Line page={145} text={t("once a turn, said when a pass begins; no more than {most} in all", { most: MOST_PASSES })}>
            <Button disabled={none || !p.rolled || p.passes >= MOST_PASSES} onClick={() => use({ pass: true })}>{t("One more pass")}</Button>
          </Line>
      )}
      {!sr4 && (
        <Line page={56} text={t("Initiative with {n} dice, for one turn", { n: BLITZ_DICE })}>
          <Button disabled={none || p.passes >= BLITZ_DICE} onClick={p.blitz}>{t("Blitz")}</Button>
        </Line>
      )}
      <Line page={sr4 ? 163 : 197} text={sr4 ? t("when about to fall, with an action left: Body + Willpower (3) for a last Simple Action") : t("when about to fall, with Initiative left: Body + Willpower (3) for a last action")}>
        <Button disabled={none} onClick={p.deadMan}>{t("Dead Man's Trigger")}</Button>
      </Line>
      {p.combat && LUCK_IN_COMBAT.map(({ name, points, text }) => (
        <Line key={name} page={126} book="RG" text={t(text)}>
          <Button disabled={left < points} onClick={() => p.spend(points)}>{t(name)}{points > 1 && ` (${points})`}</Button>
        </Line>
      ))}
      <Line page={sr4 ? 75 : 57} text={sr4 ? t("a critical success at something possible, or to escape certain death; the attribute falls by 1") : t("success with 4 net hits at something possible, or to escape certain death; the attribute falls by 1")}>
        {sure ? (
          <>
            <Button disabled={p.busy} onClick={() => { p.burn(); setSure(false); }}>{t("Lose a point for good")}</Button>
            <Button label={t("Don't burn Edge")} onClick={() => setSure(false)}>{t("No")}</Button>
          </>
        ) : <Button disabled={p.busy || p.rating < 1} label={t("Burn Edge")} onClick={() => setSure(true)}>{t("Burn")}</Button>}
      </Line>
      </>}
    </div>
  );
}

/** What Edge can still do for a roll. No more than one point goes into it. */
export function EdgeOnRoll({ of: r, sr4, rating, glitches, done }: {
  of: RollResult; sr4: boolean; rating: number; glitches: Glitches; done: (now: RollResult) => void;
}) {
  if (r.edged || r.sum) return null;
  return (
    <div className="flex flex-wrap gap-1.5" data-edge-on-roll>
      <Button disabled={rating < 1} onClick={() => done(pushAfter(r, rating, glitches))}>{t("Edge: +{n} dice", { n: rating })}</Button>
      <Button disabled={r.dice.every((d) => d >= 5)} onClick={() => done(secondChance(r, glitches, !sr4))}>{t("Edge: misses again")}</Button>
      {r.isGlitch && <Button onClick={() => done(closeCall(r))}>{r.isCriticalGlitch ? t("Edge: only a glitch") : t("Edge: no glitch")}</Button>}
    </div>
  );
}
