// Het verloop: wat er gebeurt als de gebruiker een stap zet. De schermen tekenen alleen.

import { isTekst, type Ontvanger, type Roep, type Tekst } from "./model";
import { teksten } from "./teksten";
import { ga, huidigScherm } from "./kader";
import { gekozenIds, meld, neemOnderdelen, nieuweKlus, staat, teSluiten } from "./staat";

export function alsTekst(e: unknown): Tekst {
  if (isTekst(e)) return e;
  if (typeof e === "string" && e.trim()) return { nl: e, en: e };
  return { nl: teksten.fout_onbekend[0], en: teksten.fout_onbekend[1] };
}

// De brug wordt pas bij het opstarten gekozen, dus roepen we hem via de stand aan.
const roep = ((...args: unknown[]) => (staat.brug.roep as (...a: unknown[]) => Promise<unknown>)(...args)) as Roep;

/** Luistert de hele tijd mee met de seintjes van de kern. Eén keer aanzetten bij het opstarten. */
export function luisterMee(): void {
  const b = staat.brug;

  b.luister("voortgang", (v) => {
    if (v.fase === "scannen") {
      staat.scanVoortgang = v;
      meld();
      return;
    }
    const klus = staat.klus;
    if (!klus || klus.klaar || klus.gestopt) return;
    klus.meter.bij(v);
    if (v.onderdeel && klus.gezien[klus.gezien.length - 1] !== v.onderdeel) klus.gezien.push(v.onderdeel);
    // Bij een internetcode of een bestand weten we pas bij de eerste bytes dat het klopt.
    if (klus.soort === "ontvangen" && (huidigScherm() === "internetcode" || huidigScherm() === "openbestand")) {
      staat.formBezig = false;
      ga("binnenkomen");
      return;
    }
    meld();
  });

  b.luister("fout", (tekst) => {
    const klus = staat.klus;
    if (!klus || klus.klaar || klus.gestopt) return;
    klus.fout = alsTekst(tekst);
    meld();
  });

  b.luister("ontvanger", (o) => {
    staat.ontvangers = [...staat.ontvangers.filter((x) => x.id !== o.id), o];
    meld();
  });

  b.luister("ontvanger_weg", ({ id }) => {
    staat.ontvangers = staat.ontvangers.filter((x) => x.id !== id);
    meld();
  });

  b.luister("verzonden", () => {
    const klus = staat.klus;
    if (!klus || klus.soort !== "versturen" || klus.gestopt) return;
    rondAf();
    ga("verzonden");
  });

  b.luister("verbonden", ({ van }) => {
    staat.van = van;
    nieuweKlus("ontvangen");
    ga("binnenkomen");
  });

  b.luister("ontvangen", ({ sessie }) => {
    if (staat.klus?.gestopt) return;
    rondAf();
    void neemSessie(sessie);
  });

  b.luister("nieuwe_code", ({ code }) => {
    if (staat.wacht) staat.wacht = { ...staat.wacht, code };
    staat.kreegNieuweCode = true;
    meld();
  });
}

function rondAf(): void {
  const klus = staat.klus;
  if (!klus) return;
  klus.klaar = true;
  klus.seconden = Math.max(1, Math.round((Date.now() - klus.meter.begonnen) / 1000));
}

// ── Welkom ──

export async function kiesRol(rol: "oud" | "nieuw"): Promise<void> {
  staat.rol = rol;
  if (rol === "oud") {
    try {
      const uit = await roep("toegang");
      staat.toegang = uit.volledige_schijftoegang;
    } catch {
      staat.toegang = null;
    }
    ga(staat.toegang === false ? "toegang" : "overzicht");
  } else {
    ga("ontvangen");
    void startWachten();
  }
}

export function naarWelkom(): void {
  void roep("annuleer").catch(() => undefined);
  void roep("stop_zoeken").catch(() => undefined);
  staat.rol = null;
  staat.klus = null;
  staat.route = null;
  staat.wacht = null;
  staat.van = null;
  staat.formFout = null;
  ga("welkom");
}

// ── Oud apparaat ──

let scanBezig = false;

