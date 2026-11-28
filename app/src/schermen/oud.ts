// De schermen van het oude apparaat na het overzicht: toegang, route, code, bestand,
// voorbereiden, versturen en verzonden.

import { VORM, speel } from "../beweging";
import { h, uid, vul, type Kind } from "../ui";
import { SOORTEN, type Soort } from "../model";
import { t, tk, mv, grootte, getal, geduurd } from "../taal";
import { kop, knop, melding, ga, herteken, sluitApp, vraag, type Beeld } from "../kader";
import { aantalSleutelvragen, dekkingVoor, gekozen, som, staat, volg, vraagtBeheerder, type Route } from "../staat";
import {
  kiesAdres,
  kiesBestand,
  kiesInternet,
  kiesOntvanger,
  kiesOpslagplek,
  naarRoute,
  naarVoorbereiden,
  naarWelkom,
  openAdres,
  startVersturen,
  stopKlus,
  stopZoeken,
  toegangAangezet,
  toegangOpen,
} from "../verloop";
import { doosTegel, icoon, type IcoonNaam } from "../delen/iconen";
import { groepNaam } from "../delen/groepen";
import { cijferinvoer, internetcodeToon } from "../delen/code";
import { voortgangsblok } from "../delen/voortgang";
import { magVerder, sluitblok } from "../delen/sluitblok";
import { wachtwoordveld } from "../delen/veld";

const INTERNET_GRENS = 25 * 1000 * 1000 * 1000;

function osNaam(os: "mac" | "windows"): string {
  return t(os === "mac" ? "mac" : "windows_pc");
}

// ── Toegang (alleen Mac) ──

export function toegang(): Beeld {
  return {
    blad: h(
      "div",
      { class: "smal toegang" },
      kop(t("toegang_kop"), t("toegang_uitleg")),
      h(
        "div",
        { class: "toegang-blok" },
        h(
          "ol",
          { class: "genummerd" },
          h("li", null, t("toegang_stap1")),
          h("li", null, t("toegang_stap2"), h("span", { class: "nepschakelaar", "aria-hidden": "true" }, h("span", null, "Hop"), h("span", { class: "schakelaar klein", "aria-checked": "true" }))),
          h("li", null, t("toegang_stap3")),
        ),
        h("p", { class: "zacht" }, t("toegang_herstart")),
      ),
      h("p", { class: "zacht toegang-overslaan" }, t("toegang_overslaan_uitleg")),
    ),
    halte: 0,
    links: [knop(t("terug"), naarWelkom, { soort: "stil", focus: "terug" }), knop(t("toegang_overslaan"), () => ga("overzicht"), { soort: "stil", focus: "overslaan" })],
    rechts: [
      knop(t("toegang_aangezet"), () => void toegangAangezet(), { focus: "aangezet" }),
      knop(t("toegang_open"), () => void toegangOpen(), { soort: "hoofd", focus: "open-instellingen" }),
    ],
  };
}

// ── Route ──

let adresOpen = false;

function keuzerij(beeld: IcoonNaam, titel: string, uitleg: Kind, bij: (() => void) | null, focus: string, plak?: string): HTMLElement {
  return h(
    "button",
    { class: "keuzerij", type: "button", disabled: bij === null, onclick: bij ?? (() => undefined), "data-focus": focus },
    h("span", { class: "keuzerij-beeld" }, icoon(beeld)),
    h("span", { class: "keuzerij-tekst" }, h("span", { class: "keuzerij-titel" }, titel, plak ? h("span", { class: "plak stil" }, plak) : null), h("span", { class: "keuzerij-uitleg" }, uitleg)),
    icoon("winkel", "winkel"),
  );
}

