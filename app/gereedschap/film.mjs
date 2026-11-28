// Neemt de beweging op: klikt door de proefstand op gewone snelheid en maakt er een mp4 van.
//
// Gebruik: eerst de proefserver (npm run dev, of vite --port 5330), dan
//   HOP_PLAYWRIGHT=<map van Playwright> node gereedschap/film.mjs welkom    -> proefbeeld/animatie-welkom.mp4
//   HOP_PLAYWRIGHT=<map van Playwright> node gereedschap/film.mjs proef     -> proefbeeld/animatie-proef.mp4
//   HOP_PLAYWRIGHT=<map van Playwright> node gereedschap/film.mjs verloop   -> proefbeeld/animatie-verloop.mp4
//   HOP_PLAYWRIGHT=<map van Playwright> node gereedschap/film.mjs bijwerken -> proefbeeld/animatie-bijwerken.mp4
// HOP_BASIS is het adres van de proefserver (standaard http://localhost:5310/), HOP_FFMPEG het pad
// naar ffmpeg (standaard "ffmpeg"). Een derde woord "rustig" neemt op met minder beweging.

import { createRequire } from "node:module";
import { mkdirSync, mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.HOP_PLAYWRIGHT ?? "playwright");

const basis = process.env.HOP_BASIS ?? "http://localhost:5310/";
const ffmpeg = process.env.HOP_FFMPEG ?? "ffmpeg";
const welke = process.argv[2] ?? "proef";
const rustig = process.argv[3] === "rustig";
const uit = new URL("../proefbeeld/", import.meta.url).pathname;
mkdirSync(uit, { recursive: true });

const f = (focus) => `[data-focus="${focus}"]`;

const films = {
  // Welkom: het oude apparaat is vol, het nieuwe leeg; de doos pakt kopieën in, springt over en
  // vult het nieuwe scherm. Eén hele ronde, tot en met het begin van de volgende.
  async welkom(page) {
    await page.goto(`${basis}?toegang=ja&taal=nl`);
    await page.waitForSelector("#scherm h1");
    await page.waitForTimeout(10900);
  },

  // Drie momenten: de hop op Welkom, de dozen die binnenkomen, en Klaar.
  async proef(page) {
    await page.goto(`${basis}?toegang=ja&taal=nl`);
    await page.waitForSelector("#scherm h1");
    await page.waitForTimeout(6400);
    await page.click(f("rol:oud"));
    await page.waitForSelector(".groepen", { timeout: 20000 });
    await page.waitForTimeout(3200);
    await page.goto(`${basis}?rol=nieuw&scherm=klaar&tempo=0.02&taal=nl`);
    await page.waitForSelector("#scherm[data-scherm=klaar] h1");
    await page.waitForTimeout(4200);
  },

  // Het hele verloop: eerst het oude apparaat, dan het nieuwe. Het nagemaakte werk loopt sneller
  // (?tempo), de beweging van het scherm is op gewone snelheid.
  async verloop(page) {
    const scherm = (naam) => page.waitForSelector(`#scherm[data-scherm="${naam}"] h1`, { timeout: 30000 });
    const klik = (focus) => page.click(`:is(#scherm, #voet, .titelbalk, dialog) ${f(focus)}`);
    const even = (ms) => page.waitForTimeout(ms);

    // ── Oud apparaat ──
    await page.goto(`${basis}?toegang=ja&tempo=0.3&taal=nl`);
    await page.waitForSelector("#scherm h1");
    await even(3500);
    await klik("rol:oud");
    await page.waitForSelector(".groepen", { timeout: 30000 });
    await even(1700);
    await klik("g:browsers");
    await even(900);
    await page.click('.groep[data-sleutel="browsers"] .rij .schakelaar');
    await even(550);
    await page.click('.groep[data-sleutel="browsers"] .rij .schakelaar');
    await even(550);
    await klik("g:browsers");
    await even(650);
    await klik("verder");
    await scherm("route");
    await page.waitForSelector(f("ontvanger:o1"));
    await even(900);
    await klik("ontvanger:o1");
    await scherm("code");
    await even(500);
    await page.click(f("cijfer:0"));
    await page.keyboard.type("428613", { delay: 120 });
    await even(450);
    await klik("verder");
    await scherm("voorbereiden");
    await even(800);
    await klik("sluit-apps");
    await page.waitForSelector("#scherm .melding.goed");
    await even(600);
    await klik("start");
    await scherm("versturen");
    await scherm("verzonden");
    await even(2300);

    // ── Nieuw apparaat ──
    await page.goto(`${basis}?tempo=0.5&taal=nl`);
    await page.waitForSelector("#scherm h1");
    await even(900);
    await klik("rol:nieuw");
    await scherm("ontvangen");
    await scherm("binnenkomen");
    await scherm("watkomt");
    await page.waitForSelector(".groepen");
    await even(1300);
    await klik("sluit-apps");
    await page.waitForSelector("#scherm .melding.goed");
    await even(500);
    await klik("zet-neer");
    await scherm("neerzetten");
    await scherm("klaar");
    await even(4300);
  },

  // Bijwerken: het pilletje, wat er nieuw is, ophalen, opnieuw openen, "Bijgewerkt", en Over Hop.
  async bijwerken(page) {
    const even = (ms) => page.waitForTimeout(ms);
    await page.goto(`${basis}?update=ja&taal=nl`);
    await page.waitForSelector("#scherm h1");
    await page.waitForSelector("#nieuwpil:not([hidden])");
    await even(1500);
    await page.click("#nieuwpil");
    await page.waitForSelector("dialog.paneel.update[open]");
    await even(2400);
    await page.click(f("update-nu"));
    await page.waitForURL(/update=klaar/, { timeout: 20000 });
    await page.waitForSelector("dialog.paneel.bijgewerkt[open]");
    await even(2600);
    await page.click(f("bijgewerkt-klaar"));
    await even(700);
    await page.click("#overknop");
    await page.waitForSelector("dialog.paneel.over[open]");
    await even(1200);
    await page.click(f("zoek-update"));
    await even(1900);
    await page.click(f("paneel-klaar"));
    await even(600);
  },
};

const map = mkdtempSync(join(tmpdir(), "hop-film-"));
const browser = await chromium.launch({ channel: "chrome", headless: true });
const context = await browser.newContext({
  viewport: { width: 980, height: 700 },
  locale: "nl-NL",
  colorScheme: "light",
  reducedMotion: rustig ? "reduce" : "no-preference",
  recordVideo: { dir: map, size: { width: 980, height: 700 } },
});
const page = await context.newPage();
const fouten = [];
page.on("console", (m) => m.type() === "error" && fouten.push(m.text()));
page.on("pageerror", (e) => fouten.push(e.message));
const film = films[welke];
if (!film) throw new Error(`Onbekende film: ${welke}`);
await film(page);
await context.close();
await browser.close();

const webm = readdirSync(map).find((n) => n.endsWith(".webm"));
if (!webm) throw new Error("Geen opname gevonden");
const doel = `${uit}animatie-${welke}${rustig ? "-rustig" : ""}.mp4`;
execFileSync(ffmpeg, ["-y", "-loglevel", "error", "-ss", "0.25", "-i", join(map, webm), "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "21", "-preset", "slow", "-movflags", "+faststart", "-an", doel]);
console.log(doel);
console.log(fouten.length ? `FOUTEN:\n${fouten.join("\n")}` : "geen console-fouten");
if (fouten.length) process.exitCode = 1;