export async function scan(): Promise<void> {
  if (scanBezig || staat.gescand) return;
  scanBezig = true;
  staat.scanFout = null;
  staat.scanVoortgang = null;
  try {
    const uit = await roep("scan");
    staat.apparaat = uit.apparaat;
    neemOnderdelen(uit.onderdelen);
    staat.gescand = true;
  } catch (e) {
    staat.scanFout = alsTekst(e);
  } finally {
    scanBezig = false;
  }
  if (huidigScherm() === "overzicht") ga("overzicht");
}

export async function toegangOpen(): Promise<void> {
  await roep("open_toegang").catch(() => undefined);
}

export async function toegangAangezet(): Promise<void> {
  // De app start opnieuw op. Onthoud dat we op het oude apparaat bezig waren.
  try {
    localStorage.setItem("verhuis.hervat", JSON.stringify({ rol: "oud", tot: Date.now() + 10 * 60 * 1000 }));
  } catch {
    // Zonder opslag begint de app gewoon weer bij Welkom.
  }
  await roep("herstart").catch(() => undefined);
}

export function hervatNaHerstart(): "oud" | null {
  try {
    const ruw = localStorage.getItem("verhuis.hervat");
    if (!ruw) return null;
    localStorage.removeItem("verhuis.hervat");
    const v = JSON.parse(ruw) as { rol?: string; tot?: number };
    return v.rol === "oud" && typeof v.tot === "number" && v.tot > Date.now() ? "oud" : null;
  } catch {
    return null;
  }
}

export function zoekOntvangers(): void {
  staat.ontvangers = [];
  void roep("zoek_ontvangers").catch(() => undefined);
}

export function stopZoeken(): void {
  void roep("stop_zoeken").catch(() => undefined);
}

/** Naar het scherm met de routes; het zoeken naar ontvangers begint meteen. */
export function naarRoute(): void {
  staat.formFout = null;
  staat.route = null;
  zoekOntvangers();
  ga("route");
}

export function kiesOntvanger(o: Ontvanger): void {
  stopZoeken();
  staat.route = { soort: "direct", ontvanger: o, adres: null, code: "" };
  staat.doelVerrast = staat.doelOs !== o.os;
  staat.doelOs = o.os;
  staat.formFout = null;
  ga("code");
}

export function kiesAdres(adres: string): void {
  stopZoeken();
  staat.route = { soort: "direct", ontvanger: null, adres, code: "" };
  staat.formFout = null;
  ga("code");
}

export function kiesInternet(): void {
  stopZoeken();
  staat.route = { soort: "internet", code: null, qr: null };
  void naarVoorbereiden();
}

export function kiesBestand(): void {
  stopZoeken();
  staat.route = { soort: "bestand", pad: null, wachtwoord: "" };
  staat.formFout = null;
  ga("bestand");
}

export async function kiesOpslagplek(): Promise<void> {
  const route = staat.route;
  if (!route || route.soort !== "bestand") return;
  const naam = teksten.bestand_naam[document.documentElement.lang === "en" ? 1 : 0].replace("{naam}", staat.apparaat?.naam ?? "");
  try {
    const pad = await roep("kies_opslaan", { naam: naam.trim() });
    if (pad) route.pad = pad;
  } catch (e) {
    staat.formFout = alsTekst(e);
  }
  meld();
}

/** Bestand kiezen op het nieuwe apparaat. Geeft het pad, of null als de gebruiker afbreekt. */
export async function kiesVerhuisbestand(): Promise<string | null> {
  try {
    return await roep("kies_openen");
  } catch (e) {
    staat.formFout = alsTekst(e);
    meld();
    return null;
  }
}

/** Terug naar het wachtscherm op het nieuwe apparaat; de code komt opnieuw. */
export function naarOntvangen(): void {
  staat.formFout = null;
  staat.formBezig = false;
  staat.klus = null;
  staat.van = null;
  ga("ontvangen");
  void startWachten();
}

/** Van het wachtscherm naar een internetcode of een bestand: het wachten stopt. */
export function naarAndereOntvangst(scherm: "internetcode" | "openbestand"): void {
  stopWachten();
  staat.formFout = null;
  staat.formBezig = false;
  ga(scherm);
}