export function route(): Beeld {
  const totaal = som(gekozen());
  const teGroot = totaal > INTERNET_GRENS;
  const gevonden = h("div", { class: "gevonden", "aria-live": "polite" });
  let adresFout = false;

  const gezien = new Set<string>();
  const tekenGevonden = (): void => {
    vul(
      gevonden,
      staat.ontvangers.map((o) => {
        const rij = keuzerij("laptop", o.naam, t("route_klaar_om"), () => kiesOntvanger(o), `ontvanger:${o.id}`, osNaam(o.os));
        // Een apparaat dat net gevonden is komt met een hupje in de lijst.
        if (!gezien.has(o.id)) {
          gezien.add(o.id);
          speel(rij, [{ opacity: 0, transform: "translateY(12px) scale(0.97)" }, { opacity: 1, transform: "none" }], { duration: 420, easing: VORM.veer });
        }
        return rij;
      }),
      h(
        "div",
        { class: `zoekt${staat.ontvangers.length ? " klein" : ""}` },
        h("div", { class: "draai" }),
        h("div", null, h("strong", null, t("route_zoeken")), staat.ontvangers.length ? null : h("p", null, t("route_zoeken_uitleg"))),
      ),
    );
  };
  tekenGevonden();
  const stop = volg(tekenGevonden);

  const adresId = uid("adres");
  const adresVeld = h("input", {
    class: "invoer",
    id: adresId,
    type: "text",
    inputmode: "url",
    autocomplete: "off",
    spellcheck: "false",
    placeholder: "192.168.1.24:51820",
    "data-focus": "adres",
  });
  const adresMelding = h("div", { "aria-live": "polite" });
  const verbind = (): void => {
    const adres = adresVeld.value.trim();
    adresFout = !/^[^\s:]+(\.[^\s:]+)*:\d{2,5}$/.test(adres) && !/^\[[0-9a-fA-F:]+\]:\d{2,5}$/.test(adres);
    adresVeld.setAttribute("aria-invalid", adresFout ? "true" : "false");
    vul(adresMelding, adresFout ? h("p", { class: "veldfout" }, t("route_adres_fout")) : null);
    if (!adresFout) kiesAdres(adres);
  };
  adresVeld.addEventListener("keydown", (e) => {
    if (e.key === "Enter") verbind();
  });

  const adresBlok = adresOpen
    ? h(
        "div",
        { class: "veld adresblok" },
        h("label", { for: adresId }, t("route_adres_label")),
        h("div", { class: "invoer-rij" }, adresVeld, knop(t("route_adres_knop"), verbind, { focus: "verbind" })),
        h("span", { class: "hulp" }, t("route_adres_uitleg")),
        adresMelding,
      )
    : h(
        "button",
        {
          class: "tekstknop",
          type: "button",
          "data-focus": "adres-open",
          onclick: () => {
            adresOpen = true;
            herteken();
            document.getElementById(adresId)?.focus();
          },
        },
        t("route_adres_open"),
      );

  return {
    blad: h(
      "div",
      { class: "route" },
      kop(t("route_kop")),
      h(
        "div",
        { class: "route-kolommen" },
        h("section", { "aria-label": t("route_buurt") }, h("h2", null, t("route_buurt")), gevonden, adresBlok),
        h(
          "section",
          { "aria-label": t("route_anders") },
          h("h2", null, t("route_anders")),
          keuzerij(
            "wereld",
            t("route_internet"),
            teGroot ? t("route_internet_te_groot", { grootte: grootte(totaal) }) : t("route_internet_uitleg"),
            teGroot ? null : kiesInternet,
            "internet",
          ),
          keuzerij("schijf", t("route_bestand"), t("route_bestand_uitleg"), kiesBestand, "bestand"),
        ),
      ),
    ),
    halte: 1,
    weg: stop,
    links: knop(
      t("terug"),
      () => {
        stopZoeken();
        adresOpen = false;
        ga("overzicht");
      },
      { soort: "stil", focus: "terug" },
    ),
  };
}

// ── Code (direct) ──

export function code(): Beeld {
  const r = staat.route as Extract<Route, { soort: "direct" }>;
  const naam = r.ontvanger?.naam ?? r.adres ?? "";
  const verder = knop(t("code_knop"), () => ga_verder(), { soort: "hoofd", focus: "verder", uit: r.code.length !== 6 });
  const invoer = cijferinvoer({
    begin: r.code,
    fout: Boolean(staat.formFout),
    bijWijziging: (c) => {
      r.code = c;
      verder.disabled = c.length !== 6;
    },
    bijEnter: () => ga_verder(),
  });
  function ga_verder(): void {
    if (r.code.length !== 6) return;
    staat.formFout = null;
    void naarVoorbereiden();
  }
  window.setTimeout(() => invoer.focus(), 60);

  // Past wat er gekozen is bij dit apparaat? Zeg het als er iets achterblijft.
  const blijftAchter = staat.onderdelen.filter((o) => staat.keuze.has(o.id) && dekkingVoor(o, staat.doelOs)?.soort === "niet").length;
  const os = r.ontvanger?.os;
  const andersDanGedacht = staat.doelVerrast;

  return {
    blad: h(
      "div",
      { class: "smal" },
      kop(t("code_kop"), r.ontvanger ? t("code_uitleg", { naam }) : null),
      invoer.el,
      h("div", { class: "onder-code", "aria-live": "assertive" }, staat.formFout ? melding("fout", null, tk(staat.formFout)) : null),
      os && blijftAchter && andersDanGedacht
        ? melding(
            "gewoon",
            null,
            mv(blijftAchter, "route_doel_anders_1", "route_doel_anders", { naam, os: osNaam(os) }),
            knop(t("route_doel_bekijk"), () => ga("overzicht"), { klasse: "klein", focus: "bekijk-overzicht" }),
          )
        : null,
    ),
    halte: 1,
    links: knop(t("terug"), naarRoute, { soort: "stil", focus: "terug" }),
    rechts: verder,
  };
}

