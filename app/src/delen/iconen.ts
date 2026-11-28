// Eigen pictogrammen en tekeningen. Alles is lijnwerk in één dikte; kleuren komen uit de stijl.

import { h } from "../ui";
import type { Soort } from "../model";

const lijn = (binnen: string, extra = ""): string =>
  `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false" ${extra}>${binnen}</svg>`;

export const svg = {
  vink: lijn('<path d="M5 12.5l4.5 4.5L19 7.5"/>'),
  kruis: lijn('<path d="M6 6l12 12M18 6L6 18"/>'),
  pijl_rechts: lijn('<path d="M5 12h14M13 6l6 6-6 6"/>'),
  pijl_links: lijn('<path d="M19 12H5M11 6l-6 6 6 6"/>'),
  winkel: lijn('<path d="M9 6l6 6-6 6"/>'),
  uitroep: lijn('<path d="M12 3.5l9.5 16.5h-19z"/><path d="M12 10v4.5M12 17.4v.1"/>'),
  info: lijn('<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.6v.1"/>'),
  schild: lijn('<path d="M12 3l7.5 3v5.5c0 4.6-3 8-7.5 9.5-4.5-1.500-7.500-4.900-7.500-9.500V6z"/><path d="M8.800 12.200l2.300 2.300 4.200-4.400"/>'),
  slot: lijn('<rect x="5" y="10.500" width="14" height="10" rx="2.500"/><path d="M8 10.500V8a4 4 0 0 1 8 0v2.500"/>'),
  terugdraai: lijn('<path d="M4 8h10.500a5.500 5.500 0 0 1 0 11H8"/><path d="M8 4L4 8l4 4"/>'),
  bewaar: lijn('<path d="M12 4v11M7.500 10.500L12 15l4.500-4.500"/><path d="M5 19.500h14"/>'),
  open_buiten: lijn('<path d="M14 5h5v5M19 5l-8 8"/><path d="M10 6H6.500A1.500 1.500 0 0 0 5 7.500v10A1.500 1.500 0 0 0 6.500 19h10a1.500 1.500 0 0 0 1.500-1.500V14"/>'),
  kopie: lijn('<rect x="8.500" y="8.500" width="11" height="11" rx="2.500"/><path d="M15.500 5.500v-.5A1.500 1.500 0 0 0 14 3.500H6A1.500 1.500 0 0 0 4.500 5v8A1.500 1.500 0 0 0 6 14.500h.5"/>'),
  oog: lijn('<path d="M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12z"/><circle cx="12" cy="12" r="2.800"/>'),
  oog_dicht: lijn('<path d="M4 4l16 16"/><path d="M9.500 5.900A8.700 8.700 0 0 1 12 5.500c6 0 9.500 6.500 9.500 6.500a15 15 0 0 1-2.700 3.500M6.200 7.700A14.700 14.700 0 0 0 2.500 12S6 18.500 12 18.500c1.300 0 2.500-.3 3.600-.8"/>'),
  wereld: lijn('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.800 2.500 4 5.500 4 9s-1.200 6.500-4 9c-2.800-2.500-4-5.500-4-9s1.200-6.500 4-9z"/>'),
  schijf: lijn('<rect x="7" y="9" width="10" height="12" rx="2"/><path d="M9 9V4.500h6V9M11 6.500v.1M13 6.500v.1"/>'),
  laptop: lijn('<rect x="4.500" y="5" width="15" height="10.500" rx="2"/><path d="M2.500 19h19"/>'),
  zoek: lijn('<circle cx="11" cy="11" r="6.500"/><path d="M16 16l4.500 4.500"/>'),
  map: lijn('<path d="M3.500 7A1.500 1.500 0 0 1 5 5.500h4.200l2 2.300H19A1.500 1.500 0 0 1 20.500 9.300V17A1.500 1.500 0 0 1 19 18.500H5A1.500 1.500 0 0 1 3.500 17z"/>'),
  sleutel: lijn('<circle cx="8" cy="15" r="4"/><path d="M11 12l8.500-8.500M16 7l2.500 2.500M13.500 9.500l2 2"/>'),
  klok: lijn('<circle cx="12" cy="12" r="9"/><path d="M12 7v5.500l3.500 2"/>'),
  min: lijn('<path d="M6 12h12"/>'),
  // Vensterknoppen voor Windows.
  venster_klein: '<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M1.500 6.500h9" stroke="currentColor" stroke-width="1.100" fill="none"/></svg>',
  venster_groot: '<svg viewBox="0 0 12 12" aria-hidden="true"><rect x="1.500" y="1.500" width="9" height="9" rx="1" stroke="currentColor" stroke-width="1.100" fill="none"/></svg>',
  venster_sluit: '<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M1.500 1.500l9 9M10.500 1.500l-9 9" stroke="currentColor" stroke-width="1.100" fill="none"/></svg>',
} as const;

export type IcoonNaam = keyof typeof svg;