/** Na de route en de code: eerst kijken of er iets dicht moet of vooraf gezegd moet worden. */
export async function naarVoorbereiden(): Promise<void> {
  staat.tochOpen = false;
  staat.sluitGeprobeerd = false;
  staat.openApps = null;
  const namen = staat.rol === "nieuw" ? (staat.ontvangst?.sluit_eerst ?? []) : teSluiten();
  await kijkOpenApps(namen);
  ga("voorbereiden");
}

export async function kijkOpenApps(namen: string[]): Promise<void> {
  if (!namen.length) {
    staat.openApps = [];
    return;
  }
  try {
    staat.openApps = await roep("draaiende_apps", { namen });
  } catch {
    staat.openApps = [];
  }
}

export async function sluitApps(): Promise<void> {
  const namen = staat.openApps ?? [];
  if (!namen.length) return;
  staat.sluitBezig = true;
  meld();
  try {
    staat.openApps = await roep("sluit_apps", { namen });
  } catch {
    // Lukt sluiten niet, dan kijken we gewoon opnieuw wat er nog open is.
    await kijkOpenApps(namen);
  }
  staat.sluitBezig = false;
  staat.sluitGeprobeerd = true;
  meld();
}

export async function kijkOpnieuw(): Promise<void> {
  const namen = staat.rol === "nieuw" ? (staat.ontvangst?.sluit_eerst ?? []) : teSluiten();
  await kijkOpenApps(namen);
  meld();
}

function klusLoopt(soort: "versturen" | "ontvangen" | "neerzetten"): boolean {
  const k = staat.klus;
  return Boolean(k && k.soort === soort && !k.klaar && !k.fout && !k.gestopt);
}

export async function startVersturen(): Promise<void> {
  const route = staat.route;
  if (!route || klusLoopt("versturen")) return; // een dubbele klik start niets dubbel
  const keuze = gekozenIds();
  const klus = nieuweKlus("versturen");
  staat.formFout = null;
  ga("versturen");
  try {
    if (route.soort === "direct") {
      await roep("verstuur_direct", { ontvanger: route.ontvanger?.id ?? route.adres ?? "", code: route.code, keuze });
    } else if (route.soort === "internet") {
      const uit = await roep("verstuur_internet", { keuze });
      route.code = uit.code;
      route.qr = uit.qr_svg;
      meld();
      return; // Klaar is het pas bij het seintje "verzonden".
    } else {
      await roep("verstuur_bestand", { keuze, pad: route.pad ?? "", wachtwoord: route.wachtwoord });
    }
    if (klus.gestopt || staat.klus !== klus) return;
    rondAf();
    ga("verzonden");
  } catch (e) {
    if (klus.gestopt || staat.klus !== klus) return;
    const nogNietsVerstuurd = !klus.meter.laatste || klus.meter.laatste.gedaan === 0;
    if (route.soort === "direct" && nogNietsVerstuurd) {
      // Meestal een verkeerde code: terug naar de cijfers, met de melding van de kern erbij.
      staat.formFout = alsTekst(e);
      route.code = "";
      staat.klus = null;
      ga("code");
      return;
    }
    klus.fout = alsTekst(e);
    meld();
  }
}

/** Stopt wat er loopt. De gebruiker heeft dat net bevestigd. */
export async function stopKlus(): Promise<void> {
  const klus = staat.klus;
  if (!klus) return;
  klus.gestopt = true;
  await roep("annuleer").catch(() => undefined);
  if (klus.soort === "versturen") {
    staat.klus = null;
    ga("route");
  } else if (klus.soort === "ontvangen") {
    staat.klus = null;
    staat.van = null;
    ga("ontvangen");
  }
  // Bij neerzetten wacht startNeerzetten op het antwoord van de kern.
}

// ── Nieuw apparaat ──

export async function startWachten(): Promise<void> {
  staat.wacht = null;
  staat.wachtFout = null;
  staat.kreegNieuweCode = false;
  try {
    const uit = await roep("ontvang_direct");
    staat.wacht = uit;
    // In de proefstand weet de kern nu pas dat dit het nieuwe apparaat is.
    if (!staat.inSchil) staat.apparaat = await roep("apparaat");
  } catch (e) {
    staat.wachtFout = alsTekst(e);
  }
  meld();
}

