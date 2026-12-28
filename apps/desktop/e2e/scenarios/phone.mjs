// The companion for phones, in a window as wide as a phone.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { choose } from "./sheets.mjs";

const wide = (page, width, height) =>
  page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: true });

const fits = async (page, where) => {
  const [content, width] = await page.evaluate(() => [document.documentElement.scrollWidth, window.innerWidth]);
  if (content > width) throw new Error(`${where} is ${content} wide on a screen of ${width}`);
};

export default ({ page, shot, newCampaign, temp }) => {
  /** The campaign that was opened last, with one character in it. */
  const made = async (edition) => {
    await newCampaign(edition);
    await page.click("Start Building");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    return page.evaluate(async () => (await window.__TAURI_INTERNALS__.invoke("get_recent_campaigns"))[0]);
  };
  const phone = async () => {
    const url = await page.evaluate(() => `${location.origin}/?phone`);
    await wide(page, 360, 740);
    await page.send("Page.navigate", { url });
    await page.until("the companion", () => !!document.querySelector('[data-testid="phone"]'));
  };

  const reading = (edition) => async () => {
    try {
      const { path, name } = await made(edition);
      await phone();
      const before = (await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("get_recent_campaigns"))).length;
      await choose(page, path);
      await page.click("Open a campaign file");
      await page.text(name);
      await fits(page, "The campaign");
      await page.click("Street Samurai");
      await page.text("Attributes");
      await page.text("Initiative");
      await fits(page, "The character");
      await shot(`phone-${edition.toLowerCase()}`);
      // The phone's own back, and the button.
      await page.evaluate(() => history.back());
      await page.text("← Campaigns");
      await page.click("← Campaigns");
      await page.text("Open a campaign file");
      await fits(page, "The start");
      // The app has a copy of its own now, beside the one that was chosen.
      const known = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke("get_recent_campaigns"));
      if (known.length !== Math.min(before + 1, 10) || known[0].path === path) throw new Error(JSON.stringify(known));
    } finally {
      await page.send("Emulation.clearDeviceMetricsOverride");
    }
  };

  return {
    "Phone: an SR4 character is read from a copy of its campaign": reading("SR4"),
    "Phone: an SR5 character is read from a copy of its campaign": reading("SR5"),

    async "Phone: a file that is no campaign is refused"() {
      try {
        await phone();
        const file = join(temp, "holiday.srx");
        writeFileSync(file, "a holiday picture");
        await choose(page, file);
        await page.click("Open a campaign file");
        await page.text("This file isn't a personafix campaign");
        await shot("phone-refused");
        await fits(page, "The refusal");
      } finally {
        await page.send("Emulation.clearDeviceMetricsOverride");
      }
    },
  };
};
