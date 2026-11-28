// Het vaste deel van het venster: titelbalk, de rit, het scherm en de voet.

import { h, vul, zegAan, type Kind } from "./ui";
import { t, taal, zetTaal, type Taal } from "./taal";
import type { Sleutel } from "./teksten";
import { staat } from "./staat";
import { icoon, merkSvg, svg } from "./delen/iconen";
import { VORM, boog, helemaalStil, rustig, speel } from "./beweging";
import { haalIn, magStoren, update, volgUpdate } from "./bijwerken";
import { openPaneel, paneelOpen } from "./delen/overhop";
import { volg } from "./staat";

export interface Beeld {
  /** De inhoud van het scherm. */
  blad: HTMLElement;
  /** Knoppen en samenvatting onderaan. */
  links?: Kind;
  rechts?: Kind;
  /** Bij welke halte van de rit dit scherm hoort (0 is de eerste); null verbergt de rit. */
  halte?: number | null;
  /** De hele rit is klaar. */
  ritKlaar?: boolean;
  /** Er wordt nu gewerkt (versturen, ontvangen, neerzetten): het doosje in de rit huppelt mee. */
  bezig?: boolean;
  /** Opruimen als het scherm verdwijnt. */
  weg?: () => void;
  /** Eén keer, als het scherm net binnen is (niet bij opnieuw tekenen): voor een feestje of een teller. */
  binnen?: () => void;
}

export type Scherm = () => Beeld;

export type SchermNaam =
  | "welkom"
  | "toegang"
  | "overzicht"
  | "route"
  | "code"
  | "bestand"
  | "voorbereiden"
  | "versturen"
  | "verzonden"
  | "ontvangen"
  | "internetcode"
  | "openbestand"
  | "binnenkomen"
  | "watkomt"
  | "neerzetten"
  | "klaar"
  | "teruggezet";

const schermen = new Map<SchermNaam, Scherm>();
let huidig: SchermNaam = "welkom";
let opruimen: (() => void) | undefined;
let eersteBeeld = true;
let komtKlok = 0;

/** Waar een scherm in het verloop staat. Daaruit volgt de richting van de overgang. */
const PLEK: Record<SchermNaam, number> = {
  welkom: 0,
  toegang: 1,
  overzicht: 2,
  route: 3,
  code: 4,
  bestand: 4,
  voorbereiden: 5,
  versturen: 6,
  verzonden: 7,
  ontvangen: 1,
  internetcode: 2,
  openbestand: 2,
  binnenkomen: 3,
  watkomt: 4,
  neerzetten: 5,
  klaar: 6,
  teruggezet: 7,
};

type Richting = "vooruit" | "terug" | "op";

const RIT_OUD: Sleutel[] = ["rit_kiezen", "rit_verbinden", "rit_versturen"];
const RIT_NIEUW: Sleutel[] = ["rit_ontvangen", "rit_bekijken", "rit_neerzetten", "rit_klaar"];

export function registreer(naam: SchermNaam, scherm: Scherm): void {
  schermen.set(naam, scherm);
}

export function huidigScherm(): SchermNaam {
  return huidig;
}

function el<T extends HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

function tekenRit(halte: number | null | undefined, klaar: boolean): void {
  const rit = el<HTMLOListElement>("rit");
  if (halte === null || halte === undefined || !staat.rol) {
    rit.hidden = true;
    vul(rit);
    return;
  }
  const namen = staat.rol === "oud" ? RIT_OUD : RIT_NIEUW;
  // Waar het doosje nu staat, om het straks naar de nieuwe halte te laten hoppen.
  const oudeDoos = rit.hidden || rustig() ? null : (rit.querySelector<HTMLElement>("li.nu .stip")?.getBoundingClientRect() ?? null);
  const oudeHalte = rit.dataset.halte ?? "";
  rit.hidden = false;
  rit.dataset.halte = klaar ? "klaar" : String(halte);
  rit.setAttribute("aria-label", t("rit_label"));
  vul(
    rit,
    namen.map((sleutel, i) => {
      const gehad = klaar || i < halte;
      const nu = !klaar && i === halte;
      return h(
        "li",
        { class: gehad ? "gehad" : nu ? "nu" : "", "aria-current": nu ? "step" : null },
        h("span", { class: "stip" }),
        h("span", { class: "naam" }, t(sleutel)),
      );
    }),
  );
  if (rit.dataset.halte === oudeHalte) return;
  const doos = rit.querySelector<HTMLElement>("li.nu .stip");
  if (doos && oudeDoos) {
    const dx = oudeDoos.left - doos.getBoundingClientRect().left;
    if (Math.abs(dx) > 2) speel(doos, boog(dx, 0, 0, 0, 9, dx > 0 ? 5 : -5), { duration: 420 });
  } else if (doos) {
    speel(doos, [{ transform: "scale(0.3)", opacity: 0 }, { transform: "none", opacity: 1 }], { duration: 320, easing: VORM.veer });
  }
  // De halte die net gehaald is krijgt een tikje.
  const gehad = rit.querySelectorAll<HTMLElement>("li.gehad .stip");
  const laatste = gehad[gehad.length - 1];
  if (laatste && oudeHalte !== "") speel(laatste, [{ transform: "scale(0.4)" }, { transform: "none" }], { duration: 360, easing: VORM.veer, delay: 120 });
}

