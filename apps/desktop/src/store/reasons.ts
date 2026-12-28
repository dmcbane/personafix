import { anything, k, t } from "../lang/words";

/** What the app itself writes as the reason of a change. It is stored in English; anything else is
 *  the player's own words. `ledger/accounts.rs` has the same list, and a test that compares them. */
export const REASONS = [
  k("Run reward"),
  k("Monthly income"),
  k("Gear"),
  k("Sold"),
  k("Lost or given away"),
  k("Left behind"),
  k("Forgotten"),
  k("Used up"),
  k("New contact"),
  k("Better contact"),
  k("Contact changed"),
  k("Working for the Man"),
  k("Working for the people"),
  k("Left over from creation"),
  k("Comes with a quality"),
  k("Left with what brought it"),
  k("Carried over from Chummer"),
  k("A favour"),
  k("Asked for a favour"),
  k("More Loyalty for favours"),
  k("Better connected"),
  k("Group dues"),
  k("Obligations not met"),
  k("Too many favours"),
  k("Left the group"),
  k("Unnoticed work"),
  k("After the session"),
  k("Bribes against heat"),
  k("Lay low for a month"),
  k("Better reputation"),
  k("Drained"),
  k("Lost over time"),
  k("Lost for good"),
  k("Lost to the infection"),
  k("Rejected by the body"),
  k("Immunosuppressants for a month"),
  k("Back in the Resonance"),
  k("Broken down"),
  k("Left"),
  k("Used"),
  k("A bargain kept"),
  k("A bargain not kept"),
  k("A con nobody noticed"),
  k("A quick con that came out"),
  k("A long con that came out"),
  k("Another week of that con"),
  k("Threatened a member"),
  k("Hurt a member"),
  k("Killed a member, and they know"),
  k("Helped its goals"),
  k("Set its goals back"),
  k("Vouched for a contact"),
  k("Introduced by a faction"),
  k("A good word for the street"),
  k("A good word against the rumours"),
  k("Asked for a service"),
  k("Got the service"),
];

const STARTING = /^Starting nuyen: (.+) lifestyle, rolled (\d+) on (\d+)d6$/;

export function reasonShown(reason: string): string {
  const [, lifestyle, n, dice] = STARTING.exec(reason) ?? [];
  if (lifestyle) return t("Starting nuyen: {lifestyle} lifestyle, rolled {n} on {dice}d6", { lifestyle: anything(lifestyle), n, dice });
  return REASONS.includes(reason) ? t(reason) : reason;
}