export function stopWachten(): void {
  void roep("annuleer").catch(() => undefined);
}

export async function haalInternetcode(code: string): Promise<void> {
  staat.formFout = null;
  staat.formBezig = true;
  staat.van = null;
  const klus = nieuweKlus("ontvangen");
  meld();
  try {
    const { sessie } = await roep("ontvang_internet", { code });
    if (klus.gestopt || staat.klus !== klus) return;
    staat.formBezig = false;
    rondAf();
    await neemSessie(sessie);
  } catch (e) {
    if (klus.gestopt || staat.klus !== klus) return;
    naFout(alsTekst(e));
  }
}

export async function openBestand(pad: string, wachtwoord: string): Promise<void> {
  staat.formFout = null;
  staat.formBezig = true;
  staat.van = null;
  const klus = nieuweKlus("ontvangen");
  meld();
  try {
    const { sessie } = await roep("ontvang_bestand", { pad, wachtwoord });
    if (klus.gestopt || staat.klus !== klus) return;
    staat.formBezig = false;
    rondAf();
    await neemSessie(sessie);
  } catch (e) {
    if (klus.gestopt || staat.klus !== klus) return;
    naFout(alsTekst(e));
  }
}

function naFout(tekst: Tekst): void {
  staat.formBezig = false;
  if (huidigScherm() === "binnenkomen" && staat.klus) {
    staat.klus.fout = tekst;
  } else {
    staat.formFout = tekst;
    staat.klus = null;
  }
  meld();
}

async function neemSessie(sessie: string): Promise<void> {
  staat.sessie = sessie;
  staat.ontvangst = null;
  staat.zetGestopt = false;
  ga("watkomt");
  try {
    if (!staat.apparaat) staat.apparaat = await roep("apparaat");
    const uit = await roep("ontvangst", { sessie });
    staat.ontvangst = uit;
    staat.doelOs = staat.apparaat.os;
    neemOnderdelen(uit.onderdelen);
    staat.openApps = null;
    await kijkOpenApps(uit.sluit_eerst);
  } catch (e) {
    staat.formFout = alsTekst(e);
  }
  if (huidigScherm() === "watkomt") ga("watkomt");
}

export async function startNeerzetten(): Promise<void> {
  const sessie = staat.sessie;
  if (!sessie || klusLoopt("neerzetten")) return;
  const klus = nieuweKlus("neerzetten");
  staat.zetGestopt = false;
  ga("neerzetten");
  try {
    const verslag = await roep("neerzetten", { sessie, keuze: gekozenIds() });
    rondAf();
    staat.verslag = verslag;
    staat.afgevinkt = new Set();
    staat.bewaardPad = null;
    ga("klaar");
  } catch (e) {
    if (klus.gestopt) {
      // Gestopt door de gebruiker: terug naar het overzicht, met de knop om ongedaan te maken.
      staat.zetGestopt = true;
      staat.klus = null;
      ga("watkomt");
      return;
    }
    klus.fout = alsTekst(e);
    staat.zetGestopt = true;
    meld();
  }
}

export async function maakOngedaan(): Promise<void> {
  const sessie = staat.sessie ?? staat.verslag?.sessie;
  if (!sessie) return;
  staat.terugBezig = true;
  meld();
  try {
    const uit = await roep("terugdraaien", { sessie });
    staat.terugFouten = uit.fouten ?? [];
  } catch (e) {
    const tekst = alsTekst(e);
    staat.terugFouten = [document.documentElement.lang === "en" ? tekst.en : tekst.nl];
  }
  staat.terugBezig = false;
  staat.zetGestopt = false;
  ga("teruggezet");
}

export async function bewaarVerslag(): Promise<void> {
  const sessie = staat.verslag?.sessie ?? staat.sessie;
  if (!sessie) return;
  try {
    staat.bewaardPad = await roep("bewaar_verslag", { sessie });
    staat.formFout = null;
  } catch (e) {
    staat.formFout = alsTekst(e);
  }
  meld();
}

export function openAdres(adres: string): void {
  void roep("open", { adres }).catch(() => undefined);
}
