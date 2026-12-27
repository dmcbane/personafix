// What buying and selling through contacts brings. Everything here is only proposed: the table has
// the last word. Pages are in `test/trade.test.mjs`.

/** SR5: percent of the list price a contact pays. */
export const contactPays = (loyalty: number) => 5 * loyalty;

/** SR5: percent of the list price a buyer pays whom the character found and haggled with. */
export const soldYourself = (netHits: number) => Math.max(0, 25 + 5 * netHits);

/** SR5: dice for the Availability Test for paying so many percent more. */
export const extraDice = (percent: number) => Math.min(12, Math.floor(percent / 25));

const DAY = 24;

/** SR5: how long it takes, by the list price. */
const usual = (cost: number) => (cost <= 100 ? 6 : cost <= 1000 ? DAY : cost <= 10000 ? 2 * DAY : cost <= 100000 ? 7 * DAY : 30 * DAY);

/** SR5: hours until something is there. `again`: it wasn't found, and that is the wait to try anew. */
export function delivery(cost: number, netHits: number): { hours: number; again?: true } {
  if (netHits < 0) return { hours: 2 * usual(cost), again: true };
  return { hours: netHits === 0 ? 2 * usual(cost) : usual(cost) / netHits };
}

/** SR6: the contact a deal goes through, and the heat on the character. */
export interface Deal {
  connection: number;
  loyalty: number;
  heat: number;
}

/** SR6: percent of the list price a contact pays. */
export const fenced = (hits: number, loyalty: number, heat: number) => 10 + Math.max(0, Math.min(hits, loyalty - heat));

/** SR6: what a sale adds to the modifier of the next roll for heat. */
export const heatOfSale = (nuyen: number) => Math.floor(nuyen / 1000);

/** SR6: percent on top for heat above Loyalty, and for what is too hard to get for the contact. */
export const sixthMarkup = (availability: number, { connection, loyalty, heat }: Deal) =>
  10 * Math.max(0, heat - loyalty) + 50 * Math.max(0, availability - connection + 1);

/** SR6: getting something within the hour, with dice paid for. */
export function express({ connection, heat }: Deal, paidDice: number): { dice: number; percent: number } {
  const more = Math.min(paidDice, connection);
  return { dice: 2 * connection + more, percent: 10 * heat + 25 * more };
}

/** A list price with so many percent on top, in whole nuyen. */
export const marked = (cost: number, percent: number) => Math.ceil((cost * (100 + percent)) / 100);
