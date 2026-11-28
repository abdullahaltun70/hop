// Tekent public/pictogram.svg als png van 1024 bij 1024, als bron voor `tauri icon`.
// Gebruik: node gereedschap/pictogram.mjs <uitvoer.png>, daarna
//          ./node_modules/.bin/tauri icon <uitvoer.png> -o src-tauri/icons
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
const require = createRequire(import.meta.url);
const { chromium } = require("/Users/prive/.npm/_npx/9833c18b2d85bc59/node_modules/playwright");

const svg = readFileSync(new URL("../public/pictogram.svg", import.meta.url), "utf8");
const uit = process.argv[2] ?? "pictogram.png";
const browser = await chromium.launch({ channel: "chrome", headless: true });
const page = await browser.newPage({ viewport: { width: 1024, height: 1024 }, deviceScaleFactor: 1 });
await page.setContent(`<style>html,body{margin:0;background:transparent}svg{display:block;width:1024px;height:1024px}</style>${svg}`);
await page.screenshot({ path: uit, omitBackground: true });
await browser.close();
console.log(uit);