/** Het oude blad verdwijnt als schim: zonder knoppen, en zonder dat iemand erop hoeft te wachten. */
function laatGaan(blad: HTMLElement, richting: Richting, scroll: number, naam: SchermNaam): void {
  const schim = el<HTMLElement>("schim");
  schim.replaceChildren();
  if (helemaalStil()) return;
  blad.classList.remove("komt");
  blad.inert = true;
  for (const x of blad.querySelectorAll("[id], [data-focus]")) {
    x.removeAttribute("id");
    x.removeAttribute("data-focus");
  }
  blad.style.marginTop = `${-scroll}px`;
  schim.dataset.scherm = naam;
  schim.appendChild(blad);
  const naar = rustig() ? "none" : richting === "vooruit" ? "translateX(-30px)" : richting === "terug" ? "translateX(30px)" : "translateY(-8px)";
  // Kort en snel weg: het oude blad is al bijna verdwenen als het nieuwe binnenkomt, zodat er
  // nooit twee teksten door elkaar staan.
  const weg = blad.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: naar }], { duration: 130, easing: "ease-out", fill: "forwards" });
  const ruim = (): void => blad.remove();
  weg.finished.then(ruim, ruim);
}

/**
 * Het pilletje "Nieuwe versie". Het staat er alleen als er een nieuwe versie is en er niets loopt:
 * tijdens scannen, versturen, ontvangen of neerzetten blijft de titelbalk zoals hij was.
 */
function tekenUpdateknop(): void {
  const pil = document.getElementById("nieuwpil") as HTMLButtonElement | null;
  if (!pil) return;
  const toon = update.nieuw !== null && update.stand === "rust" && magStoren();
  if (toon) {
    const tekst = pil.querySelector<HTMLElement>(".pil-tekst");
    if (tekst) tekst.textContent = t("update_pil");
    pil.setAttribute("aria-label", t("update_pil_label", { v: update.nieuw?.versie ?? "" }));
    pil.title = t("update_bekijk");
  }
  if (pil.hidden === toon) {
    pil.hidden = !toon;
    if (toon) speel(pil, [{ opacity: 0, transform: "translateY(-8px) scale(0.9)" }, { opacity: 1, transform: "none" }], { duration: 420, easing: VORM.veer });
  }
  haalIn();
  // Net bijgewerkt: laat één keer zien wat er nieuw is, zodra er niets loopt.
  if (update.bijgewerktVan && magStoren() && !paneelOpen() && document.querySelector("#scherm > .blad")) openPaneel("bijgewerkt");
}

function tekenTitelbalk(): void {
  const knop = el<HTMLButtonElement>("taalknop");
  knop.textContent = t("taal_kort");
  knop.setAttribute("aria-label", t("taal_knop"));
  knop.title = t("taal_knop");
  const over = el<HTMLButtonElement>("overknop");
  over.setAttribute("aria-label", t("over_knop"));
  over.title = t("over_knop");
  tekenUpdateknop();
  document.title = t("app_naam");
  for (const [id, sleutel] of [
    ["venster-klein", "venster_klein"],
    ["venster-groot", "venster_groot"],
    ["venster-sluit", "venster_sluit"],
  ] as const) {
    const k = document.getElementById(id);
    if (k) {
      k.setAttribute("aria-label", t(sleutel));
      k.title = t(sleutel);
    }
  }
}

