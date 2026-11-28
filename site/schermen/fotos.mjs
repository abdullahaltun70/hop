// Maakt schermfoto's van de site en loopt de pagina na: consolefouten, mislukte bestanden,
// ankers zonder doel en tekst die buiten beeld loopt.
//
// Gebruik: eerst in site/publiek een server op poort 5320 (python3 -m http.server 5320), dan
//   HOP_PLAYWRIGHT=/pad/naar/playwright/index.mjs node site/schermen/fotos.mjs [alles|pagina|delen|beelden]
// "pagina" maakt de acht hele pagina's, "delen" maakt uitsneden op schermhoogte (scherper, om na
// te kijken), "beelden" maakt het deelbeeld en de pictogrammen in site/publiek/beeld.

import { mkdirSync } from "node:fs";

const { chromium } = await import(process.env.HOP_PLAYWRIGHT ?? "playwright");
const hier = new URL("./", import.meta.url).pathname;
const publiek = new URL("../publiek/", import.meta.url).pathname;
const basis = process.env.HOP_SITE ?? "http://localhost:5320/";
const wat = process.argv[2] ?? "alles";
const iphone =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";

const fouten = [];
const browser = await chromium.launch({ channel: "chrome", headless: true });

async function open(maat, taal, thema, extra = "", breedte = 0) {
  const telefoon = maat === "telefoon";
  const context = await browser.newContext({
    viewport: telefoon ? { width: breedte || 390, height: 844 } : { width: breedte || 1440, height: 900 },
    deviceScaleFactor: telefoon ? 2 : 1,
    isMobile: telefoon,
    hasTouch: telefoon,
    userAgent: telefoon ? iphone : undefined,
    locale: "nl-NL",
    colorScheme: thema === "donker" ? "dark" : "light",
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  const naam = `${maat}-${taal}-${thema}${breedte ? `-${breedte}` : ""}`;
  page.on("console", (m) => m.type() === "error" && fouten.push(`${naam}: console: ${m.text()}`));
  page.on("pageerror", (e) => fouten.push(`${naam}: fout: ${e.message}`));
  page.on("response", (r) => {
    if (r.status() >= 400 && !r.url().includes("/download/")) fouten.push(`${naam}: ${r.status()} ${r.url()}`);
  });
  await page.goto(`${basis}?taal=${taal}${extra}`);
  await page.evaluate(() => document.fonts.ready);
  // Luie beelden laden en tekenen pas in de buurt van het venster: alles laden, uitpakken, en
  // één keer naar beneden en terug.
  await page.evaluate(async () => {
    for (const img of document.querySelectorAll("img[loading=lazy]")) img.loading = "eager";
    await Promise.all([...document.images].map((i) => i.decode().catch(() => undefined)));
    const stap = window.innerHeight;
    for (let y = 0; y < document.documentElement.scrollHeight; y += stap) {
      window.scrollTo(0, y);
      await new Promise((r) => setTimeout(r, 60));
    }
    window.scrollTo(0, 0);
  });
  await page.waitForTimeout(250);
  return { context, page, naam };
}

async function loopNa(page, naam) {
  const uitkomst = await page.evaluate(() => {
    const mis = [];
    for (const a of document.querySelectorAll('a[href^="#"]')) {
      const doel = a.getAttribute("href").slice(1);
      if (doel && !document.getElementById(doel)) mis.push(`anker zonder doel: #${doel}`);
    }
    const breed = document.documentElement.clientWidth;
    if (document.documentElement.scrollWidth > breed) mis.push(`pagina is breder dan het venster: ${document.documentElement.scrollWidth} > ${breed}`);
    for (const el of document.querySelectorAll("main *, header *, footer *")) {
      if (el.closest("svg") || !el.getClientRects().length) continue;
      const r = el.getBoundingClientRect();
      if (r.width && (r.right > breed + 1 || r.left < -1)) mis.push(`buiten beeld: ${el.tagName.toLowerCase()}.${el.className} "${(el.textContent || "").trim().slice(0, 40)}"`);
      if (el.children.length === 0 && el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).display !== "inline") mis.push(`afgekapt: ${el.tagName.toLowerCase()}.${el.className} "${(el.textContent || "").trim().slice(0, 40)}"`);
    }
    for (const img of document.images) if (!img.naturalWidth) mis.push(`beeld laadt niet: ${img.currentSrc || img.src}`);
    return mis;
  });
  for (const u of new Set(uitkomst)) fouten.push(`${naam}: ${u}`);
}

if (wat === "alles" || wat === "pagina" || wat === "delen") {
  for (const maat of ["desktop", "telefoon"]) {
    for (const taal of ["nl", "en"]) {
      for (const thema of ["licht", "donker"]) {
        const { context, page, naam } = await open(maat, taal, thema);
        await loopNa(page, naam);
        if (wat !== "delen") {
          // Een hele pagina op dubbele dichtheid wordt te hoog; de telefoon gaat daarom op enkele dichtheid.
          await page.screenshot({ path: `${hier}${naam}.png`, fullPage: true, scale: "css" });
        }
        if (wat !== "pagina") {
          mkdirSync(`${hier}delen`, { recursive: true });
          const hoogte = await page.evaluate(() => document.documentElement.scrollHeight);
          const stap = page.viewportSize().height;
          for (let y = 0, n = 1; y < hoogte; y += stap, n += 1) {
            await page.evaluate((top) => window.scrollTo(0, top), y);
            await page.waitForTimeout(80);
            await page.screenshot({ path: `${hier}delen/${naam}-${String(n).padStart(2, "0")}.png` });
          }
        }
        await context.close();
      }
    }
  }
  // Tussenmaten: alleen nalopen, geen foto.
  for (const [maat, breedte] of [["telefoon", 360], ["desktop", 768], ["desktop", 1024], ["desktop", 1280]]) {
    for (const taal of ["nl", "en"]) {
      const { context, page, naam } = await open(maat, taal, "licht", "", breedte);
      await loopNa(page, naam);
      if (process.env.HOP_TUSSENFOTO) await page.screenshot({ path: `${process.env.HOP_TUSSENFOTO}/${naam}.png`, fullPage: true, scale: "css" });
      await context.close();
    }
  }
  // De andere systemen, alleen het bovenste deel.
  for (const os of ["windows", "anders"]) {
    const { context, page } = await open("desktop", "nl", "licht", `&os=${os}`);
    await page.screenshot({ path: `${hier}desktop-nl-licht-${os}.png` });
    await context.close();
  }
}

if (wat === "beelden") {
  mkdirSync(`${publiek}beeld`, { recursive: true });
  // Het deelbeeld: de naam, de zin en het toneel van de pagina zelf.
  const { context, page } = await open("desktop", "nl", "licht", "&os=mac");
  await page.setViewportSize({ width: 1200, height: 630 });
  await page.evaluate(() => {
    const toneel = document.querySelector(".toneel-beeld svg").outerHTML;
    const merk = document.querySelector(".merk svg").outerHTML;
    document.body.innerHTML = `
      <div style="width:1200px;height:630px;padding:44px 72px 0;background:var(--grond);overflow:hidden">
        <div style="display:flex;align-items:center;gap:14px;font-family:var(--kop);font-weight:700;font-size:44px;line-height:1">
          <span style="width:52px;height:52px;display:block">${merk}</span>Hop
          <span style="margin-left:auto;font-family:var(--lees);font-size:25px;font-weight:600;color:var(--inkt-zacht)">Gratis voor Mac en Windows</span>
        </div>
        <h1 style="margin-top:26px;font-size:53px;letter-spacing:-0.02em;white-space:nowrap">Alles van je oude computer naar je nieuwe.</h1>
        <div class="toneel" style="max-width:none;width:1056px;margin:34px 0 0;border-radius:32px 32px 0 0;border-bottom:0">
          <div class="toneel-beeld" style="padding-top:44px">${toneel}</div>
        </div>
      </div>`;
    document.querySelector(".merk")?.remove();
    for (const svg of document.querySelectorAll("body > div > div:first-child svg")) svg.style.cssText = "width:52px;height:52px";
  });
  await page.waitForTimeout(200);
  await page.screenshot({ path: `${publiek}beeld/deel.png` });
  await context.close();

  // De pictogrammen, uit het pictogram van de app.
  const klein = await browser.newContext({ viewport: { width: 180, height: 180 }, deviceScaleFactor: 1 });
  const p = await klein.newPage();
  for (const [maat, vol] of [[48, false], [180, true]]) {
    await p.setViewportSize({ width: maat, height: maat });
    // Het pictogram heeft rondom lucht; voor de kleine maat en voor iOS vult het vlak het hele beeld.
    const venster = vol ? "100 100 824 824" : "76 76 872 872";
    await p.goto(`${basis}favicon.svg`);
    await p.evaluate((v) => {
      const svg = document.documentElement;
      svg.setAttribute("viewBox", v);
      svg.setAttribute("width", "100%");
      svg.setAttribute("height", "100%");
    }, venster);
    if (vol) await p.evaluate(() => document.querySelector("rect").setAttribute("rx", "0"));
    await p.screenshot({ path: `${publiek}beeld/icoon-${maat}.png`, omitBackground: true });
  }
  await klein.close();
}

await browser.close();
if (fouten.length) {
  console.log(`FOUTEN (${fouten.length}):\n${[...new Set(fouten)].join("\n")}`);
  process.exit(1);
}
console.log("Klaar, zonder fouten.");
