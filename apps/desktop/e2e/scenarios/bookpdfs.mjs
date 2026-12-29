import { mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { writePdf } from "../pdf.mjs";

export default ({ page, shot, newCampaign, temp }) => {
  const ask = (cmd, args) => page.evaluate((cmd, args) => window.__TAURI_INTERNALS__.invoke(cmd, args), cmd, args);
  const ABOUT = "What the book says about ";

  const same = (what, is, wanted) => {
    if (is !== wanted) throw new Error(`${what}: ${is}, not ${wanted}`);
  };
  /** The next folder that is asked for. */
  const willChoose = (path) =>
    page.evaluate((path) => {
      const tauri = window.__TAURI_INTERNALS__;
      tauri.asked ??= tauri.invoke;
      tauri.invoke = async (cmd, args) => (cmd.startsWith("plugin:dialog|") ? path : tauri.asked(cmd, args));
    }, path);
  /** What the page that is on the screen says. */
  const reads = (what, wanted) =>
    page.until(what, (wanted) => {
      const layer = document.querySelector("dialog.book-reader .book-page-text");
      return !!layer && layer.innerText.includes(wanted);
    }, wanted);
  const shows = (number) => page.until(`page ${number}`, (n) => document.querySelector('dialog.book-reader input[aria-label="Page"]')?.value === n, String(number));
  /** Whether something is drawn, not only an empty page. */
  const drawn = () =>
    page.until("the page to be drawn", () => {
      const canvas = document.querySelector("dialog.book-reader canvas");
      const { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
      let dark = 0;
      for (let i = 0; i < data.length; i += 4) if (data[i + 3] > 0 && data[i] < 100) dark++;
      return dark > 50;
    });
  const readerGone = () => page.until("the book to close", () => !document.querySelector("dialog.book-reader"));

  /** Finds something with a page on the screen of qualities, and gives a folder where its book is.
   * `ahead`: pages before page 1. */
  async function begin(edition, tab, { ahead, first, numbers }) {
    await newCampaign(edition);
    // A scenario that failed can have left one.
    await ask("set_book_folder", { folder: null });
    await page.click("Start Building");
    await page.click(tab);
    await page.until("something to choose", () => {
      const select = [...document.querySelectorAll("select")].find((s) => s.options.length > 20);
      if (!select) return false;
      const one = [...select.options].findIndex((o) => o.value !== "" && !o.disabled);
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(select, select.options[one].value);
      select.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    const label = await page.until("something from a book", (about) => {
      const one = [...document.querySelectorAll("button[aria-label]")].find((b) => b.getAttribute("aria-label").startsWith(about));
      return one?.getAttribute("aria-label");
    }, ABOUT);
    await page.click(label);
    await page.text("Choose the folder with your books…");
    const [name, where] = await page.evaluate(() => {
      const one = document.querySelector('[role="dialog"] section');
      return [one.querySelector("h3").innerText, one.querySelector("p").innerText];
    });
    const [, title, number] = /^(.*), p\. (\d+)/.exec(where);
    const printed = Number(number);
    const folder = join(temp, `books-${edition}`);
    rmSync(folder, { recursive: true, force: true });
    mkdirSync(join(folder, "more"), { recursive: true });
    const file = `${edition} ${title.replace(/[/:]/g, " ")}.pdf`;
    const pages = Array.from({ length: printed + ahead + 6 }, (_, i) => {
      const lines = [{ y: 400, say: "4", signs: true }, { y: 700, say: `Leaf ${i + 1} of the goose` }];
      if (numbers && i + 1 > ahead) lines.push({ y: 30, x: 300, say: String(i + 1 - ahead) });
      if (i + 1 === printed + ahead) lines.push({ y: 600, size: 20, say: name.toUpperCase() });
      if (i + 1 === printed + ahead + 3) lines.push({ y: 500, say: "The rare honk-" }, { y: 480, say: "marked feather" });
      return lines;
    });
    writePdf(join(folder, "more", file), pages, { first });
    writePdf(join(folder, "Pond songs.pdf"), [[{ y: 700, say: "Song of the pond" }]]);
    await willChoose(folder);
    return { name, printed, file, folder, title };
  }

  async function choose() {
    await page.click("Choose the folder with your books…");
    await page.text("Your books");
    await page.click("Choose the folder with your books…", 1);
    await page.text("1 of ");
  }

  async function forget() {
    await ask("set_book_folder", { folder: null });
  }

  return {
    async "Book PDFs: SR4 opens at the page by its labels, and is searched"() {
      const { printed } = await begin("SR4", "Qualities", { ahead: 2, first: 2, numbers: false });
      await choose();
      await shot("books-list");
      await page.click("Close", 1);
      await page.click(`Open the book at p. ${printed}`);
      await reads("the page", `Leaf ${printed + 2} `);
      await shows(printed);
      await drawn();
      await page.until("the name to be marked", () => document.querySelector(".book-page-text .found"));
      await shot("books-reader");
      await page.until("a font of the app", () => performance.getEntriesByType("resource").some((r) => /FoxitDingbats/.test(r.name) && r.responseStatus === 200));
      await page.click("Next page");
      await reads("the next page", `Leaf ${printed + 3} `);
      await page.click("Larger");
      await page.fill("Find in this book", "honkmarked feather");
      await page.click("Find next");
      // Over the end of a line, whose hyphen is only that.
      await shows(printed + 3);
      await page.until("both lines to be marked", () => document.querySelectorAll(".book-page-text .found").length === 2);
      await page.click("Find next");
      await page.text("Only on this page");
      await page.fill("Find in this book", "Duck");
      await page.click("Find next");
      await page.text("Not in this book");
      await page.click("Close the book");
      await readerGone();
      // Nothing of the book is kept.
      const kept = await page.evaluate(() => JSON.stringify({ ...localStorage }));
      if (kept.includes("goose") || kept.includes("books-SR4")) throw new Error("Something of the books is kept");
      await forget();
    },

    async "Book PDFs: SR5 finds the printed numbers, and other PDFs can be read"() {
      const { printed, file, title } = await begin("SR5", "Qualities", { ahead: 1, numbers: true });
      await choose();
      await page.click("Close", 1);
      await page.click(`Open the book at p. ${printed}`);
      await reads("the page", `Leaf ${printed + 1} `);
      await shows(printed);
      const opened = await ask("open_book", { file: `more/${file}` });
      same("what was worked out", opened.ahead, 1);
      await page.click("Close the book");
      await readerGone();
      await page.click("Close");
      // From the settings, without anything that is asked about.
      await page.click("← Back");
      await page.click("Open settings");
      await page.click("Your books…");
      await page.text("1 other PDF in the folder");
      await page.evaluate(() => { for (const one of document.querySelectorAll("dialog details")) one.open = true; });
      await page.click("Open Pond songs.pdf");
      await reads("the other PDF", "Song of the pond");
      await page.click("Close the book");
      await readerGone();
      // It isn't this one after all, and then it is.
      await page.click(`Choose the PDF of ${title}`);
      await page.select("Pond songs.pdf");
      await page.until("it to be kept", () => document.querySelector("dialog li span[title]")?.title === "Pond songs.pdf");
      await page.click(`Open ${title}`);
      await reads("the one that was chosen", "Song of the pond");
      await page.click("Close the book");
      await readerGone();
      await page.select("What the app finds");
      await page.text(file);
      await page.click("Forget the folder");
      await page.until("the list to be gone", () => !document.body.innerText.includes("other PDF in the folder"));
      await page.click("Close");
    },

    async "Book PDFs: SR6 without any page numbers is put right by hand, and a file that is gone is told"() {
      const { printed, folder, file } = await begin("SR6", "Qualities", { ahead: 3, numbers: false });
      await choose();
      await page.click("Close", 1);
      await page.click(`Open the book at p. ${printed}`);
      await reads("the page by its count", `Leaf ${printed} `);
      await page.text("The app can't tell the printed page numbers of this book.");
      await page.click("Wrong number?");
      await page.until("the number to be entered", (v) => {
        const input = document.querySelector('input[aria-label="Printed on this page:"]');
        if (!input) return false;
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, v);
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return true;
      }, String(printed - 3));
      await page.click("Correct it");
      await shows(printed - 3);
      await page.click("Close the book");
      await readerGone();
      await page.click(`Open the book at p. ${printed}`);
      await reads("the right page", `Leaf ${printed + 3} `);
      await shows(printed);
      await page.click("Close the book");
      await readerGone();
      rmSync(join(folder, "more", file));
      await page.click(`Open the book at p. ${printed}`);
      await page.text("Can't read ");
      await page.click("Close the book");
      await readerGone();
      await forget();
    },
  };
};
