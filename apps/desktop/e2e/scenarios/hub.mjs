// A group with the real program of a hub. The game master and the player each have an app of their
// own with a folder of its own, see src-tauri/tests/e2e.rs. Once in the marked language, and once in
// another one with pictures.
import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { inPictures } from "../pictures.mjs";
import { counted, inWords, OTHER, words } from "../words.mjs";

const { E2E_HUB: program, E2E_PLAYER: player } = process.env;
const saves = fileURLToPath(new URL("../../../../vendor/chummer5a/Chummer.Tests/TestFiles/", import.meta.url));

/** Starts the hub, and returns how to stop it and where it listens. */
async function serve(data, listen) {
  const hub = spawn(program, ["--data", data, "serve", "--public", "127.0.0.1", "--listen", listen], { stdio: ["ignore", "pipe", "inherit"] });
  const first = await new Promise((resolve, reject) => {
    let text = "";
    hub.stdout.on("data", (d) => {
      text += d;
      if (text.includes("\n")) resolve(text.split("\n")[0]);
    });
    hub.on("exit", () => reject(new Error(`The hub didn't start: ${text}`)));
  });
  const stop = () =>
    new Promise((resolve) => {
      if (hub.exitCode !== null || hub.signalCode !== null) return resolve();
      hub.removeAllListeners("exit");
      hub.on("exit", resolve);
      hub.kill();
    });
  return { stop, listen: first.replace("Listening on ", "") };
}

