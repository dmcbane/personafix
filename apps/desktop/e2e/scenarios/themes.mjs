// The settings' themes, and those that players make.
export default ({ page, shot, home }) => {
  const channels = (name) => page.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim(), name);
  /** A style of the first thing that fits. */
  const style = (of, what) => page.evaluate((o, w) => getComputedStyle(document.querySelector(o))[w], of, what);
  const kept = () => page.evaluate(() => JSON.parse(localStorage.getItem("personafix-settings")).state);
  const same = (found, wanted, what) => {
    if (JSON.stringify(found) !== JSON.stringify(wanted)) throw new Error(`${what}: ${JSON.stringify(found)} instead of ${JSON.stringify(wanted)}`);
  };
  const set = (input, value) =>
    page.until(`field "${input}"`, (l, v) => {
      const found = [...document.querySelectorAll("[role=dialog] input")].find((i) => i.ariaLabel === l || i.labels?.[0]?.textContent === l);
      if (!found) return false;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(found, v);
      found.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    }, input, value);
  const color = (name, value) => set(`Code of “${name}”`, value);
  const named = () => page.evaluate(() => document.querySelector("[role=dialog] input[type=text]").value);
  const settled = (name, wanted) =>
    page.until(`${name} to be ${wanted}`, (n, w) => getComputedStyle(document.documentElement).getPropertyValue(n).trim() === w, name, wanted);
  const PANEL = "[role=dialog]";
  const GEAR = "button[data-plain]";

  return {
    async "a theme of one's own"() {
      await home("en");
      await page.click("Open settings");
      await page.click("Light");
      await settled("--c-card", "255 255 255");
      // What the system draws itself is light too.
      same(await style("html", "colorScheme"), "light", "the scheme of the light theme");
      await page.click("Clone this theme");
      await page.text("// Edit a theme");
      same(await named(), "Light (copy)", "the name of the copy");
      same([await channels("--c-card"), await style("html", "colorScheme")], ["255 255 255", "light"], "the copy's looks");
      await shot("theme-editor");

      await set("Name of the theme", "Mars");
      await color("Cards and fields", "#FFE8DC");
      await settled("--c-card", "255 232 220");
      same(await style(PANEL, "backgroundColor"), "rgb(255, 232, 220)", "the panel");
      // What isn't a color yet changes nothing.
      await color("Cards and fields", "#00");
      same(await channels("--c-card"), "255 232 220", "the card while typing");

      // Whatever the theme looks like, it can be changed back.
      await color("Text", "#ffe0d0");
      await page.text("“Text” on “");
      await page.text("this panel has the colors of the default theme");
      for (const of of [PANEL, GEAR])
        await page.until(`the rescued ${of}`, (o) => getComputedStyle(document.querySelector(o)).backgroundColor === "rgb(21, 29, 46)", of);
      same(await style(`${PANEL} label`, "color"), "rgb(107, 125, 149)", "the rescued label");
      same(await style("body", "color"), "rgb(255, 224, 208)", "the page");
      await shot("theme-hard-to-read");
      await color("Text", "#331100");
      await settled("--c-text", "51 17 0");
      same(await style(PANEL, "backgroundColor"), "rgb(255, 232, 220)", "the panel again");

      await page.select("OpenDyslexic");
      await page.until("the font", () => getComputedStyle(document.body).fontFamily.includes("OpenDyslexic"));
      // One of the computer's, whichever it has. It may be one of pictures, so it's only a sample here.
      const font = await page.until("the fonts", () => document.querySelector("[role=dialog] optgroup option")?.textContent);
      await page.until("its option", (f) => {
        const select = document.querySelector("[role=dialog] select");
        Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, `family:${f}`);
        select.dispatchEvent(new Event("change", { bubbles: true }));
        return true;
      }, font);
      await page.until("that font", (f) => getComputedStyle(document.querySelector("h1")).fontFamily.includes(f), font);
      same((await style(".font-sample", "fontFamily")).includes(font), true, "the sample");
      for (const of of [PANEL, `${PANEL} button`, `${PANEL} select`, GEAR])
        same((await style(of, "fontFamily")).includes("Fira Code"), true, `the font of ${of}`);

      for (const width of [400, 1280]) {
        await page.send("Emulation.setDeviceMetricsOverride", { width, height: 700, deviceScaleFactor: 1, mobile: false });
        const fits = await page.evaluate((p) => {
          const panel = document.querySelector(p);
          const { top, bottom, left, right } = panel.getBoundingClientRect();
          return panel.scrollWidth <= panel.clientWidth && top >= 0 && left >= 0 && bottom <= innerHeight && right <= innerWidth;
        }, PANEL);
        same(fits, true, `the editor fits into ${width}`);
        if (width === 400) await shot("theme-editor-narrow");
      }
      await page.send("Emulation.clearDeviceMetricsOverride");
      await page.click("Back to the settings");
      await page.text("The theme has its own font");

      // It's there the next time.
      await page.evaluate(() => { window.before = true; });
      await page.send("Page.navigate", { url: await page.evaluate(() => location.href) });
      await page.until("the home screen", () => !window.before && !!document.querySelector("h1"));
      same([await channels("--c-card"), await style("html", "colorScheme")], ["255 232 220", "light"], "the theme after a restart");

      // A copy of a copy changes alone, and a change can be undone.
      await page.click("Open settings");
      await page.click("Clone this theme");
      await page.text("// Edit a theme");
      same(await named(), "Mars (copy)", "the name of the second copy");
      await color("Cards and fields", "#000000");
      await settled("--c-card", "0 0 0");
      await page.click("Undo changes");
      await settled("--c-card", "255 232 220");
      await page.click("Back to the settings");
      await shot("theme-own-listed");

      // A built-in one leaves nothing of it behind.
      await page.click("High Contrast");
      await settled("--c-card", "20 20 20");
      same(await page.evaluate(() => [...document.documentElement.style]), ["font-size"], "the styles of the page");
      same(await page.evaluate(() => "font" in document.documentElement.dataset), false, "a font of its own");

      // Without the theme that's shown, it's the default again.
      await page.click("Mars (copy)");
      await settled("--c-card", "255 232 220");
      await page.click("Delete this theme…");
      await page.click("Keep it");
      await page.click("Delete this theme…");
      await page.click("Delete the theme");
      await settled("--c-card", "21 29 46");
      let now = await kept();
      same([now.theme, now.own.map((one) => one.name)], ["cyber", ["Mars"]], "what is kept");
      await page.click("Mars");
      await page.click("Edit this theme");
      await page.text("// Edit a theme");
      await page.click("Back to the settings");
      await page.click("Delete this theme…");
      await page.click("Delete the theme");
      await settled("--c-card", "21 29 46");
      now = await kept();
      same([now.theme, now.own], ["cyber", []], "what is kept in the end");
      await page.click("Close settings");
    },
  };
};