export function icoon(naam: IcoonNaam, klasse = ""): HTMLElement {
  return h("span", { class: `icoon ${klasse}`.trim(), html: svg[naam], "aria-hidden": "true" });
}

/** De opdruk op de doos van elke groep. */
const druk: Record<Soort, string> = {
  apps: '<rect x="4.500" y="4.500" width="6" height="6" rx="1.600"/><rect x="13.500" y="4.500" width="6" height="6" rx="1.600"/><rect x="4.500" y="13.500" width="6" height="6" rx="1.600"/><rect x="13.500" y="13.500" width="6" height="6" rx="1.600"/>',
  app_gegevens: '<path d="M4 8h9M17.500 8H20M4 16h2.500M11 16h9"/><circle cx="15.200" cy="8" r="2.200"/><circle cx="8.800" cy="16" r="2.200"/>',
  browsers: '<circle cx="12" cy="12" r="8.500"/><path d="M3.500 12h17M12 3.500c2.600 2.400 3.800 5.200 3.800 8.500s-1.200 6.100-3.800 8.500c-2.600-2.400-3.800-5.200-3.800-8.500s1.200-6.100 3.800-8.500z"/>',
  sleutels: '<circle cx="8" cy="15.500" r="4"/><path d="M11 12.500L19.500 4M16 7.500l2.500 2.500M13.500 10l2 2"/>',
  systeem: '<circle cx="12" cy="12" r="3.200"/><path d="M12 3.500v2.600M12 17.900v2.600M3.500 12h2.600M17.900 12h2.600M6 6l1.800 1.800M16.200 16.200L18 18M18 6l-1.800 1.800M7.800 16.200L6 18"/>',
  bestanden: '<path d="M3.500 7.200A1.700 1.700 0 0 1 5.200 5.500h4l2 2.300h7.600a1.700 1.700 0 0 1 1.700 1.700v7.300a1.700 1.700 0 0 1-1.700 1.700H5.200a1.700 1.700 0 0 1-1.700-1.700z"/>',
  ontwikkelaar: '<path d="M5 8l5 4-5 4M12.500 16.500H19"/>',
};

