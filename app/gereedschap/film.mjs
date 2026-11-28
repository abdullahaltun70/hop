// Neemt de beweging op: klikt door de proefstand op gewone snelheid en maakt er een mp4 van.
//
// Gebruik: eerst de proefserver (npm run dev, of vite --port 5330), dan
//   HOP_PLAYWRIGHT=<map van Playwright> node gereedschap/film.mjs proef     -> proefbeeld/animatie-proef.mp4
//   HOP_PLAYWRIGHT=<map van Playwright> node gereedschap/film.mjs verloop   -> proefbeeld/animatie-verloop.mp4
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