function teken(naam: SchermNaam, metFocus: boolean): void {
  const maak = schermen.get(naam);
  if (!maak) throw new Error(`Onbekend scherm: ${naam}`);
  opruimen?.();
  opruimen = undefined;
  const vorige = huidig;
  huidig = naam;
  const beeld = maak();
  opruimen = beeld.weg;

  const scherm = el<HTMLElement>("scherm");
  const oudBlad = scherm.firstElementChild as HTMLElement | null;
  const oudeScroll = scherm.scrollTop;
  beeld.blad.classList.add("blad");
  if (metFocus) {
    // Vooruit komt van rechts, terug van links; hetzelfde scherm opnieuw komt rustig omhoog.
    const richting: Richting = eersteBeeld || PLEK[naam] === PLEK[vorige] ? "op" : PLEK[naam] > PLEK[vorige] ? "vooruit" : "terug";
    scherm.dataset.richting = richting;
    beeld.blad.classList.add("komt");
    window.clearTimeout(komtKlok);
    // Daarna is het blad gewoon een blad: wat later nog verandert komt niet opnieuw binnen.
    komtKlok = window.setTimeout(() => beeld.blad.classList.remove("komt"), 1600);
    if (oudBlad) laatGaan(oudBlad, richting, oudeScroll, vorige);
  } else {
    beeld.blad.style.animation = "none";
  }
  eersteBeeld = false;
  vul(scherm, beeld.blad);
  scherm.scrollTop = metFocus ? 0 : oudeScroll;
  scherm.dataset.scherm = naam;

  const voet = el<HTMLElement>("voet");
  const heeftVoet = Boolean(beeld.links) || Boolean(beeld.rechts);
  vul(
    voet,
    heeftVoet ? [h("div", { class: "links" }, beeld.links ?? null), h("div", { class: "rechts" }, beeld.rechts ?? null)] : null,
  );
  if (metFocus) {
    for (const deel of voet.children) speel(deel, [{ opacity: 0 }, { opacity: 1 }], { duration: 240, delay: 60 }, true);
  }

  tekenRit(beeld.halte, Boolean(beeld.ritKlaar));
  el<HTMLElement>("rit").classList.toggle("bezig", Boolean(beeld.bezig));
  tekenTitelbalk();

  if (metFocus) beeld.binnen?.();

  if (metFocus) {
    const kop = beeld.blad.querySelector<HTMLElement>("h1");
    if (kop) {
      kop.tabIndex = -1;
      kop.focus({ preventScroll: true });
      zegAan(kop.textContent ?? "");
    }
  }
}

/** Ga naar een ander scherm. */
export function ga(naam: SchermNaam): void {
  teken(naam, true);
}

/** Teken het huidige scherm opnieuw, bijvoorbeeld na een taalwissel. Focus blijft waar hij was. */
export function herteken(): void {
  const actief = document.activeElement as HTMLElement | null;
  const sleutel = actief?.dataset?.focus;
  teken(huidig, false);
  if (sleutel) {
    document.querySelector<HTMLElement>(`[data-focus="${CSS.escape(sleutel)}"]`)?.focus({ preventScroll: true });
  }
}

/** Zet het vaste deel van het venster neer. Eén keer, bij het opstarten. */
export function bouwKader(): void {
  const app = el<HTMLElement>("app");
  const os = staat.nepSchil ?? staat.apparaat?.os ?? "mac";
  const inSchil = staat.inSchil || staat.nepSchil !== null;
  document.documentElement.classList.add(os === "windows" ? "os-windows" : "os-mac");
  if (inSchil) document.documentElement.classList.add("in-schil");

  const vensterknoppen =
    os === "windows" && inSchil
      ? h(
          "div",
          { class: "vensterknoppen" },
          h("button", { class: "vensterknop", id: "venster-klein", type: "button", html: svg.venster_klein, onclick: () => venster("klein") }),
          h("button", { class: "vensterknop", id: "venster-groot", type: "button", html: svg.venster_groot, onclick: () => venster("groot") }),
          h("button", { class: "vensterknop sluit", id: "venster-sluit", type: "button", html: svg.venster_sluit, onclick: () => venster("sluit") }),
        )
      : null;

  vul(
    app,
    h(
      "header",
      { class: "titelbalk", "data-tauri-drag-region": true },
      h("div", { class: "merk", "data-tauri-drag-region": true }, h("span", { html: merkSvg, "aria-hidden": "true" }), h("span", null, "Hop")),
      h("ol", { class: "rit", id: "rit", hidden: true }),
      h(
        "div",
        { class: "titel-rechts", "data-tauri-drag-region": true },
        h(
          "button",
          { class: "nieuwpil", id: "nieuwpil", type: "button", hidden: true, "data-focus": "nieuwpil", onclick: () => openPaneel("update") },
          h("span", { class: "pil-stip", "aria-hidden": "true" }),
          h("span", { class: "pil-tekst" }),
        ),
        h("button", { class: "balkknop", id: "overknop", type: "button", "data-focus": "overknop", html: svg.info, onclick: () => openPaneel("over") }),
        h("button", {
          class: "taalknop",
          id: "taalknop",
          type: "button",
          "data-focus": "taalknop",
          onclick: () => {
            const nieuw: Taal = taal() === "nl" ? "en" : "nl";
            zetTaal(nieuw);
          },
        }),
        vensterknoppen,
      ),
    ),
    h("main", { class: "scherm", id: "scherm" }),
    h("div", { class: "scherm schim", id: "schim", "aria-hidden": "true" }),
    h("footer", { class: "voet", id: "voet" }),
    h("div", { class: "alleen-lezer", id: "omroep", "aria-live": "polite" }),
    h("div", { class: "alleen-lezer", id: "omroep-nu", "aria-live": "assertive" }),
  );
  // Het pilletje volgt zowel het bijwerken als de stand van de app (loopt er iets of niet).
  volgUpdate(tekenUpdateknop);
  volg(tekenUpdateknop);
}

