// Doorloopt het hele verloop in de proefstand en maakt schermfoto's van elk scherm.
// Dit is tegelijk de proef op de som: elke stap wordt echt aangeklikt, en een fout in de
// console laat het script mislukken.
//
// Gebruik: eerst `npm run dev` (poort 5310), dan `npm run schermen`.
// Playwright zit niet in package.json: zet HOP_PLAYWRIGHT op de map van een bestaande Playwright
// (met Chrome op het systeem), of installeer het los.
// Met een naam erachter draait alleen dat verloop: `node gereedschap/schermen.mjs klaar`.

import { createRequire } from "node:module";
import { mkdirSync } from "node:fs";
const require = createRequire(import.meta.url);
const { chromium } = require(process.env.HOP_PLAYWRIGHT ?? "playwright");

const uit = new URL("../schermen/", import.meta.url).pathname;
mkdirSync(uit, { recursive: true });
const basis = process.env.HOP_BASIS ?? "http://localhost:5310/";
const alleen = process.argv[2] && process.argv[2] !== "alles" ? process.argv[2] : null;
const alleenVariant = process.argv[3] ?? null; // bijvoorbeeld "licht-nl"
const mislukt = process.env.HOP_MISLUKT ?? "/private/tmp/";

// Welke foto's in het Engels en bij een smal venster bewaard worden (de rest wordt wel doorlopen).
const ENGELS = new Set(["31-over-hop", "33-update", "34-bijgewerkt", "01-welkom", "04-overzicht", "05-overzicht-open", "07-route", "08-code", "10-versturen", "20-ontvangen", "22-watkomt", "23-neerzetten", "24-klaar"]);
const SMAL = new Set(["31-over-hop", "32-nieuwe-versie", "33-update", "01-welkom", "04-overzicht", "05-overzicht-open", "07-route", "08-code", "10-versturen", "12-versturen-internet", "20-ontvangen", "22-watkomt", "23-neerzetten", "24-klaar"]);

const varianten = [
  { naam: "licht-nl", thema: "licht", taal: "nl", breed: 980, hoog: 700, filter: null },
  { naam: "donker-nl", thema: "donker", taal: "nl", breed: 980, hoog: 700, filter: null },
  { naam: "licht-en", thema: "licht", taal: "en", breed: 980, hoog: 700, filter: ENGELS },
  { naam: "smal-nl", thema: "licht", taal: "nl", breed: 720, hoog: 620, filter: SMAL },
];

const fouten = [];
let gemaakt = 0;

function hulp(page, variant) {
  const f = (focus) => `[data-focus="${focus}"]`;
  return {
    async open(vraag) {
      const scheiding = vraag.includes("?") ? "&" : "?";
      await page.goto(`${basis}${vraag}${scheiding}taal=${variant.taal}`);
      await page.waitForSelector("#scherm h1");
    },
    async scherm(naam) {
      await page.waitForSelector(`#scherm[data-scherm="${naam}"] h1`, { timeout: 15000 });
    },
    async klik(focus) {
      await page.click(f(focus));
    },
    async zie(selector) {
      await page.waitForSelector(selector, { timeout: 15000 });
    },
    async typ(focus, tekst) {
      await page.click(f(focus));
      await page.keyboard.type(tekst);
    },
    async foto(naam, wacht = 350) {
      if (variant.filter && !variant.filter.has(naam)) return;
      await page.waitForSelector("#proef-briefje", { state: "detached" });
      await page.waitForTimeout(wacht);
      await page.screenshot({ path: `${uit}${naam}-${variant.naam}.png` });
      gemaakt += 1;
    },
    wacht: (ms) => page.waitForTimeout(ms),
    page,
  };
}