/** De opdruk los, voor in een rij. */
export function drukSvg(soort: Soort): string {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${druk[soort]}</svg>`;
}

/** Een kleine verhuisdoos met de opdruk van de groep. */
export function doosTegel(soort: Soort, klein = false): HTMLElement {
  return h("span", {
    class: `doos-tegel${klein ? " klein" : ""}`,
    "aria-hidden": "true",
    html: `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${druk[soort]}</svg>`,
  });
}

/** Het merkteken: een doos met plakband. */
export const merkSvg = `<svg viewBox="0 0 24 24" aria-hidden="true">
<path d="M3 8.200 12 4l9 4.200v9.300L12 21.500 3 17.500z" fill="var(--karton)"/>
<path d="M12 12.300V21.500L3 17.500V8.200z" fill="var(--karton-diep)"/>
<path d="M3 8.200 12 12.300l9-4.100L12 4z" fill="var(--karton-licht)"/>
<path d="M6.300 6.650 15.400 10.750v3.400l2.400-1.100V9.650L8.700 5.550z" fill="var(--band)"/>
</svg>`;

// ── De twee tekeningen op Welkom ──
// Samen vertellen ze het verhaal: het oude apparaat is vol en blijft vol, het nieuwe begint leeg en
// krijgt precies dezelfde tegels op precies dezelfde plek. De tekening zoals hij hier staat is het
// eindbeeld (beide schermen vol); delen/hop.ts zet bij het starten de beginstand en speelt het verhaal.

/** De zes tegels op het scherm: kolom, rij en kleur. Op beide apparaten gelijk. */
const TEGELS: [number, number, string][] = [
  [0, 0, "a"],
  [1, 0, "b"],
  [2, 0, "c"],
  [0, 1, "c"],
  [1, 1, "a"],
  [2, 1, "b"],
];

/** Waar de delen staan, in eenheden van de tekening (240 bij 150). hop.ts rekent hiermee. */
export const TEKENING = {
  /** Linkerkant van het scherm en van de voorkant van de doos, per apparaat. */
  oud: { scherm: 14, doos: 158 },
  nieuw: { scherm: 106, doos: 20 },
  /** Midden van de opening van de doos, gerekend vanaf de linkerkant van de doos. */
  opening: { x: 35, y: 74 },
  /** Onderkant van de doos, voor het veren. */
  voet: { x: 31, y: 134 },
  /** Midden van een tegel, gerekend vanaf de linkerkant van het scherm. */
  tegel: (kolom: number, rij: number): { x: number; y: number } => ({ x: 14 + kolom * 34 + 12, y: 30 + rij * 34 + 12 }),
  tegels: TEGELS.map(([kolom, rij]) => ({ kolom, rij })),
};

function tekening(wie: "oud" | "nieuw"): string {
  const sx = TEKENING[wie].scherm;
  const dx = TEKENING[wie].doos;
  const plek = (kolom: number, rij: number): string => `x="${sx + 14 + kolom * 34}" y="${30 + rij * 34}" width="24" height="24" rx="6"`;
  const oorsprong = `style="transform-origin:${dx + TEKENING.voet.x}px ${TEKENING.voet.y}px"`;

  const laptop = `<rect x="${sx}" y="14" width="120" height="92" rx="10" fill="var(--teken-scherm)" stroke="var(--inkt)" stroke-width="2.500"/>
<path d="M${sx - 12} 114h144l-7 10a6 6 0 0 1-5 2.600H${sx}a6 6 0 0 1-5-2.600z" fill="var(--teken-voet)" stroke="var(--inkt)" stroke-width="2.500" stroke-linejoin="round"/>`;

  // Lege plekken: alleen te zien zolang het nieuwe apparaat nog niet gevuld is.
  const leeg =
    wie === "nieuw"
      ? `<g fill="none" stroke="var(--teken-leeg)" stroke-width="2" stroke-dasharray="4 4">${TEGELS.map(([k, r]) => `<rect class="t-leeg" ${plek(k, r)}/>`).join("")}</g>`
      : "";
  const vol = wie === "oud" ? TEGELS.map(([k, r, kleur]) => `<rect class="t-vol" ${plek(k, r)} fill="var(--teken-${kleur})"/>`).join("") : "";

  // De doos in twee delen, zodat tegels achter de voorkant in de doos kunnen verdwijnen en eruit komen.
  const achter = `<g class="t-doos-deel" ${oorsprong}>
<path d="M${dx} 80h62l8-12h-62z" fill="var(--karton-diep)"/>
<path d="M${dx} 80l8-12-16-9-9 13z" fill="var(--karton-licht)" stroke="var(--karton-diep)" stroke-width="1.200" stroke-linejoin="round"/>
<path d="M${dx + 62} 80l8-12 11 4-6 13z" fill="var(--karton-licht)" stroke="var(--karton-diep)" stroke-width="1.200" stroke-linejoin="round"/>
</g>`;
  const voor = `<g class="t-doos-deel" ${oorsprong}>
<rect x="${dx}" y="80" width="62" height="54" rx="3" fill="var(--karton)"/>
<rect x="${dx + 25}" y="80" width="12" height="14" fill="var(--band)"/>
<rect x="${dx + 8}" y="108" width="28" height="17" rx="2.500" fill="var(--teken-etiket)"/>
<path d="M${dx + 13} 114h18M${dx + 13} 119.500h11" stroke="var(--karton-druk)" stroke-width="2" stroke-linecap="round"/>
</g>`;

  // Tussen de twee delen van de doos: wat erin gaat (oud) en wat eruit komt (nieuw).
  const lading =
    wie === "oud"
      ? TEGELS.map(([k, r, kleur]) => `<g class="t-kopie"><rect ${plek(k, r)} fill="var(--teken-${kleur})"/></g>`).join("")
      : TEGELS.map(([k, r, kleur]) => `<g class="t-tegel"><rect ${plek(k, r)} fill="var(--teken-${kleur})"/></g>`).join("");

  return `<svg viewBox="0 0 240 150" aria-hidden="true" class="tekening">
${laptop}
${leeg}${vol}
${achter}
${lading}
${voor}
</svg>`;
}

/** Tekening bij "Mijn oude apparaat": een vol scherm, en de doos waar kopieën in gaan. */
export const tekeningOud = tekening("oud");

/** Tekening bij "Mijn nieuwe apparaat": de doos is aangekomen en het scherm is net zo vol als het oude. */
export const tekeningNieuw = tekening("nieuw");

/** Tekening bij Klaar: een lege, opengevouwen doos met een vink. De vink staat achter de voorkant,
 * zodat hij bij binnenkomst uit de doos omhoog kan komen. */
export const tekeningKlaar = `<svg viewBox="0 0 120 110" aria-hidden="true" class="tekening">
<path d="M22 52h76l10-14H12z" fill="var(--karton-diep)"/>
<path d="M22 52l-10-14-12 8 9 14z" fill="var(--karton-licht)" stroke="var(--karton-diep)" stroke-width="1.200" stroke-linejoin="round" transform="translate(4 0)"/>
<path d="M98 52l10-14 10 9-9 13z" fill="var(--karton-licht)" stroke="var(--karton-diep)" stroke-width="1.200" stroke-linejoin="round"/>
<g class="t-vink">
<circle cx="60" cy="27" r="22" fill="var(--den)"/>
<path d="M49.500 27.500l7.500 7.500 13.500-14.500" fill="none" stroke="var(--op-den)" stroke-width="4.500" stroke-linecap="round" stroke-linejoin="round"/>
</g>
<rect x="22" y="52" width="76" height="52" rx="3" fill="var(--karton)"/>
<rect x="54" y="52" width="12" height="9" fill="var(--band)"/>
</svg>`;
