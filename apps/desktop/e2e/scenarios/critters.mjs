export default ({ page, shot, newCampaign }) => {
  const show = (title) =>
    page.until(`heading "${title}"`, (t) => {
      const found = [...document.querySelectorAll("h2, h3, button")].find((h) => h.innerText.startsWith(t));
      found?.scrollIntoView();
      return !!found;
    }, title);
  const choose = (label, option) =>
    page.until(`${label}: ${option}`, (l, o) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      const found = [...(select?.options ?? [])].find((x) => x.text.startsWith(o));
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label, option);
  const number = (label, value) =>
    page.until(`${label}: ${value}`, (l, v) => {
      const input = document.querySelector(`input[aria-label="${l}"]`);
      if (!input) return false;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    }, label, value);

  const save = async () => {
    await page.click("Save Character");
    await page.text("// Career");
  };

  /** A plain human, then back to the campaign. */
  async function owner(edition) {
    await newCampaign(edition);
    if (edition === "SR5") await page.select("Point Buy");
    await page.click("Start Building");
    await page.text("// Attributes");
    await save();
    await page.click("← Characters");
    await page.text("New Critter");
  }

  /** Chooses by position, so that no entry of the books is named here. */
  const nth = (label, n) =>
    page.until(`${label}: number ${n}`, (l, i) => {
      const select = document.querySelector(`select[aria-label="${l}"]`);
      const found = [...(select?.options ?? [])].filter((o) => o.value)[i];
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }, label, n);

  return {
    async "SR6 critters: an animal and a spirit with two optional powers"() {
      await newCampaign("SR6");
      await nth("Kind of critter", 0);
      await nth("critters", 0);
      await page.click("Make critter");
      await page.text("Character Builder");
      await page.click("Attributes");
      await page.text("BOD");
      await shot("critters-sr6-attributes");
      await page.click("Qualities");
      await page.text("Movement (");
      await page.until("nothing left to apply", () => !document.body.innerText.includes("not applied"));
      await shot("critters-sr6-qualities");
      await save();
      await page.text("Condition Monitor");
      await page.click("⚔ Play");
      await page.text("// Powers");
      await page.until("one monitor", () => !document.body.innerText.includes("// Stun"));
      // As the book prints it, not what everyone has.
      await page.until("its own pace", () => /Move: \d+ m · Sprint: \d+ m and [\d.]+ m a hit/.test(document.body.innerText));
      await shot("critters-sr6-play");

      await newCampaign("SR6");
      await choose("Kind of critter", "Spirits");
      await nth("critters", 0);
      await number("Force of the critter", "6");
      for (let i = 0; i < 2; i++) {
        await page.until("an optional power", () => {
          const box = [...document.querySelectorAll("fieldset input")].find((b) => !b.checked && !b.disabled);
          box?.click();
          return !!box;
        });
      }
      await page.text("2 of 2");
      await page.until("no more than two", () => [...document.querySelectorAll("fieldset input")].every((b) => b.checked || b.disabled));
      await show("New Critter");
      await shot("critters-sr6-spirit-new");
      await page.click("Make critter");
      await page.text("Character Builder");
      await save();
      await page.click("⚔ Play");
      await page.text("// Powers");
      await shot("critters-sr6-spirit-play");

      await newCampaign("SR6");
      await choose("Kind of critter", "Sprites");
      await nth("critters", 0);
      await number("Force of the critter", "3");
      await page.click("Make critter");
      await page.text("Character Builder");
      await save();
      await shot("critters-sr6-sprite");
      await page.click("⚔ Play");
      await page.until("one monitor", () => !document.body.innerText.includes("// Stun"));
      await page.text("Attack Rating");
      await page.text("Legal actions (");
      await page.text("// Matrix");
      await page.until("no choice of VR", () => !document.querySelector('[aria-label="Connected with"]'));
      await page.until("no body to move or strike with", () => !/Move: |Unarmed Combat/.test(document.body.innerText));
      await page.evaluate(() => [...document.querySelectorAll("*")].findLast((e) => e.textContent === "// Matrix")?.scrollIntoView());
      await shot("critters-sr6-sprite-play");
    },

    async "SR4 critters: a dog belongs to its owner and is played"() {
      await owner("SR4");
      await choose("Kind of critter", "Mundane Critters");
      await choose("critters", "Dog (");
      await choose("Belongs to", "Street Samurai");
      await show("New Critter");
      await shot("critters-new");
      await page.click("Make critter");
      await page.text("Character Builder");
      await page.text("0-6");
      await shot("critters-dog-attributes");
      await page.click("Qualities");
      await page.text("Enhanced Senses");
      await page.click("Save Character");
      await page.text("Belongs to Street Samurai");
      await page.click("// Character Sheet");
      await page.text("Claws/Bite");
      await show("// Character Sheet");
      await shot("critters-dog-sheet");
      await page.click("Open");
      await page.text("Companions");
      await page.text("Dog");
      await show("Companions");
      await shot("critters-owner");
    },

    async "SR4: someone without Essence becomes a cyberzombie"() {
      await owner("SR4");
      // The app says who is open when it asks for them.
      await page.evaluate(() => {
        const api = window.__TAURI_INTERNALS__;
        const { invoke } = api;
        api.invoke = (cmd, args) => {
          if (cmd === "get_character") window.opened = args.id;
          return invoke(cmd, args);
        };
      });
      await page.click("Open");
      await page.text("// Career");
      const problem = await page.evaluate(async () => {
        const { invoke } = window.__TAURI_INTERNALS__;
        try {
          const { base } = await invoke("get_character", { id: window.opened });
          const draft = { ...base, creation_points_spent: 0, nuyen_spent: 0 };
          const events = [];
          for (const name of ["Invoked Memory Stimulator", ...Array(5).fill("Synthetic Torso")]) {
            const order = { kind: "cyberware/cyberwares", name };
            const { item } = await invoke("offer_item", { draft, order, holder: null });
            events.push({ ItemAcquired: { item, parent_id: null, nuyen: 0, karma: 0 } });
          }
          await invoke("apply_events", { characterId: window.opened, events });
        } catch (err) {
          return JSON.stringify(err);
        }
      });
      if (problem) throw new Error(problem);
      await page.click("← Characters");
      await page.text("New Critter");
      await page.click("Open");
      await page.text("Become a cyberzombie");
      await show("Changes");
      await shot("critters-zombie-before");
      await page.click("Become a cyberzombie");
      await page.click("// Career Timeline");
      await page.text("Became a cyberzombie");
      await show("// Career Timeline");
      await shot("critters-zombie");
    },

    async "SR4 critters: a spirit takes over a body"() {
      await owner("SR4");
      await choose("Kind of critter", "Spirits");
      await choose("critters", "Spirit of Fire (");
      await number("Force of the critter", "4");
      await choose("How it appears", "Possesses");
      await page.click("Make critter");
      await page.text("Character Builder");
      await save();
      await choose("Body to possess", "Street Samurai");
      await show("Changes");
      await shot("critters-possess");
      await page.click("Possess");
      await page.text("Street Samurai (Possessed)");
      await page.click("// Character Sheet");
      await page.text("Immunity (Normal Weapons)");
      await shot("critters-possessed");
    },

    async "SR4 critters: a spirit at Force 6 takes its optional powers"() {
      await newCampaign("SR4");
      await choose("Kind of critter", "Spirits");
      await choose("critters", "Spirit of Fire (");
      await number("Force of the critter", "6");
      await choose("How it appears", "Possesses");
      await choose("Vessel", "Stone Homunculus");
      await page.click("Make critter");
      await page.text("Character Builder");
      await page.text("10-16");
      await page.click("Qualities");
      await page.text("0 of 2 power points used");
      await choose("critter powers", "Fear");
      await page.click("Take power");
      await page.text("1 of 2 power points used");
      await show("Critter Powers");
      await shot("critters-spirit-powers");
      await page.click("Save Character");
      await page.click("// Character Sheet");
      await page.text("Fists");
      await show("// Character Sheet");
      await shot("critters-spirit-sheet");
      await page.click("⚔ Play");
      await page.text("Possession");
      await shot("critters-spirit-play");
    },

    async "SR5 critters: a sprite and a spirit with a pick for every three Magic"() {
      await newCampaign("SR5");
      await choose("critters", "Spirit of Air (");
      await number("Force of the critter", "3");
      await page.click("Make critter");
      await page.click("Qualities");
      await page.text("0 of 1 power points used");
      await choose("critter powers", "Fear (optional");
      await page.click("Take power");
      await page.text("1 of 1 power points used");
      await show("Critter Powers");
      await shot("critters-sr5-powers");
      await save();
      await page.click("← Characters");
      await choose("critters", "Data Sprite (");
      await number("Force of the critter", "5");
      await page.click("Make critter");
      await page.text("Character Builder");
      await page.click("Save Character");
      await page.click("// Character Sheet");
      await show("// Character Sheet");
      await shot("critters-sr5-sprite");
    },

    async "SR5 critters: a spirit's innate spell is picked"() {
      await newCampaign("SR5");
      await choose("critters", "Nymph Spirit (");
      await number("Force of the critter", "3");
      await page.click("Make critter");
      await page.click("Qualities");
      await page.text("2 bonuses aren't applied yet");
      await page.select("Fireball");
      await page.click("Choose for Innate Spell");
      await page.text("Innate Spell (Fireball)");
      // Another of its powers asks too.
      await page.text("1 bonus isn't applied yet");
      await show("Critter Powers");
      await shot("critters-sr5-innate");
      await save();
      await page.click("⚔ Play");
      await page.text("Fireball");
    },

    async "SR5 A.I.: Depth, programs and a home node"() {
      await newCampaign("SR5");
      await page.select("A.I.");
      await page.click("Start Building");
      await page.click("275,000¥");
      await page.click("Attributes");
      await page.text("the most Edge it can have");
      await shot("critters-ai-attributes");
      await page.click("Gear");
      await page.click("Gear", 1);
      await page.select("Erika MCD-1");
      await page.text("Cost: 49,500¥");
      await page.click("Add");
      await page.click("Qualities");
      await page.until("an action for the quality it comes with", () => {
        const select = [...document.querySelectorAll("select")].find((s) => [...s.options].some((o) => o.text.startsWith("Brute Force")));
        if (!select) return false;
        const found = [...select.options].find((o) => o.text.startsWith("Brute Force"));
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, found.value);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      });
      await page.until("nothing left to choose", () => !document.body.innerText.includes("isn't applied yet"));
      await choose("programs", "Authority");
      await page.text("Needs Exploit");
      await choose("programs", "Exploit");
      await page.click("Learn program");
      await choose("programs", "Authority");
      await page.click("Learn program");
      await page.text("Karma: 13/25");
      await page.evaluate(() => document.querySelectorAll("details").forEach((d) => { d.open = true; }));
      await show("A.I. Programs");
      await shot("critters-ai-programs");
      await save();
      await page.text("Core CM");
      await page.click("// Character Sheet");
      await page.text("Knows Exploit, Authority");
      await choose("Home node", "Erika MCD-1");
      await page.text("Matrix CM");
      await page.until("a Matrix monitor", () => /9\s*Matrix CM|Matrix CM\s*9/.test(document.body.innerText));
      await show("// Character Sheet");
      await shot("critters-ai-sheet");
      await page.click("⚔ Play");
      await page.text("// Core");
      await shot("critters-ai-play");
    },

    async "SR4 A.I. is as good as its mind"() {
      await newCampaign("SR4");
      await choose("critters", "Metasapient A.I. (");
      await number("Force of the critter", "4");
      await page.click("Make critter");
      await page.text("Character Builder");
      await save();
      await page.click("// Character Sheet");
      await page.text("Rating");
      await page.text("Firewall");
      await show("// Character Sheet");
      await shot("critters-ai-sr4");
    },
  };
};