async function venster(wat: "klein" | "groot" | "sluit"): Promise<void> {
  if (!staat.inSchil) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  if (wat === "klein") await w.minimize();
  else if (wat === "groot") await w.toggleMaximize();
  else await w.close();
}

/** Sluit de app (in de proefstand gebeurt er niets). */
export function sluitApp(): void {
  void venster("sluit");
}

// ── Venstertje met een vraag ──

export interface VraagKeuze {
  kop: string;
  uitleg: string;
  ja: string;
  nee: string;
  /** De ja-knop doet iets dat niet zomaar terug kan. */
  gevaar?: boolean;
}

/** Stelt een vraag en geeft true bij ja. Escape en de nee-knop geven false. */
export function vraag(k: VraagKeuze): Promise<boolean> {
  return new Promise((klaar) => {
    const kopId = "vraag-kop";
    const uitlegId = "vraag-uitleg";
    const d = h(
      "dialog",
      { class: "vraag", "aria-labelledby": kopId, "aria-describedby": uitlegId },
      h(
        "div",
        { class: "binnen" },
        h("h2", { id: kopId }, k.kop),
        h("p", { id: uitlegId }, k.uitleg),
        h(
          "div",
          { class: "acties" },
          h("button", { class: `knop ${k.gevaar ? "gevaar-vol" : ""}`, type: "button", "data-antwoord": "ja", onclick: () => d.close("ja") }, k.ja),
          h("button", { class: "knop hoofd", type: "button", "data-antwoord": "nee", autofocus: true, onclick: () => d.close("nee") }, k.nee),
        ),
      ),
    );
    d.addEventListener("close", () => {
      const ja = d.returnValue === "ja";
      d.remove();
      klaar(ja);
    });
    document.body.appendChild(d);
    d.showModal();
  });
}

// ── Kleine bouwstenen die elk scherm gebruikt ──

export function kop(titel: string, uitleg?: Kind, rechts?: Kind): HTMLElement {
  return h("div", { class: "kop" }, h("div", null, h("h1", null, titel), uitleg ? h("p", null, uitleg) : null), rechts ?? null);
}

export function knop(
  tekst: string,
  bij: () => void,
  opties: { soort?: "hoofd" | "gewoon" | "stil"; icoon?: keyof typeof svg; achter?: keyof typeof svg; klasse?: string; uit?: boolean; focus?: string } = {},
): HTMLButtonElement {
  const klasse = ["knop", opties.soort === "hoofd" ? "hoofd" : opties.soort === "stil" ? "stil" : "", opties.klasse ?? ""].filter(Boolean).join(" ");
  return h(
    "button",
    { class: klasse, type: "button", onclick: bij, disabled: opties.uit ?? false, "data-focus": opties.focus ?? null },
    opties.icoon ? icoon(opties.icoon) : null,
    h("span", null, tekst),
    opties.achter ? icoon(opties.achter) : null,
  );
}

export function melding(soort: "fout" | "let-op" | "goed" | "gewoon", titel: string | null, tekst: Kind, acties?: Kind): HTMLElement {
  const beeld = soort === "fout" ? "uitroep" : soort === "let-op" ? "info" : soort === "goed" ? "vink" : "info";
  return h(
    "div",
    { class: `melding ${soort === "gewoon" ? "" : soort}`.trim(), role: soort === "fout" ? "alert" : null },
    icoon(beeld),
    h("div", { class: "inhoud" }, titel ? h("strong", null, titel) : null, tekst ? h("div", null, tekst) : null, acties ? h("div", { class: "acties" }, acties) : null),
  );
}