// ── Bestand ──

export function bestand(): Beeld {
  const r = staat.route as Extract<Route, { soort: "bestand" }>;
  const nodig = grootte(som(gekozen()));
  const ww1 = wachtwoordveld(t("bestand_wachtwoord"), "ww1", t("bestand_wachtwoord_uitleg"), "new-password");
  const ww2 = wachtwoordveld(t("bestand_wachtwoord2"), "ww2", null, "new-password");
  ww1.invoer.value = r.wachtwoord;
  ww2.invoer.value = r.wachtwoord;
  const fout = h("div", { "aria-live": "assertive" }, staat.formFout ? melding("fout", null, tk(staat.formFout)) : null);

  const verder = (): void => {
    let tekst: string | null = null;
    if (!r.pad) tekst = t("bestand_fout_plek");
    else if (ww1.invoer.value.length < 8) tekst = t("bestand_fout_kort");
    else if (ww1.invoer.value !== ww2.invoer.value) tekst = t("bestand_fout_ongelijk");
    if (tekst) {
      vul(fout, melding("fout", null, tekst));
      return;
    }
    r.wachtwoord = ww1.invoer.value;
    staat.formFout = null;
    void naarVoorbereiden();
  };
  for (const v of [ww1.invoer, ww2.invoer]) {
    v.addEventListener("keydown", (e) => {
      if (e.key === "Enter") verder();
    });
    v.addEventListener("input", () => (r.wachtwoord = ww1.invoer.value === ww2.invoer.value ? ww1.invoer.value : ""));
  }

  const stop = volg(herteken);
  return {
    blad: h(
      "div",
      { class: "smal formulier" },
      kop(t("bestand_kop")),
      h(
        "div",
        { class: "veld" },
        h("span", { class: "veldnaam" }, t("bestand_plek")),
        r.pad ? h("span", { class: "pad kiesbaar gekozen-pad" }, icoon("schijf"), r.pad) : null,
        h(
          "div",
          { class: "invoer-rij" },
          knop(r.pad ? t("bestand_kies_anders") : t("bestand_kies"), () => void kiesOpslagplek(), { icoon: r.pad ? undefined : "map", focus: "kies-plek", klasse: r.pad ? "klein" : "" }),
        ),
        h("span", { class: "hulp" }, t("bestand_plek_uitleg", { grootte: nodig })),
      ),
      ww1.el,
      ww2.el,
      fout,
    ),
    halte: 1,
    weg: stop,
    links: knop(t("terug"), naarRoute, { soort: "stil", focus: "terug" }),
    rechts: knop(t("verder"), verder, { soort: "hoofd", focus: "verder" }),
  };
}

// ── Voorbereiden ──

function doelTekst(): string {
  const r = staat.route;
  if (!r) return "";
  if (r.soort === "direct") return r.ontvanger?.naam ?? r.adres ?? "";
  if (r.soort === "internet") return t("route_internet");
  return r.pad ?? t("route_bestand");
}

