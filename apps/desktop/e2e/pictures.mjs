import { OTHER } from "./words.mjs";

/** Pictures of a screen, wide and narrow; buttons must not be wider than their place. */
export function inPictures(page, shot) {
  const size = (width, height) =>
    page.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  return async (name) => {
    for (const [kind, width] of [["wide", 1280], ["narrow", 800]]) {
      await size(width, 1400);
      await shot(`${OTHER}-${name}-${kind}`);
      const cut = await page.evaluate(() =>
        [...document.querySelectorAll("button, label, p, h2, h3, td, span")]
          .filter((e) => e.offsetParent && e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== "inline" && !e.closest(".sr-only, .truncate, .overflow-x-auto"))
          .map((e) => e.innerText.trim().slice(0, 80)));
      // What is chosen, and what an empty field says, must have room too.
      cut.push(...await page.evaluate(() => {
        const pen = document.createElement("canvas").getContext("2d");
        return [...document.querySelectorAll("select, input[type=text], input:not([type])")].filter((e) => e.offsetParent).flatMap((e) => {
          const style = getComputedStyle(e);
          pen.font = style.font;
          const text = e.tagName === "SELECT" ? (e.selectedOptions[0]?.text ?? "") : e.value || e.placeholder;
          const room = e.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
          return pen.measureText(text).width > room + 1 ? [`${text} (${Math.round(pen.measureText(text).width - room)} pixels)`] : [];
        });
      }));
      const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      if (wide > 0) throw new Error(`${name}, ${kind}: the page is ${wide} pixels too wide`);
      if (cut.length) throw new Error(`Too long in ${name}, ${kind}:\n${cut.join("\n")}`);
    }
    await page.send("Emulation.clearDeviceMetricsOverride");
  };
}
