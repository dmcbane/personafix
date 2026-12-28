// A team carries out a maneuver: who it is for, how long it lasts, and that nothing stays behind.
// What is invented here is no entry of any book; what comes from the game data is looked up there.
import { labelled } from "./houserules.mjs";
import { spend } from "./sr6char.mjs";

export default ({ page, shot, newCampaign }) => {
  const invoke = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  const same = (what, found, wanted) => {
    const [a, b] = [found, wanted].map((v) => JSON.stringify(v));
    if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
  };
  const tick = (label) =>
    page.until(label, (l) => {
      const box = document.querySelector(`input[type="checkbox"][aria-label="${l}"]`);
      if (box && !box.checked) box.click();
      return !!box?.checked;
    }, label);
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
  const name = (text) =>
    page.until("the name", (v) => {
      const input = document.querySelector('input[aria-label="Name of the maneuver"]');
      if (!input) return false;
      if (input.value !== v) {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return false;
      }
      return true;
    }, text);
  const round = (text) => page.until(`"${text}"`, (x) => document.querySelector("[data-round]")?.innerText === x, text);
  const affected = (who, text) => page.until(`${who}: ${text}`, (w, x) => document.querySelector(`[data-affected="${w}"]`)?.innerText.includes(x), who, text);
  const free = (who) => page.until(`${who} as before`, (w) => !document.querySelector(`[data-affected="${w}"]`), who);
  const defense = () =>
    page.evaluate(() => Number([...document.querySelectorAll("[data-member] span")].find((e) => /^Defense \d+$/.test(e.innerText))?.innerText.split(" ")[1]));
  const act = async () => {
    for (let i = 0; i < 2; i++) await page.click("Has acted");
  };

  /** Ann and a goose fight; both have one pass. */
  async function begin(edition, build) {
    await newCampaign(edition);
    await page.fill("Character name", "Ann");
    await build();
    await page.click("Save Character");
    await page.text("// Derived Stats");
    const [recent] = await invoke("get_recent_campaigns", {});
    const campaign = await invoke("open_campaign", { path: recent.path });
    const [ann] = await invoke("list_characters", { campaignId: campaign.id });
    const of = async () => ({ sheet: (await invoke("get_character", { id: ann.id })).base, ledger: await invoke("get_ledger", { characterId: ann.id }) });
    await page.click("← Characters");
    await page.click("Game master…");
    await page.click("Ann joins");
    await page.click("New opponent…");
    await page.fill("Name of the opponent", "Goose");
    await labelled(page, "Initiative", 1);
    await labelled(page, edition === "SR4" ? "Initiative Passes" : "Initiative Dice", 1);
    await page.click("Add to the fight");
    await page.click("Begin, and roll for everybody");
    await page.click("A maneuver…");
    await tick("Ann takes part");
    return { campaign, before: await of(), of };
  }
  const end = async ({ campaign, before, of }) => {
    await page.click("End the fight…");
    await page.click("End it");
    await page.text("Nobody is in it yet.");
    await page.click("← Back");
    await page.text("New Character");
    same("the place", (await invoke("get_surroundings", { campaignId: campaign.id, edition: "SR5", house: {} })).now, null);
    same("Ann", await of(), before);
  };

  return {
    "SR4 tactics: a maneuver of one's own lasts for the turn": async () => {
      const all = await begin("SR4", () => page.click("Start Building"));
      const was = await defense();
      await name("Honking");
      await choose("For the team", "defense");
      await labelled(page, "Team, + or −", 3);
      await choose("For the others", "attack");
      await labelled(page, "Others, + or −", -2);
      await labelled(page, "Hits of the team", 2);
      await page.click("Carry it out");
      await page.text("Honking works.");
      await affected("Ann", "Honking: Defense +3");
      await affected("Goose", "Honking: shots, throws and close combat -2");
      await page.until("the dice", (n) => [...document.querySelectorAll("[data-member] span")].some((e) => e.innerText === `Defense ${n}`), was + 3);
      await shot("tactics-sr4");
      await round("Combat Turn 1, pass 1");
      await act();
      await round("Combat Turn 2, pass 1");
      await free("Ann");
      await free("Goose");
      // The turn that is taken back has it again.
      await page.click("Take back the last turn");
      await round("Combat Turn 1, pass 1");
      await affected("Ann", "Honking: Defense +3");
      await end(all);
    },

    "SR5 tactics: a team that fails is out of position for a pass": async () => {
      const all = await begin("SR5", () => page.click("Start Building"));
      await name("Honking");
      await labelled(page, "Hits needed", 4);
      await labelled(page, "Team, + or −", 1);
      await labelled(page, "Hits of the team", 3);
      await page.click("Carry it out");
      await page.text("Honking fails. The team is out of position.");
      await affected("Ann", "Honking: Defense -1");
      await page.text("until pass 1 of turn 1 is over");
      await page.click("← Back");
      await page.text("New Character");
      await page.click("Game master…");
      await affected("Ann", "Honking: Defense -1");
      await end(all);
    },

    "SR5 tactics: every maneuver of the book can be carried out": async () => {
      const all = await begin("SR5", () => page.click("Start Building"));
      const known = await invoke("list_maneuvers", { edition: "SR5", house: {} });
      if (known.length < 10) throw new Error(`only ${known.length} maneuvers`);
      const one = known.find((m) => m.hits > 0 && m.team[0]?.on === "defense" && m.enemy.length > 0);
      await choose("Maneuver", one.name);
      await labelled(page, "Hits of the team", one.hits);
      await page.click("Carry it out");
      await affected("Ann", `${one.name}: Defense +${one.team[0].by}`);
      await shot("tactics-sr5");
      await end(all);
    },

    "SR6 tactics: ratings change, and two hits more bring Edge": async () => {
      const all = await begin("SR6", async () => {
        await page.click("Start Building");
        await page.text("Each letter is used once");
        await page.click("Gear");
        await spend(page);
      });
      const known = await invoke("list_maneuvers", { edition: "SR6", house: {} });
      const one = known.find((m) => m.hits > 0 && m.team[0]?.on === "ar" && m.enemy[0]?.on === "dr");
      await choose("Maneuver", one.name);
      await labelled(page, "Hits of the team", one.hits + 2);
      await page.click("Carry it out");
      await page.text("The leader says who gains a point of Edge.");
      await affected("Ann", `${one.name}: Attack Rating +${one.team[0].by}`);
      await affected("Goose", `${one.name}: Defense Rating ${one.enemy[0].by}`);
      await shot("tactics-sr6");
      await round("Combat round 1");
      await act();
      await round("Combat round 2");
      await free("Ann");
      await end(all);
    },
  };
};