export function voorbereiden(): Beeld {
  const mee = gekozen();
  const sleutelvragen = staat.apparaat?.os === "mac" ? aantalSleutelvragen() : 0;
  const beheerder = vraagtBeheerder();
  const isMac = staat.apparaat?.os === "mac";
  const r = staat.route;

  const stop = volg(herteken);
  return {
    blad: h(
      "div",
      { class: "smal stapel" },
      kop(t("voor_kop"), `${t("overzicht_som", { n: getal(mee.length), grootte: grootte(som(mee)) })}. ${t("sturen_naar", { naam: doelTekst() })}.`),
      sluitblok(),
      sleutelvragen
        ? melding("gewoon", sleutelvragen <= 3 ? t("voor_sleutel_kop") : t("voor_sleutel_kop_n", { n: getal(sleutelvragen) }), t("voor_sleutel_uitleg"))
        : null,
      beheerder ? melding("gewoon", t(isMac ? "voor_beheerder_kop_mac" : "voor_beheerder_kop_win"), t("voor_beheerder_uitleg_oud")) : null,
      h("p", { class: "belofte-regel" }, icoon("schild"), t("belofte_ongemoeid")),
    ),
    halte: 2,
    weg: stop,
    links: knop(
      t("terug"),
      () => {
        if (r?.soort === "direct") ga("code");
        else if (r?.soort === "bestand") ga("bestand");
        else naarRoute();
      },
      { soort: "stil", focus: "terug" },
    ),
    rechts: knop(t("voor_start"), () => void startVersturen(), { soort: "hoofd", focus: "start", uit: !magVerder() || staat.sluitBezig }),
  };
}

// ── Versturen ──

async function vraagStop(): Promise<void> {
  const ja = await vraag({ kop: t("stop_sturen_kop"), uitleg: t("stop_sturen_uitleg"), ja: t("stop_ja"), nee: t("ga_door") });
  if (ja) void stopKlus();
}

export function versturen(): Beeld {
  const klus = staat.klus;
  const r = staat.route;
  if (!klus || !r) return { blad: h("div", null, kop(t("fout_kop"), t("fout_onbekend"))), halte: 2 };

  if (klus.fout) {
    return {
      blad: h(
        "div",
        { class: "smal stapel" },
        kop(t("sturen_fout_kop")),
        melding("fout", null, tk(klus.fout)),
        h("p", { class: "belofte-regel" }, icoon("schild"), t("verzonden_ongemoeid")),
      ),
      halte: 2,
      links: knop(t("sturen_fout_andere"), naarRoute, { soort: "stil", focus: "andere" }),
      rechts: knop(t("opnieuw"), () => void startVersturen(), { soort: "hoofd", focus: "opnieuw" }),
    };
  }

  const blok = voortgangsblok("voortgang_gedaan_kop");
  const dozen = dozenrij();
  const titel = h("h1", null, "");
  const onder = h("p", null, "");
  const codeVak = h("div", { class: "codevak" });
  const sleutel = h("div", { class: "sleutel-herinnering", "aria-live": "polite" });
  const sleutelvragen = staat.apparaat?.os === "mac" ? aantalSleutelvragen() : 0;
  let codeGetoond = false;
  let foutGezien = false;

  const ververs = (): void => {
    if (klus.fout && !foutGezien) {
      foutGezien = true;
      herteken();
      return;
    }
    const fase = klus.meter.laatste?.fase ?? "inpakken";
    const inpakken = fase === "inpakken" && r.soort !== "bestand";
    titel.textContent = r.soort === "bestand" ? t("sturen_kop_bestand") : inpakken ? t("sturen_kop_inpakken") : t("sturen_kop");
    onder.textContent =
      r.soort === "direct" ? `${t("sturen_naar", { naam: doelTekst() })}. ${t("sturen_laat_aan")}` : r.soort === "internet" ? t("sturen_laat_aan_internet") : t("sturen_laat_aan_bestand");
    if (r.soort === "internet" && r.code && !codeGetoond) {
      codeGetoond = true;
      vul(codeVak, internetcodeToon(r.code, r.qr));
    }
    vul(sleutel, inpakken && sleutelvragen ? melding("let-op", null, t("sturen_sleutel")) : null);
    blok.ververs(klus);
    dozen.ververs();
  };
  ververs();
  const stop = volg(ververs);

  return {
    blad: h("div", { class: `versturen${r.soort === "internet" ? " met-code" : ""}` }, h("div", { class: "kop" }, h("div", null, titel, onder)), codeVak, blok.el, sleutel, dozen.el),
    halte: 2,
    bezig: true,
    weg: stop,
    links: knop(t("stop"), () => void vraagStop(), { soort: "stil", focus: "stop" }),
  };
}