export default ({ page, shot, home, temp }) => {
  const { create, expectMarked } = inWords(page);
  const inPicture = inPictures(page, shot);
  const invoke = (cmd, args = {}) => page.evaluate((cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args), cmd, args);
  const gone = (what) => page.until(`"${what}" to go`, (w) => !document.body.innerText.includes(w), what);
  const check = (ok, what) => {
    if (!ok) throw new Error(what);
  };
  const value = (label) =>
    page.until(`text of "${label}"`, (l) => [...document.querySelectorAll("textarea")].find((e) => e.ariaLabel === l)?.value, label);
  /** The box to tick with this beginning. */
  const tick = (label) =>
    page.until(`box "${label}"`, (l) => {
      const box = [...document.querySelectorAll("label")].find((e) => e.innerText.trim().startsWith(l))?.querySelector("input");
      if (!box || box.matches(":disabled")) return false;
      box.click();
      return true;
    }, label);

  /** All of it. `see`: checks what is on the screen. */
  async function group(language, w, see) {
    const data = join(temp, `hub-${language}`);
    let hub = await serve(data, "127.0.0.1:0");
    const name = `Friday ${language}`;
    const campaign = "SR5 campaign";
    const put = (text, values) => Object.entries(values).reduce((all, [k, v]) => all.replace(`{${k}}`, v), w(text));
    const hubs = async (url) => {
      await home(language, url);
      await page.click(w("Online hubs…"));
      await page.text(w("Join a hub"));
    };
    const joinWith = async (invitation, own) => {
      await page.fill("personafix-hub:", invitation);
      await page.fill(w("Your name"), own);
      await page.fill(w("Name of the group"), name);
      await page.click(w("Join"));
      await page.text(put("You have joined {hub} as {name}.", { hub: name, name: own }));
    };
    const openHub = async (url) => {
      await hubs(url);
      await page.click(put("Open {name}", { name }));
      await page.text(w("Shared with the group"));
    };
    /** The player's file. */
    let path;
    const openCampaign = async (file = path) => {
      await home(language, player);
      await page.until(`the campaign ${file}`, (f) => {
        const found = [...document.querySelectorAll("button")].find((b) => b.innerText.split("\n").includes(f));
        found?.click();
        return !!found;
      }, file);
      await page.text(w("New Character"));
    };
    /** The player's character, on the screen of its values. */
    const openCharacter = async () => {
      await openCampaign();
      await page.click(w("Open"));
      await page.click(`// ${w("Online hubs")}`);
      await page.text(name);
    };

    try {
      // The game master.
      await hubs();
      await see("hubs-none", [/personafix-hub/]);
      await page.fill("personafix-hub:", "nonsense");
      await page.fill(w("Your name"), "Gmaria");
      await page.click(w("Join"));
      await page.until("why it doesn't work", () => !!document.querySelector('[role="alert"]'));
      await joinWith(execFileSync(program, ["--data", data, "invite-gm"], { stdio: ["ignore", "pipe", "ignore"] }).toString().trim(), "Gmaria");
      const own = [name, "Gmaria", "Ada", /127\.0\.0\.1/, /personafix-hub/];
      await see("hubs", own);
      await page.click(put("Open {name}", { name }));
      await page.click(w("Invite somebody new"));
      const invitation = await value(w("Invitation"));
      await page.click(w("Copy it"));
      await page.until("whether it was copied", () => !!document.querySelector('[role="status"]'));
      await see("hub-invitation", own);

      // The player.
      await hubs(player);
      await joinWith(invitation, "Ada");
      await home(language, player);
      await create("SR5", w);
      const file = join(saves, readdirSync(saves).filter((f) => f.endsWith(".chum5")).sort()[0]);
      await page.evaluate((path) => {
        const tauri = window.__TAURI_INTERNALS__;
        const asked = tauri.invoke;
        tauri.invoke = async (cmd, args) => (cmd.startsWith("plugin:dialog|") ? path : asked(cmd, args));
      }, file);
      await page.click(w("Import Chummer…"));
      await page.click(w("Import with the rulebook's rules"));
      await page.click(w("Open"));
      [{ path }] = await invoke("get_recent_campaigns");
      const { id: campaignId } = await invoke("open_campaign", { path });
      const [{ id: characterId, name: character }] = await invoke("list_characters", { campaignId });
      const { portraits, ...found } = await invoke("get_details", { characterId });
      const secret = "Works for the Johnson";
      const details = found.details ?? found;
      await invoke("save_details", { characterId, details: { ...details, background: secret } });

      await openCharacter();
      await page.text(w("It isn't there."));
      await page.click(w("Look and send…"));
      await page.click(w("Show all that is sent as text"));
      check(!(await value(w("All that is sent"))).includes(secret), "the background is only sent if it is chosen");
      await tick(w("Description and background"));
      await page.until("the background", (s) => document.querySelector("textarea")?.value.includes(s), secret);
      await page.click(w("Show the pages"));
      const mine = [...own, character, "SR5"];
      await see("hub-send", mine);
      check((await invoke("hub_list"))[0].copies === 0, "nothing is sent before the click");
      await page.click(w("Send it as shown"));
      await page.text(put("{name} is on {hub} now.", { name: character, hub: name }));
      await page.text(w("Only you and the game master can read it."));

      // The game master reads what is private.
      await openHub();
      await page.click(put("Read {name}", { name: character }));
      await page.until("a page", () => document.querySelector("img")?.naturalWidth > 0);
      await see("hub-sheet", mine);
      await page.click(`← ${w("Back")}`);
      await page.text(w("Private: only for their player and you"));
      await page.click(put("Remove {name}", { name: "Ada" }));
      await see("hub-remove", mine);
      await page.click(w("Cancel"));
      await page.click(put("Lock out a computer of {name}", { name: "Ada" }));
      await see("hub-lock-out", mine);
      await page.click(w("Cancel"));

      // Into a fight. The copy stays as it was sent.
      await home(language);
      await create("SR5", w);
      const onHub = async () => {
        const { id } = (await invoke("hub_list")).find((h) => h.name === name);
        return JSON.stringify(await invoke("hub_characters", { hub: id }));
      };
      const sent = await onHub();
      await page.click(w("Game master…"));
      await page.click(w("From a hub…"));
      await page.click(put("Ask {hub}", { hub: name }));
      await page.click(put("Take {name} into the fight", { name: character }));
      await see("hub-fight-take", [...mine, campaign]);
      await page.click(w("Add to the fight"));
      await page.click(put("{name}: {monitor} box {n}", { name: character, monitor: w("Physical"), n: 4 }));
      await page.click(put("Read {name}", { name: character }));
      await page.until("a page", () => document.querySelector("img")?.naturalWidth > 0);
      await page.click(`← ${w("Back")}`);
      await page.until("four boxes", () => document.querySelectorAll("[data-fighter] button.border-cyber-red").length === 4);
      await see("hub-fight", [...mine, campaign]);
      check((await onHub()) === sent, "a fight changes nothing on the hub");

      // Shared, and not any more.
      await openCharacter();
      await page.click(w("Share with the group…"));
      await see("hub-share", mine);
      await page.click(w("Share"));
      await page.text(w("The whole group can read it."));
      await invoke("save_details", { characterId, details: { ...details, background: `${secret} no more` } });
      await openCharacter();
      const [before] = w("Sent on {date}, and changed since.").split("{date}").slice(-1);
      await page.text(before);
      await openHub();
      await gone(w("Asking the hub…"));
      const shared = (await invoke("hub_characters", { hub: (await invoke("hub_list")).find((h) => h.name === name).id }))[0].shared;
      check(shared, "the group reads it");
      await openCharacter();
      await page.click(w("Stop sharing…"));
      await page.click(w("Stop sharing"));
      await page.text(w("Only you and the game master can read it."));

      // Shared from another computer: nothing is sent to more people than the screen says.
      const there = (await invoke("hub_list")).find((h) => h.name === name).id;
      const known = join(temp, "player/personafix/hub/hubs.json");
      const setShared = (shared) => {
        const all = JSON.parse(readFileSync(known, "utf8"));
        for (const copy of all.copies) copy.shared = shared;
        writeFileSync(known, JSON.stringify(all));
      };
      await invoke("hub_share", { hub: there, id: (await invoke("hub_characters", { hub: there }))[0].id, shared: true });
      setShared(false);
      await openCharacter();
      await page.click(w("Look and update…"));
      await page.text(w("Only you and the game master can read it."));
      await page.click(w("Send it as shown"));
      await page.text(w("Nothing was sent: your group can read this copy, probably since you shared it from another computer. If the group is to have it like this, send it again"));
      await page.text(w("The whole group can read it."));
      await see("hub-shared-changed", mine);
      await page.click(w("Send it as shown"));
      await page.text(put("{name} is on {hub} now.", { name: character, hub: name }));

      // A copy of the campaign's file, as somebody could send it.
      const other = path.replace(/\.srx$/, " copy.srx");
      copyFileSync(path, other);
      await invoke("open_campaign", { path: other });
      const { copies, elsewhere } = await invoke("hub_copies", { characterId });
      check(copies.length === 0 && elsewhere.length === 1, "it isn't taken for the one that was sent");
      await openCampaign(other);
      await page.click(put("Delete {name}", { name: character }));
      await page.text(w("These copies were sent from another campaign file. They only go if you choose them:"));
      check(await page.evaluate(() => !document.querySelector("dialog input").checked), "it isn't chosen");
      await see("hub-delete-elsewhere", [...mine, campaign, "personafix", /game_data\.db/, /\.srx$/]);
      await page.click(w("Cancel"));
      await page.click(w("Open"));
      await page.click(`// ${w("Online hubs")}`);
      await page.text(w("There is a copy that was sent from another campaign file. Is it this character?"));
      await page.evaluate((name) => [...document.querySelectorAll("p")].find((p) => p.innerText === name).scrollIntoView(), name);
      await see("hub-elsewhere", [...mine, /\.srx$/]);
      await page.click(w("Yes, it is this one…"));
      await see("hub-same", [...mine, /\.srx$/]);
      await page.click(w("Cancel"));

      // Deleted for good while the hub is away.
      await hub.stop();
      await openCampaign();
      await page.click(put("Delete {name}", { name: character }));
      await page.text(w("Its copies on these hubs are deleted, too:"));
      const behind = [...mine, campaign, "personafix", /game_data\.db/];
      await see("hub-delete", behind);
      await page.click(w("Delete for good"));
      await page.text(w("These copies couldn't be deleted. They may still be there, and others may be able to read them:"));
      await see("hub-deleted", behind);
      await page.click(w("Close"));
      await gone(character);
      check((await invoke("list_characters", { campaignId })).length === 0, "it is gone from the campaign");
      await home(language, player);
      await page.text(w === words.en ? "1 copy still to be deleted" : counted("{n} copy still to be deleted | {n} copies still to be deleted", 1));
      await page.click(w("Online hubs…"));
      await page.text(w("Still to be deleted"));
      await see("hub-pending", mine);
      await page.click(w("Try again"));
      await page.until("why it doesn't work", () => !!document.querySelector("section .text-cyber-yellow.break-words"));
      hub = await serve(data, hub.listen);
      await page.click(w("Try again"));
      await gone(w("Still to be deleted"));
      await openHub();
      await gone(w("Asking the hub…"));
      await gone(character);

      // The player goes, and the game master's app forgets the hub.
      await openHub(player);
      await page.click(w("Leave the hub…"));
      await see("hub-leave", own);
      await page.click(w("Leave and delete"));
      await page.text(w("Join a hub"));
      await gone(name);
      await openHub();
      await gone("Ada");
      await page.click(w("Forget it here…"));
      await page.click(w("Forget it"));
      await page.text(w("Join a hub"));
      await gone(name);
    } finally {
      await hub.stop();
    }
  }

  const months = Array.from({ length: 12 }, (_, m) => new Date(2080, m).toLocaleDateString("en", { month: "short" })).join("|");
  return {
    async "A group shares a character on a hub, and it can be deleted while the hub is away"() {
      await group("x-marked", words.en, async (where, own) => {
        // Also several of the names that players gave, one after the other.
        const names = own.filter((o) => typeof o === "string").map((o) => o.replace(/[^\p{L}\d]/gu, "."));
        await expectMarked(where, [...own, new RegExp(`^(${names.join("|")}|${months}|\\P{L})+$`, "u")]);
        await shot(where);
      });
    },
    async "The hub in German"() {
      await group(OTHER, words.de, inPicture);
    },
  };
};
