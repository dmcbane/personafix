import { spend } from "./sr6char.mjs";

/** Opens the box about things that are hard to get, once something is on offer. */
const haggle = (page) =>
  page.until("the box about prices", () => {
    const box = document.querySelector("[data-trade]");
    if (box) box.open = true;
    return !!box;
  });

/** Brings the shop into the picture. */
const show = (page) =>
  page.until("the shop", () => {
    const title = [...document.querySelectorAll("button")].find((b) => b.innerText.startsWith("// Belongings"));
    title?.scrollIntoView();
    return !!title;
  });

export default ({ page, shot, newCampaign }) => ({
  async "SR5 trade: more money for more dice, and a contact who buys"() {
    await newCampaign("SR5");
    await page.click("Start Building");
    await page.click("275,000¥");
    await page.click("Contacts");
    await page.fill("Contact name", "Finn");
    await page.click("Raise Loyalty");
    await page.click("Add Contact");
    await page.click("Save Character");
    await page.click("// Belongings");
    await page.click("Gear");
    await page.select("Meta Link");
    await page.text("Cost: 100¥");
    await haggle(page);
    await page.click("Raise More money, by 25 %");
    await page.click("Raise More money, by 25 %");
    await page.text("50 % on top: 150¥");
    await page.text("Delivery: hours: 6");
    await show(page);
    await shot("trade-buy-sr5");
    await page.click("Add");
    await page.click("Remove Meta Link");
    await page.text("List price 100¥");
    await page.text("25 %: 25¥");
    await page.select("Finn: Connection 2, Loyalty 3");
    await page.click("15 %: 15¥");
    await show(page);
    await shot("trade-sell-sr5");
    await page.click("Remove", 0);
    await page.click("// Accounts");
    await page.text("Sold");
    await page.text("-150");
    await shot("trade-accounts-sr5");
  },

  async "SR6 trade: a contact finds more for more, and heat keeps the price down"() {
    await newCampaign("SR6");
    await page.click("Start Building");
    await page.click("Gear");
    await spend(page);
    await page.click("Contacts");
    await page.fill("Contact name", "Finn");
    await page.click("Add Contact");
    await page.click("Save Character");
    await page.text("// Derived Stats");
    await page.click("// Belongings");
    await page.click("Gear");
    await page.until("something to buy", () => {
      const list = [...document.querySelectorAll("select")].find((s) => s.options[0]?.text.startsWith("Choose from") && s.options.length > 1);
      if (!list) return false;
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value").set.call(list, list.options[1].value);
      list.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    });
    await haggle(page);
    await page.select("Finn: Connection 1, Loyalty 1");
    await page.click("Raise Heat");
    await page.click("Raise Heat");
    await page.text("% on top: ");
    await page.until("the hurry", () => {
      const box = [...document.querySelectorAll("[data-trade] label")].find((l) => l.innerText.includes("Within the hour"));
      box?.querySelector("input").click();
      return !!box;
    });
    await page.text("They roll 2 dice against");
    await page.text("20 % on top: ");
    await show(page);
    await shot("trade-buy-sr6");
  },
});