/** De dozen van wat er meegaat, op een rij: welke al weg is, welke nu gaat, welke nog wacht. */
function dozenrij(): { el: HTMLElement; ververs: () => void } {
  const mee = gekozen();
  const soortVan = new Map(mee.map((o) => [o.id, o.soort]));
  const soorten = SOORTEN.filter((s) => mee.some((o) => o.soort === s));
  const rijen = new Map<Soort, { li: HTMLElement; stand: HTMLElement }>();
  const el = h(
    "ol",
    { class: "dozenrij" },
    soorten.map((s) => {
      const stand = h("span", { class: "alleen-lezer" });
      const li = h("li", { class: "wacht" }, h("span", { class: "doos-plek" }, doosTegel(s), h("span", { class: "doos-vink" }, icoon("vink"))), h("span", { class: "doos-naam" }, groepNaam(s)), stand);
      rijen.set(s, { li, stand });
      return li;
    }),
  );
  return {
    el,
    ververs() {
      const klus = staat.klus;
      if (!klus) return;
      const begonnen = new Set<Soort>();
      for (const id of klus.gezien) {
        const s = soortVan.get(id);
        if (s) begonnen.add(s);
      }
      const nuId = klus.meter.laatste?.onderdeel ?? null;
      const nu = nuId ? (soortVan.get(nuId) ?? null) : null;
      for (const [s, r] of rijen) {
        const stand = klus.klaar || (begonnen.has(s) && s !== nu) ? "klaar" : s === nu ? "bezig" : "wacht";
        if (r.li.className !== stand) {
          r.li.className = stand;
          r.stand.textContent = stand === "klaar" ? t("zet_klaar") : stand === "bezig" ? t("bezig") : t("zet_wacht");
        }
      }
    },
  };
}

// ── Verzonden ──

export function verzonden(): Beeld {
  const r = staat.route;
  const klus = staat.klus;
  const mee = gekozen();
  const samenvatting = t("verzonden_som", { n: getal(mee.length), grootte: grootte(som(mee)), tijd: geduurd(klus?.seconden ?? 0) });
  let titel = t("verzonden_kop");
  let uitleg = t("verzonden_uitleg", { naam: doelTekst() });
  let extra: Kind = null;
  if (r?.soort === "internet") {
    titel = t("verzonden_kop_internet");
    uitleg = t("verzonden_uitleg_internet");
    extra = r.code ? internetcodeToon(r.code, r.qr) : null;
  } else if (r?.soort === "bestand") {
    titel = t("verzonden_kop_bestand");
    uitleg = t("verzonden_uitleg_bestand");
    const pad = r.pad ?? "";
    extra = h(
      "div",
      { class: "melding goed" },
      icoon("schijf"),
      h("div", { class: "inhoud" }, h("span", { class: "pad kiesbaar" }, pad), h("div", { class: "acties" }, knop(t("verzonden_toon"), () => openAdres(pad), { klasse: "klein", focus: "toon-bestand" }))),
    );
  }
  return {
    blad: h(
      "div",
      { class: "smal stapel verzonden" },
      h("div", { class: "klaar-kop" }, h("span", { class: "klaar-beeld", html: tekeningDicht }), h("div", null, h("h1", null, titel), h("p", null, uitleg))),
      extra,
      h("p", { class: "zacht cijfers" }, samenvatting),
      h("p", { class: "belofte-regel" }, icoon("schild"), t("verzonden_ongemoeid")),
    ),
    halte: 2,
    ritKlaar: true,
    links: knop(t("naar_begin"), naarWelkom, { soort: "stil", focus: "begin" }),
    rechts: knop(t("sluit_app"), sluitApp, { soort: "hoofd", focus: "sluit" }),
  };
}

/** Een dichte doos met plakband: alles is ingepakt en weg. */
const tekeningDicht = `<svg viewBox="0 0 120 110" aria-hidden="true" class="tekening">
<g class="t-doos">
<path d="M14 40l46-22 46 22v44l-46 22-46-22z" fill="var(--karton)"/>
<path d="M60 62v44L14 84V40z" fill="var(--karton-diep)"/>
<path d="M14 40l46 22 46-22-46-22z" fill="var(--karton-licht)"/>
<path d="M31 32l46 22v16l12-6V48L43 26z" fill="var(--band)"/>
</g>
<g class="t-vink">
<circle cx="92" cy="26" r="18" fill="var(--den)"/>
<path d="M83.500 26.500l6 6 11-12" fill="none" stroke="var(--op-den)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>
</g>
</svg>`;
