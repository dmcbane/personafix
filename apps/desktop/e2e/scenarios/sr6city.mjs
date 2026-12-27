// Runs on the reader's own game data: qualities are picked by what they do, and none is named here.
import { spend } from "./sr6char.mjs";

const select = (page, label, value) =>
  page.until(`"${value}" in "${label}"`, (l, v) => {
    const found = document.querySelector(`select[aria-label="${l}"]`);
    if (![...(found?.options ?? [])].some((o) => o.value === v)) return false;
    Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(found, v);
    found.dispatchEvent(new Event("change", { bubbles: true }));
    return true;
  }, label, value);

const add = async (page, q, about) => {
  await select(page, "Quality", q.id);
  if (about) await page.fill("Which one? (contact)", about);
  await page.click("Add quality");
  await page.until(`${q.name} on the list`, (l) => !!document.querySelector(`button[aria-label="${l}"]`), `Remove ${q.name}`);
};

export default ({ page, shot, newCampaign }) => ({
  async "SR6 city qualities: they bring a contact, a language and a point of Body"() {
    await newCampaign("SR6");
    await page.fill("Character name", "Loc");
    await page.click("Start Building");
    await page.text("Each letter is used once");
    const found = await page.evaluate(async () => {
      const { offers } = await window.__TAURI_INTERNALS__.invoke("list_sr6_qualities");
      const own = offers.map((o) => ({ ...o.quality, prices: o.prices, arts: o.quality.data?.arts ?? {} }));
      const find = (fits) => own.find((q) => fits(q.arts));
      return {
        contact: find((a) => a.contact), raises: find((a) => a.raisesConnection),
        language: find((a) => a.knowledge?.some((k) => k.native)), body: find((a) => a.attributes?.body === 1),
      };
    });
    await page.click("Contacts");
    await page.fill("Contact name", "Bo");
    await page.click("Add Contact");
    await page.text("Contacts: 2/6");

    await page.click("Qualities");
    await add(page, found.contact);
    await add(page, found.raises, "Bo");
    await add(page, found.language);
    await add(page, found.body);
    await shot("sr6city-qualities");

    await page.click("Contacts");
    const { contact } = found.contact.arts;
    const paid = found.contact.prices[0].label;
    await page.text(`CON ${contact.connectionByOption[paid]}`);
    await page.text("comes with a quality");
    // One of its own, and what the quality adds to it.
    const raised = 1 + Object.values(found.raises.arts.raisesConnection)[0];
    await page.text(`CON ${raised}`);
    await page.text("Contacts: 2/6");
    await shot("sr6city-contacts");

    await page.click("Skills");
    await page.text(found.language.arts.knowledge.find((k) => k.native).name);
    await page.text("comes with a quality");
    await page.click("Attributes");
    await page.until("a second point of Body that cost nothing", () => /body\s*2\s*\/\d+/i.test(document.body.innerText));
    await page.text("Attr: 0/");
    await shot("sr6city-attributes");

    // Without the quality, they go again.
    await page.click("Qualities");
    await page.click(`Remove ${found.body.name}`);
    await page.click(`Remove ${found.contact.name}`);
    await page.click("Attributes");
    await page.until("one point of Body", () => /body\s*1\s*\/\d+/i.test(document.body.innerText));
    await page.click("Contacts");
    await page.until("the contact gone", (n) => !document.body.innerText.includes(n), contact.name);

    await page.click("Gear");
    await spend(page);
    await page.click("Save Character");
    await page.text("// Derived Stats");
  },
});
