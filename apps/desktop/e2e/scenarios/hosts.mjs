// A host, or a node in SR4, from its first IC until the fight ends. What is invented here is no entry
// of any book; what comes from the game data is looked up there.
import { labelled } from "./houserules.mjs";
import { spend } from "./sr6char.mjs";

export default ({ page, shot, newCampaign }) => {
  const invoke = (cmd, args) => page.evaluate((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args);
  const same = (what, found, wanted) => {
    const [a, b] = [found, wanted].map((v) => JSON.stringify(v));
    if (a !== b) throw new Error(`${what}: ${a} instead of ${b}`);
  };
  const put = (label, value) =>
    page.until(`${label}: ${value}`, (l, v) => {
      const input = document.querySelector(`input[aria-label="${l}"]`);
      if (!input) return false;
      if (input.value !== v) {
        input.focus();
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
        input.blur();
        return false;
      }
      return true;
    }, label, String(value));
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
  const tick = (label) =>
    page.until(label, (l) => {
      const box = document.querySelector(`input[type="checkbox"][aria-label="${l}"]`);
      if (box && !box.checked) box.click();
      return !!box?.checked;
    }, label);
  const line = (kind, ...texts) =>
    page.until(`${kind}: ${texts.join(", ")}`, (k, all) => {
      const text = document.querySelector(`[data-ic="${k}"]`)?.innerText ?? "";
      return all.every((x) => text.includes(x));
    }, kind, texts);
  const refused = (text) => page.until(`"${text}"`, (x) => document.querySelector("[data-reason]")?.innerText === x, text);
  const round = (text) => page.until(`"${text}"`, (x) => document.querySelector("[data-round]")?.innerText === x, text);
  /** Everybody acts until the next turn begins. */
  const turn = async (now, then) => {
    await round(now);
    for (let i = 0; i < 40; i++) {
      const [where, next] = await page.evaluate(() => [document.querySelector("[data-round]").innerText, !!document.querySelector("[data-next]")]);
      if (where === then) return;
      if (next) await page.click("Has acted");
      else await page.click("Roll for those without a score");
    }
    throw new Error(`${then} never came`);
  };

  async function begin(edition, build) {
    await newCampaign(edition);
    await page.fill("Character name", "Ann");
    await build();
    await page.click("Save Character");
    await page.text("// Derived Stats");
    const [recent] = await invoke("get_recent_campaigns", {});
    const campaign = await invoke("open_campaign", { path: recent.path });
    const [ann] = await invoke("list_characters", { campaignId: campaign.id });
    const of = async () => ({ sheet: (await invoke("get_character", { id: ann.id })).base, ledger: (await invoke("get_ledger", { characterId: ann.id })).length });
    await page.click("← Characters");
    await page.click("Game master…");
    await page.until("Ann", () => document.querySelectorAll("[data-member]").length === 1);
    return { campaign, ann: ann.id, before: await of(), of };
  }
  /** Leaves the screen and comes back to the same. */
  const again = async (kept) => {
    await page.click("← Back");
    await page.text("New Character");
    await page.click("Game master…");
    await page.until(kept, (n) => document.querySelector('input[aria-label^="Name of the "]')?.value === n, kept);
  };
  const end = async ({ campaign }) => {
    await page.click("End the fight…");
    await page.click("End it");
    await page.until("no host any more", () => !document.querySelector("[data-host]") && !document.querySelector("[data-fighter]"));
    await page.click("← Back");
    await page.text("New Character");
    same("the fight", await invoke("get_fight", { campaignId: campaign.id }), null);
  };
  const own = async (name) => {
    await put("Name of the IC", name);
    await page.click("Launch the IC");
    await page.until(name, (n) => !!document.querySelector(`[data-fighter="${n} IC"]`), name);
  };

  return {
    "SR4 hosts: a node with IC cuts a connection and restarts": async () => {
      const all = await begin("SR4", () => page.click("Start Building"));
      await page.click("A node with IC…");
      await put("Name of the node", "Pond");
      // Nobody fights yet, and it is still there.
      await again("Pond");
      await tick("Ann is inside");
      await labelled(page, "Response", 5);
      await labelled(page, "Rating of the IC", 4);
      await put("Attacks with", "Honk");
      await own("Goose");
      await own("Goose");
      await line("Goose", "Attack 7", "Honk 3", "Defends with 9 dice", "Ann —");
      await page.click("Goose IC: Damage box 3");
      await line("Goose", "Attack 6", "Defends with 8 dice");
      await page.click("Ann joins");
      await page.click("Begin, and roll for everybody");
      await turn("Combat Turn 1, pass 1", "Combat Turn 2, pass 1");
      await choose("Alert", "restricted");
      // Firewall 3, System 3, the bonus and two that run.
      await page.click("Cut the connection (12)");
      await shot("hosts-sr4");
      await page.until("a restart", () => {
        const button = [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("Restart ("));
        const done = document.querySelector("[data-restarting]").innerText.startsWith("It restarts");
        if (!done) button.click();
        return done;
      });
      await again("Pond");
      await end(all);
      same("Ann", await all.of(), all.before);
    },

    "SR5 hosts: IC, marks and convergence": async () => {
      const all = await begin("SR5", () => page.click("Start Building"));
      await page.click("A host with IC…");
      await put("Name of the host", "Pond");
      await labelled(page, "Host rating", 5);
      await again("Pond");
      await tick("Ann is inside");
      // Rating 5 has Attack 5, Sleaze 6, Data Processing 7 and Firewall 8.
      const [kind] = (await invoke("list_ic", { edition: "SR5", house: {} })).filter((k) => k.limit === "Attack");
      await choose("Kind of IC", kind.name);
      await page.click("Launch the IC");
      await line(kind.name, "Attack 10 [5]", "Ann —");
      await refused("One of this kind is running: a host has one of each.");
      await page.click("Ann joins");
      await page.click("Begin, and roll for everybody");
      await choose("Kind of IC", "");
      await own("Goose");
      await put("Name of the IC", "Duck");
      await refused("It has launched one in this turn.");
      await turn("Combat Turn 1, pass 1", "Combat Turn 2, pass 1");
      await own("Duck");
      await page.click("One mark more on Ann");
      const marks = async () => (await invoke("get_character", { id: all.ann })).condition.sr5_matrix.marks;
      await page.until("a mark", () => document.querySelector('[data-marks="Ann"]')?.innerText.includes("1/3"));
      // Marks go along with the name.
      await put("Name of the host", "Lake");
      await again("Lake");
      same("marks", await marks(), [{ name: "Lake", own: 0, theirs: 1 }]);
      await shot("hosts-sr5");
      await end(all);
      const { sheet, ledger } = await all.of();
      same("Ann", sheet, all.before.sheet);
      if (ledger <= all.before.ledger) throw new Error("the marks aren't in the history");
    },

    "SR6 hosts: IC from the book, one in each round": async () => {
      const all = await begin("SR6", async () => {
        await page.click("Start Building");
        await page.text("Each letter is used once");
        await page.click("Gear");
        await spend(page);
      });
      await page.click("A host with IC…");
      await put("Name of the host", "Pond");
      await labelled(page, "Host rating", 5);
      await tick("Ann is inside");
      const kinds = await invoke("list_ic", { edition: "SR6", house: {} });
      const [first, second] = kinds.filter((k) => k.defense);
      const quiet = kinds.find((k) => !k.defense);
      for (const { name } of [first, quiet]) {
        await choose("Kind of IC", name);
        await page.click("Launch the IC");
      }
      await line(first.name, "Attack 10", "Attack Rating 11");
      await page.click("Ann joins");
      await page.click("Begin, and roll for everybody");
      await choose("Kind of IC", second.name);
      await page.click("Launch the IC");
      await refused("One of this kind is running: a host has one of each.");
      await turn("Combat round 1", "Combat round 2");
      // Crashed IC makes room for the same kind.
      await page.click(`${second.name} IC: Damage box 10`);
      await page.click("Launch the IC");
      await page.until("a fresh one", (n) => {
        const all = document.querySelectorAll(`[data-fighter="${n} IC"]`);
        return all.length === 1 && !all[0].querySelector("button.border-cyber-red");
      }, second.name);
      await shot("hosts-sr6");
      await again("Pond");
      await end(all);
      same("Ann", await all.of(), all.before);
    },
  };
};
