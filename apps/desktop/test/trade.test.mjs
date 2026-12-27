// Buying and selling. SR5: core p. 418-419. SR6: core p. 246, Companion p. 194-195.
import assert from "node:assert/strict";
import test from "node:test";
import { contactPays, delivery, express, extraDice, fenced, heatOfSale, marked, sixthMarkup, soldYourself } from "../src/trade.ts";

test("SR5 p. 419: a contact pays 5% for each point of Loyalty", () => {
  assert.equal(contactPays(3), 15);
  assert.equal(contactPays(6), 30);
});

test("SR5 p. 418: a buyer pays 25%, and 5% more or less for each net hit", () => {
  assert.equal(soldYourself(0), 25);
  assert.equal(soldYourself(3), 40);
  assert.equal(soldYourself(-2), 15);
  assert.equal(soldYourself(-9), 0);
});

test("SR5 p. 418: money brings dice, twelve at most", () => {
  assert.equal(extraDice(24), 0);
  assert.equal(extraDice(50), 2);
  assert.equal(extraDice(300), 12);
  assert.equal(extraDice(1000), 12);
});

test("SR5 p. 418: delivery by price, shorter by net hits", () => {
  const days = (cost, net) => delivery(cost, net);
  assert.deepEqual(days(100, 1), { hours: 6 });
  assert.deepEqual(days(101, 1), { hours: 24 });
  assert.deepEqual(days(1000, 2), { hours: 12 });
  assert.deepEqual(days(10000, 1), { hours: 48 });
  assert.deepEqual(days(100000, 1), { hours: 168 });
  assert.deepEqual(days(100001, 3), { hours: 240 });
  // A tie takes twice as long, and after a failure one waits as long to try again.
  assert.deepEqual(days(100, 0), { hours: 12 });
  assert.deepEqual(days(100, -1), { hours: 12, again: true });
});

test("SR6: 10% and 1% for each hit, no more of them than Loyalty less heat", () => {
  assert.equal(fenced(4, 6, 0), 14);
  assert.equal(fenced(4, 6, 3), 13);
  assert.equal(fenced(4, 2, 5), 10);
});

test("Companion p. 194: a sale makes the next roll for heat worse", () => {
  assert.equal(heatOfSale(999), 0);
  assert.equal(heatOfSale(3400), 3);
});

test("Companion p. 194: a contact finds less than Connection, for more money more", () => {
  const deal = { connection: 3, loyalty: 4, heat: 0 };
  assert.equal(sixthMarkup(2, deal), 0);
  assert.equal(sixthMarkup(3, deal), 50);
  assert.equal(sixthMarkup(4, { ...deal, heat: 6 }), 120);
});

test("Companion p. 195: in an hour, for 10% a point of heat and 25% a die", () => {
  assert.deepEqual(express({ connection: 4, loyalty: 1, heat: 3 }, 4), { dice: 12, percent: 130 });
  // No more dice than Connection.
  assert.deepEqual(express({ connection: 2, loyalty: 1, heat: 0 }, 5), { dice: 6, percent: 50 });
});

test("a price with something on top is in whole nuyen", () => {
  assert.equal(marked(7500, 130), 17250);
  assert.equal(marked(99, 25), 124);
  assert.equal(marked(100, 0), 100);
});
