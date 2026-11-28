// Maakt het proefbeeld: drie schermen, licht en donker. Vraagt een draaiende proefserver op 5310.
import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.HOP_PLAYWRIGHT ?? "playwright");

const uit = new URL("../proefbeeld/", import.meta.url).pathname;
mkdirSync(uit, { recursive: true });
const basis = process.env.HOP_BASIS ?? "http://localhost:5310/";
const schermen = [
  ["1-welkom", "?snel=1", null],
  ["2-overzicht", "?rol=oud&toegang=ja&snel=1", "open-apps"],
  ["3-klaar", "?rol=nieuw&scherm=klaar&snel=1", null],
];

const browser = await chromium.launch({ channel: "chrome", headless: true });
const fouten = [];
for (const thema of ["licht", "donker"]) {
  const context = await browser.newContext({ viewport: { width: 980, height: 700 }, deviceScaleFactor: 2, locale: "nl-NL", colorScheme: thema === "donker" ? "dark" : "light" });
  const page = await context.newPage();
  page.on("console", (m) => m.type() === "error" && fouten.push(`${thema}: ${m.text()}`));
  page.on("pageerror", (e) => fouten.push(`${thema}: ${e.message}`));
  for (const [naam, vraag, actie] of schermen) {
    await page.goto(basis + vraag);
    await page.waitForSelector("#scherm h1");
    if (naam === "2-overzicht") await page.waitForSelector(".groepen");
    await page.waitForTimeout(500);
    await page.screenshot({ path: `${uit}${naam}-${thema}.png` });
    if (actie === "open-apps") {
      await page.click('[data-focus="g:apps"]');
      await page.waitForTimeout(350);
      await page.screenshot({ path: `${uit}${naam}-open-${thema}.png` });
    }
  }
  await context.close();
}
await browser.close();
console.log(fouten.length ? `FOUTEN:\n${fouten.join("\n")}` : "geen console-fouten");