const verlopen = {
  // Welkom, en de taalwissel.
  async welkom(h) {
    await h.open("?snel=1");
    await h.foto("01-welkom");
    // Met het toetsenbord: Tab naar de eerste keuze, de focusrand moet zichtbaar zijn.
    await h.page.keyboard.press("Tab");
    const focus = await h.page.evaluate(() => document.activeElement?.getAttribute("data-focus"));
    if (focus !== "rol:oud") throw new Error(`Tab kwam uit op ${focus}, niet op de eerste keuze`);
    await h.foto("01-welkom-toetsenbord");
    await h.page.keyboard.press("Enter");
    await h.scherm("toegang");
    await h.open("?snel=1");
    await h.klik("taalknop");
    await h.zie("#scherm h1");
    await h.klik("taalknop");
  },

  // De titelbalk zoals in de echte app: met ruimte voor de knoppen van de Mac, en met eigen knoppen op Windows.
  async titelbalk(h) {
    await h.open("?rol=oud&toegang=ja&snel=1&schil=mac");
    await h.zie(".groepen");
    await h.foto("30-titelbalk-mac");
    await h.open("?rol=nieuw&doel=windows&snel=1&wacht=1&schil=windows");
    await h.zie(".cijfercode.toon");
    await h.foto("30-titelbalk-windows");
  },

  // Oud, direct: toegang, scannen, overzicht, route, code, voorbereiden, versturen, stoppen.
  async oud_direct(h) {
    await h.open("?rol=oud&snel=1&bevries=0.42");
    await h.scherm("toegang");
    await h.foto("02-toegang");
    await h.klik("overslaan");
    await h.zie(".groepen");
    await h.foto("04-overzicht");
    await h.klik("g:browsers");
    await h.foto("05-overzicht-open");
    await h.klik("g:browsers");
    await h.klik("g:apps");
    await h.foto("05-overzicht-programmas");
    await h.klik("o:app:slack"); // Slack uit: de vinkjes eronder gaan mee uit
    await h.klik("meer:apps");
    await h.klik("meer:apps");
    await h.klik("o:app:slack");
    await h.klik("g:apps");
    await h.klik("verder");
    await h.scherm("route");
    await h.zie(f("ontvanger:o2"));
    await h.foto("07-route");
    await h.klik("ontvanger:o1");
    await h.scherm("code");
    await h.foto("08-code");
    await h.typ("cijfer:0", "428613");
    await h.foto("08-code-ingevuld");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.foto("09-voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.foto("09-voorbereiden-dicht");
    await h.klik("start");
    await h.scherm("versturen");
    await h.wacht(2600);
    await h.foto("10-versturen");
    await h.klik("stop");
    await h.zie("dialog.vraag[open]");
    await h.foto("10-versturen-stop");
    await h.page.keyboard.press("Escape"); // toch doorgaan
    await h.wacht(200);
    await h.klik("stop");
    await h.page.click('dialog.vraag[open] [data-antwoord="ja"]');
    await h.scherm("route");
  },

  // Scannen duurt maar een paar seconden: apart, op gewone snelheid.
  async scannen(h) {
    await h.open("?rol=oud&toegang=ja&stil=1");
    await h.zie(".scan");
    await h.wacht(1100);
    await h.foto("03-scannen", 0);
    await h.zie(".groepen");
  },

  // Oud, direct, met een verkeerde code en daarna tot het einde.
  async oud_code_fout(h) {
    await h.open("?rol=oud&toegang=ja&snel=1&fout=code");
    await h.zie(".groepen");
    await h.klik("verder");
    await h.zie(f("ontvanger:o1"));
    await h.klik("ontvanger:o1");
    await h.typ("cijfer:0", "111111");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("start");
    await h.zie('#scherm[data-scherm="code"] .melding.fout');
    await h.foto("08-code-fout");
    await h.typ("cijfer:0", "428613");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.klik("start");
    await h.scherm("verzonden");
    await h.foto("11-verzonden");
  },

  // Oud naar Windows: wat kan daar niet heen.
  async oud_windows(h) {
    await h.open("?rol=oud&toegang=ja&snel=1&doel=windows");
    await h.zie(".groepen");
    await h.klik("g:systeem");
    await h.foto("06-overzicht-windows");
    await h.klik("doel:mac"); // de gebruiker dacht aan een Mac, het blijkt een Windows-pc
    await h.klik("verder");
    await h.zie(f("ontvanger:o1"));
    await h.klik("ontvanger:o1");
    await h.scherm("code");
    await h.foto("08-code-windows");
  },

  // Oud, via internet: eerst te groot, dan met minder, met code en QR.
  async oud_internet(h) {
    await h.open("?rol=oud&toegang=ja&snel=1&bevries=0.63");
    await h.zie(".groepen");
    await h.klik("s:bestanden");
    await h.klik("s:app_gegevens");
    await h.klik("verder");
    await h.scherm("route");
    await h.klik("internet");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("start");
    await h.zie(".internetcode");
    await h.wacht(2400);
    await h.foto("12-versturen-internet");
  },

  async oud_internet_klaar(h) {
    await h.open("?rol=oud&toegang=ja&snel=1");
    await h.zie(".groepen");
    await h.klik("s:bestanden");
    await h.klik("s:app_gegevens");
    await h.klik("verder");
    await h.klik("internet");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("start");
    await h.scherm("verzonden");
    await h.foto("13-verzonden-internet");
  },

  // Oud, via een bestand.
  async oud_bestand(h) {
    await h.open("?rol=oud&toegang=ja&snel=1");
    await h.zie(".groepen");
    await h.klik("verder");
    await h.klik("bestand");
    await h.scherm("bestand");
    await h.foto("14-bestand");
    await h.klik("verder"); // nog niets ingevuld: melding
    await h.zie(".melding.fout");
    await h.klik("kies-plek");
    await h.zie(".gekozen-pad");
    await h.typ("ww1", "zomer-in-zeeland");
    await h.typ("ww2", "zomer-in-zeeland");
    await h.klik("ww1:oog");
    await h.foto("14-bestand-ingevuld");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("start");
    await h.scherm("verzonden");
    await h.foto("15-verzonden-bestand");
    await h.klik("toon-bestand");
    await h.klik("begin");
    await h.scherm("welkom");
  },

  // Niets gevonden: het adres intypen.
  async oud_adres(h) {
    await h.open("?rol=oud&toegang=ja&snel=1&fout=zoeken");
    await h.zie(".groepen");
    await h.klik("verder");
    await h.scherm("route");
    await h.klik("adres-open");
    await h.typ("adres", "geen adres");
    await h.klik("verbind");
    await h.zie(".veldfout");
    await h.foto("07-route-adres");
    await h.page.fill(f("adres"), "192.168.1.24:51820");
    await h.klik("verbind");
    await h.scherm("code");
  },

  // Een programma blijft open, en het versturen breekt af.
  async oud_tegenslag(h) {
    await h.open("?rol=oud&toegang=ja&snel=1&fout=sluiten");
    await h.zie(".groepen");
    await h.klik("verder");
    await h.zie(f("ontvanger:o1"));
    await h.klik("ontvanger:o1");
    await h.typ("cijfer:0", "428613");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(f("kijk-opnieuw"));
    await h.foto("09-voorbereiden-bleef");
    await h.klik("toch-door");
    await h.klik("start");
    await h.scherm("verzonden");

    await h.open("?rol=oud&toegang=ja&snel=1&fout=sturen");
    await h.zie(".groepen");
    await h.klik("verder");
    await h.zie(f("ontvanger:o1"));
    await h.klik("ontvanger:o1");
    await h.typ("cijfer:0", "428613");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("start");
    await h.zie('#scherm[data-scherm="versturen"] .melding.fout');
    await h.foto("10-versturen-fout");
    await h.klik("opnieuw");
    await h.scherm("verzonden");
  },

  // Nieuw: wachten met de zes cijfers.
  async nieuw_wachten(h) {
    await h.open("?rol=nieuw&snel=1&wacht=1");
    await h.zie(".cijfercode.toon");
    await h.foto("20-ontvangen");
  },

  // Nieuw: alles komt binnen (bevroren), dan stoppen.
  async nieuw_binnenkomen(h) {
    await h.open("?rol=nieuw&snel=1&bevries=0.31");
    await h.scherm("binnenkomen");
    await h.wacht(2600);
    await h.foto("21-binnenkomen");
    await h.klik("stop");
    await h.page.click('dialog.vraag[open] [data-antwoord="ja"]');
    await h.scherm("ontvangen");
  },

  // Nieuw: van ontvangen tot klaar, bewaren, ongedaan maken, opnieuw neerzetten.
  async nieuw_klaar(h) {
    await h.open("?rol=nieuw&snel=1");
    await h.scherm("watkomt");
    await h.zie(".groepen");
    await h.foto("22-watkomt");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("g:browsers");
    await h.foto("22-watkomt-open");
    await h.klik("zet-neer");
    await h.scherm("klaar");
    await h.foto("24-klaar");
    await h.klik("u:apps");
    await h.page.check('[data-focus="stap:app:zoom#0"]');
    await h.foto("24-klaar-open");
    await h.klik("open:app:zoom#0");
    await h.klik("bewaar");
    await h.zie(".klaar > .melding.goed");
    await h.foto("24-klaar-bewaard");
    await h.klik("ongedaan");
    await h.zie("dialog.vraag[open]");
    await h.foto("25-ongedaan-vraag");
    await h.page.click('dialog.vraag[open] [data-antwoord="ja"]');
    await h.scherm("teruggezet");
    await h.foto("26-teruggezet");
    await h.klik("opnieuw");
    await h.scherm("watkomt");
    await h.klik("zet-neer");
    await h.scherm("klaar");
  },

  // Nieuw: neerzetten halverwege (bevroren), dan stoppen en ongedaan maken met een fout.
  async nieuw_neerzetten(h) {
    await h.open("?rol=nieuw&scherm=watkomt&snel=1&bevries=0.37&fout=terug");
    await h.zie(".groepen");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("zet-neer");
    await h.scherm("neerzetten");
    await h.foto("23-neerzetten", 900);
    await h.klik("stop");
    await h.page.click('dialog.vraag[open] [data-antwoord="ja"]');
    await h.scherm("watkomt");
    await h.foto("23-neerzetten-gestopt");
    await h.klik("ongedaan");
    await h.page.click('dialog.vraag[open] [data-antwoord="ja"]');
    await h.scherm("teruggezet");
    await h.foto("26-teruggezet-fouten");
  },

  // Nieuw: internetcode, eerst fout.
  async nieuw_internet(h) {
    await h.open("?rol=nieuw&snel=1&wacht=1&fout=code");
    await h.zie(".cijfercode.toon");
    await h.klik("internetcode");
    await h.scherm("internetcode");
    await h.foto("27-internetcode");
    await h.typ("icode", "abc");
    await h.klik("haal");
    await h.zie(".melding.fout");
    await h.page.fill(f("icode"), "");
    await h.typ("icode", "7k2qfm9xpa3dw8rht5cn");
    await h.klik("haal");
    await h.zie(".melding.fout");
    await h.foto("27-internetcode-fout");
    await h.klik("haal");
    await h.scherm("watkomt");
    await h.zie(".groepen");
  },

  // Nieuw: een bestand openen.
  async nieuw_bestand(h) {
    await h.open("?rol=nieuw&snel=1&wacht=1");
    await h.zie(".cijfercode.toon");
    await h.klik("bestand");
    await h.scherm("openbestand");
    await h.klik("open");
    await h.zie(".melding.fout");
    await h.klik("kies-bestand");
    await h.zie(".gekozen-pad");
    await h.typ("ww", "zomer-in-zeeland");
    await h.foto("28-openbestand");
    await h.klik("open");
    await h.scherm("watkomt");
    await h.zie(".groepen");
  },

  // Nieuw apparaat is een Windows-pc.
  async nieuw_windows(h) {
    await h.open("?rol=nieuw&doel=windows&scherm=watkomt&snel=1");
    await h.zie(".groepen");
    await h.klik("g:systeem");
    await h.foto("22-watkomt-windows");
    await h.open("?rol=nieuw&doel=windows&scherm=klaar&snel=1");
    await h.scherm("klaar");
    await h.foto("24-klaar-windows");
  },

  // Over Hop en "Wat is er nieuw", ook met het toetsenbord.
  async over_hop(h) {
    await h.open("?snel=1");
    // Terug-Tab vanaf de kop: eerst de taalknop, dan Over Hop.
    await h.page.keyboard.press("Shift+Tab");
    await h.page.keyboard.press("Shift+Tab");
    const focus = () => h.page.evaluate(() => document.activeElement?.getAttribute("data-focus"));
    if ((await focus()) !== "overknop") throw new Error(`Terug-Tab kwam uit op ${await focus()}, niet op Over Hop`);
    await h.page.keyboard.press("Enter");
    await h.zie("dialog.paneel.over[open]");
    if ((await focus()) !== "paneel-klaar") throw new Error(`In het venster staat de focus op ${await focus()}`);
    await h.foto("31-over-hop");
    await h.klik("zoek-update");
    await h.zie(".over-stand.goed");
    await h.foto("31-over-hop-nieuwste");
    await h.klik("site");
    await h.page.keyboard.press("Escape");
    await h.page.waitForSelector("dialog.paneel", { state: "detached" });
    if ((await focus()) !== "overknop") throw new Error(`Na sluiten staat de focus op ${await focus()}, niet terug op Over Hop`);
  },

  // Er is een nieuwe versie: het pilletje, het venster, bijwerken, en daarna "Bijgewerkt".
  async bijwerken(h) {
    await h.open("?update=ja&snel=1");
    await h.zie("#nieuwpil:not([hidden])");
    await h.foto("32-nieuwe-versie");
    await h.klik("overknop");
    await h.zie(".over-update");
    await h.foto("31-over-hop-update");
    await h.klik("naar-update");
    await h.zie("dialog.paneel.update[open]");
    await h.foto("33-update");
    await h.klik("update-later");
    await h.page.waitForSelector("dialog.paneel", { state: "detached" });
    // Met het toetsenbord: het pilletje staat voor Over Hop in de titelbalk.
    await h.page.focus(f("nieuwpil"));
    await h.page.keyboard.press("Enter");
    await h.zie("dialog.paneel.update[open]");
    const focus = await h.page.evaluate(() => document.activeElement?.getAttribute("data-focus"));
    if (focus !== "update-nu") throw new Error(`In het updatevenster staat de focus op ${focus}`);
    await h.page.keyboard.press("Escape");
    await h.page.waitForSelector("dialog.paneel", { state: "detached" });

    // Op gewone snelheid, om het ophalen halverwege te zien. Escape breekt dan niets af.
    await h.open("?update=ja&paneel=update&stil=1");
    await h.zie("dialog.paneel.update[open]");
    await h.klik("update-nu");
    await h.zie(".update-loopt");
    await h.wacht(1300);
    await h.page.keyboard.press("Escape");
    await h.foto("33-update-bezig", 0);
    await h.zie("dialog.paneel.update[open]");
    // De app start opnieuw op in de nieuwe versie en laat één keer zien wat er nieuw is.
    await h.page.waitForURL(/update=klaar/, { timeout: 15000 });
    await h.zie("dialog.paneel.bijgewerkt[open]");
    await h.foto("34-bijgewerkt");
    await h.klik("bijgewerkt-klaar");
    await h.page.waitForSelector("dialog.paneel", { state: "detached" });
    await h.klik("rol:nieuw");
    await h.scherm("ontvangen");
    if (await h.page.$("dialog.paneel")) throw new Error("Bijgewerkt verscheen een tweede keer");
  },

  // Bijwerken mislukt: de melding, en opnieuw proberen.
  async bijwerken_fout(h) {
    await h.open("?update=fout&paneel=update&snel=1");
    await h.zie("dialog.paneel.update[open]");
    await h.klik("update-nu");
    await h.zie("dialog.paneel .melding.fout");
    await h.foto("33-update-fout");
    await h.klik("update-later");
    await h.page.waitForSelector("dialog.paneel", { state: "detached" });
  },

  // Nooit storen: tijdens het versturen is er geen pilletje, en bijwerken kan dan niet.
  async bijwerken_wacht(h) {
    await h.open("?rol=oud&toegang=ja&update=ja&snel=1&bevries=0.3");
    await h.zie(".groepen");
    await h.zie("#nieuwpil:not([hidden])");
    await h.klik("verder");
    await h.zie(f("ontvanger:o1"));
    await h.klik("ontvanger:o1");
    await h.typ("cijfer:0", "428613");
    await h.klik("verder");
    await h.scherm("voorbereiden");
    await h.klik("sluit-apps");
    await h.zie(".melding.goed");
    await h.klik("start");
    await h.scherm("versturen");
    await h.wacht(600);
    if (await h.page.isVisible("#nieuwpil")) throw new Error("Het pilletje staat er tijdens het versturen");
    await h.klik("overknop");
    await h.zie(".over-update");
    await h.klik("naar-update");
    await h.zie("dialog.paneel.update[open]");
    if (!(await h.page.isDisabled(f("update-nu")))) throw new Error("Bijwerken kan tijdens het versturen");
    await h.foto("33-update-wacht");
    await h.klik("update-later");
  },
};

function f(focus) {
  return `[data-focus="${focus}"]`;
}

const browser = await chromium.launch({ channel: "chrome", headless: true });
for (const variant of varianten) {
  if (alleenVariant && variant.naam !== alleenVariant) continue;
  const context = await browser.newContext({
    viewport: { width: variant.breed, height: variant.hoog },
    deviceScaleFactor: 2,
    locale: "nl-NL",
    colorScheme: variant.thema === "donker" ? "dark" : "light",
    permissions: ["clipboard-read", "clipboard-write"],
  });
  for (const [naam, verloop] of Object.entries(verlopen)) {
    if (alleen && !naam.includes(alleen)) continue;
    const page = await context.newPage();
    page.on("console", (m) => m.type() === "error" && fouten.push(`${variant.naam} ${naam}: console: ${m.text()}`));
    page.on("pageerror", (e) => fouten.push(`${variant.naam} ${naam}: fout: ${e.message}`));
    try {
      await verloop(hulp(page, variant));
    } catch (e) {
      fouten.push(`${variant.naam} ${naam}: ${String(e.message ?? e).split("\n")[0]}`);
      await page.screenshot({ path: `${mislukt}mislukt-${variant.naam}-${naam}.png` }).catch(() => undefined);
    }
    await page.close();
  }
  await context.close();
}
await browser.close();

console.log(`${gemaakt} schermfoto's in ${uit}`);
if (fouten.length) {
  console.log(`FOUTEN (${fouten.length}):\n${fouten.join("\n")}`);
  process.exit(1);
}
console.log("Het hele verloop is doorlopen zonder fouten.");
