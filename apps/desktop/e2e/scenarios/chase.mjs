// A chase from its first turn until somebody has escaped. What is invented here is no entry of any book.
import { labelled } from "./houserules.mjs";

export default ({ page, shot, newCampaign }) => {
  const invoke = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  const same = (what, found, wanted) => {
    const [a, b] = [found, wanted].map((v) => JSON.stringify(v));
    if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
  };
  const choose = (label, value) =>
    page.until(`${label}: ${value}`, (l, v) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      if (!select || ![...select.options].some((o) => o.value === v)) return false;
      if (select.value !== v) {
        select.value = v;
        select.dispatchEvent(new Event("change", { bubbles: true }));
      }
      return true;
    }, label, value);
  const put = (label, value) =>
    page.until(`${label}: ${value}`, (l, v) => {
      const input = document.querySelector(`input[aria-label="${l}"]`);
      if (!input) return false;
      if (input.value === v) return true;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return false;
    }, label, String(value));
  const tick = (label) =>
    page.until(label, (l) => {
      const box = document.querySelector(`input[type="checkbox"][aria-label="${l}"]`);
      box?.click();
      return !!box;
    }, label);
  const turn = (n) => page.until(`turn ${n}`, (x) => document.querySelector("[data-chase-turn]")?.innerText === x, `Chase Turn ${n}`);
  const car = (name, text) => page.until(`${name}: ${text}`, (n, x) => document.querySelector(`[data-car="${n}"]`)?.innerText.includes(x), name, text);

  /** A campaign with Ann, on the game master's screen, with an empty chase. */
  async function begin(edition, build = async () => {}) {
    await newCampaign(edition);
    await page.fill("Character name", "Ann");
    await page.click("Start Building");
    await build();
    await page.click("Save Character");
    await page.text("// Derived Stats");
    const [recent] = await invoke("get_recent_campaigns", {});
    const campaign = await invoke("open_campaign", { path: recent.path });
    const [ann] = await invoke("list_characters", { campaignId: campaign.id });
    const of = async () => ({ sheet: (await invoke("get_character", { id: ann.id })).base, ledger: await invoke("get_ledger", { characterId: ann.id }) });
    await page.click("← Characters");
    await page.click("Game master…");
    await page.click("A chase…");
    await turn(1);
    return { campaign, of, before: await of() };
  }
  const join = async (name, side, dice, more = {}) => {
    await choose("Whoever joins", side);
    await put("Name of the vehicle", name);
    for (const [label, value] of Object.entries(more)) await labelled(page, label, value);
    await labelled(page, more["Handling"] === undefined ? "Dice, with Handling" : "Dice for driving", dice);
    await page.click("Joins the chase");
    await page.until(name, (n) => !!document.querySelector(`[data-car="${n}"]`), name);
  };
  const again = async () => {
    await page.click("← Back");
    await page.text("New Character");
    await page.click("Game master…");
  };
  const end = async ({ campaign, of, before }) => {
    await page.click("End the chase");
    await page.until("no chase", () => !document.querySelector("[data-chase]"));
    await page.click("← Back");
    await page.text("New Character");
    same("the fight", await invoke("get_fight", { campaignId: campaign.id }), null);
    same("Ann", await of(), before);
  };

  return {
    "SR4 chase: three turns at long range, and the fox is gone": async () => {
      const all = await begin("SR4");
      await join("Fox", "quarry", 9, { Speed: 130 });
      await join("Dog", "hunters", 7, { Speed: 100 });
      // One against one, and 30 faster.
      await page.text("Fox (12)");
      await labelled(page, "Fox (12)", 3);
      await labelled(page, "Dog (7)", 1);
      await page.text("The quarry may change the range.");
      await page.click("Closer");
      await page.until("medium range", () => document.querySelector('select[aria-label="Range of the chase"]').value === "1");
      await choose("Range of the chase", "2");
      for (const n of [1, 2, 3]) {
        await turn(n);
        await choose("Action of Fox", "breakoff");
        await put("Hits of Fox", 2);
        await page.click("Fox does it");
        if (n === 3) break;
        await page.text(`Fox is getting away: ${n} of 3 turns.`);
        await tick("Dog only drives on");
        await car("Dog", "has driven");
        if (n === 2) {
          await again();
          await car("Fox", "getting away: 2 of 3");
          await shot("chase-sr4");
        }
        await page.click("Next Chase Turn");
      }
      await page.text("Fox has escaped.");
      await page.text("Only one side is left");
      await end(all);
    },

    "SR5 chase: a car of one's own, ranges, a stunt and a ram": async () => {
      const all = await begin("SR5", async () => {
        await page.click("275,000¥");
        await page.click("Gear");
        await page.click("Vehicles");
        await page.select("GMC Bulldog");
        await page.click("Add");
      });
      await choose("Whoever joins", "quarry");
      await page.click("Ann drives");
      await page.until("Ann's car", () => !!document.querySelector('[data-car="Ann"]'));
      // The place counts for driving as for everything else.
      const dice = () => page.evaluate(() => Number(/\((\d+)/.exec(document.querySelector('[aria-label="Roll for Ann"]').innerText)[1]));
      const alone = await dice();
      await page.click("Another modifier");
      await labelled(page, "Dice, + or −", 6);
      await page.until("6 dice more", (n) => document.querySelector('[aria-label="Roll for Ann"]').innerText.includes(`(${n} `), alone + 6);
      await page.click("Nothing special any more");
      await page.until("the dice as before", (n) => document.querySelector('[aria-label="Roll for Ann"]').innerText.includes(`(${n} `), alone);
      await join("Dog", "hunters", 9, { Handling: 4, Speed: 5, Acceleration: 2, Body: 11 });
      await choose("Action of Dog", "closer");
      await put("Hits of Dog", 5);
      await page.click("Dog does it");
      await page.text("Dog catches up by 2 ranges.");
      await page.click("Next Chase Turn");
      await turn(2);
      // Ann did nothing.
      await car("Ann", "out of control");
      await choose("Action of Dog", "ram");
      await put("Hits of Dog", 4);
      await page.click("Dog does it");
      await page.text("Dog rams Ann, who resists 15 damage; Dog resists 6.");
      // Nothing but that until it is under control. The next turn it can do more again.
      await page.until("only control", () => document.querySelector('select[aria-label="Action of Ann"]').options.length === 1);
      await put("Hits of Ann", 2);
      await page.click("Ann does it");
      await page.text("Ann has the vehicle under control.");
      await page.click("Next Chase Turn");
      await turn(3);
      await choose("Action of Ann", "stunt");
      await put("Hits of Ann", 2);
      await page.click("Ann does it");
      await page.text("Dog must follow the stunt: threshold 2");
      await again();
      await shot("chase-sr5");
      await page.click("Settle the test of Dog");
      await page.text("Dog falls behind by one range.");
      await page.until("medium range", () => document.querySelector('select[aria-label="Range of Dog"]').value === "1");
      await page.click("Dog crashes");
      await page.text("Only one side is left");
      await end(all);
    },
  };
};
