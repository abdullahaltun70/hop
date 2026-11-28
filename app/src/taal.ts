// Taal: Nederlands en Engels, gekozen naar de systeemtaal, te wisselen.

import type { Tekst } from "./model";
import { teksten, type Sleutel } from "./teksten";

export type Taal = "nl" | "en";

let huidig: Taal = "nl";
const volgers = new Set<() => void>();

export function taal(): Taal {
  return huidig;
}

export function systeemTaal(): Taal {
  const talen = navigator.languages?.length ? navigator.languages : [navigator.language];
  for (const code of talen) {
    const kort = code.toLowerCase().slice(0, 2);
    if (kort === "nl") return "nl";
    if (kort === "en") return "en";
  }
  return "en";
}

export function zetTaal(nieuw: Taal, onthoud = true): void {
  huidig = nieuw;
  document.documentElement.lang = nieuw;
  if (onthoud) {
    try {
      localStorage.setItem("verhuis.taal", nieuw);
    } catch {
      // Geen opslag: de keuze geldt dan tot de app sluit.
    }
  }
  for (const f of volgers) f();
}

export function bewaardeTaal(): Taal | null {
  try {
    const v = localStorage.getItem("verhuis.taal");
    return v === "nl" || v === "en" ? v : null;
  } catch {
    return null;
  }
}

export function bijTaalwissel(f: () => void): () => void {
  volgers.add(f);
  return () => volgers.delete(f);
}

/** Vaste tekst van het scherm, met invulplekken als {naam}. */
export function t(sleutel: Sleutel, waarden?: Record<string, string | number>): string {
  const paar = teksten[sleutel];
  let uit: string = paar[huidig === "nl" ? 0 : 1];
  if (waarden) {
    for (const [naam, waarde] of Object.entries(waarden)) {
      uit = uit.split(`{${naam}}`).join(String(waarde));
    }
  }
  return uit;
}

/** Tekst uit de kern, in de taal van het scherm. */
export function tk(tekst: Tekst | null | undefined): string {
  if (!tekst) return "";
  return (huidig === "nl" ? tekst.nl : tekst.en) || tekst.nl || tekst.en;
}

/** Enkelvoud of meervoud. */
export function mv(n: number, enkel: Sleutel, meer: Sleutel, waarden?: Record<string, string | number>): string {
  return t(n === 1 ? enkel : meer, { n: getal(n), ...waarden });
}

function landcode(): string {
  return huidig === "nl" ? "nl-NL" : "en-GB";
}

export function getal(n: number, decimalen = 0): string {
  return new Intl.NumberFormat(landcode(), {
    minimumFractionDigits: decimalen,
    maximumFractionDigits: decimalen,
  }).format(n);
}

/** Grootte in gewone woorden: "1,8 GB", "640 MB". Leeg bij nul. */
export function grootte(bytes: number): string {
  if (!bytes || bytes < 0) return "";
  const kb = 1000;
  if (bytes < kb * kb) return `${getal(Math.max(1, Math.round(bytes / kb)))} kB`;
  if (bytes < kb * kb * kb) return `${getal(Math.round(bytes / (kb * kb)))} MB`;
  const gb = bytes / (kb * kb * kb);
  return `${getal(gb, gb < 10 ? 1 : 0)} GB`;
}

/** Resterende tijd in gewone woorden, naar boven afgerond. */
export function duur(seconden: number): string {
  if (!isFinite(seconden) || seconden < 0) return "";
  if (seconden < 50) return t("duur_seconden");
  const minuten = Math.ceil(seconden / 60);
  if (minuten < 60) return mv(minuten, "duur_minuut", "duur_minuten");
  const uren = Math.floor(minuten / 60);
  const rest = Math.round((minuten - uren * 60) / 5) * 5;
  if (rest === 0 || rest === 60) return mv(rest === 60 ? uren + 1 : uren, "duur_uur", "duur_uren");
  return t("duur_uur_minuten", { u: uren, m: rest });
}

/** Hoe lang iets heeft geduurd: "23 minuten". */
export function geduurd(seconden: number): string {
  if (seconden < 90) return mv(Math.max(1, Math.round(seconden)), "duur_seconde_n", "duur_seconden_n");
  const minuten = Math.round(seconden / 60);
  if (minuten < 60) return mv(minuten, "duur_minuut", "duur_minuten");
  const uren = Math.floor(minuten / 60);
  const rest = minuten - uren * 60;
  if (rest === 0) return mv(uren, "duur_uur", "duur_uren");
  return t("duur_uur_minuten", { u: uren, m: rest });
}
