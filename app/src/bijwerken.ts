// Bijwerken vanuit de app: welke versie draait er, is er een nieuwe, en wat is er nieuw.
//
// Regels:
// - Bij het starten en daarna elke zes uur kijken of er een nieuwe versie is.
// - Nooit storen of bijwerken terwijl er iets loopt (scannen, versturen, ontvangen, neerzetten):
//   het aanbod wacht tot dat klaar is.
// - Na een update laat de app één keer zien wat er nieuw is.
// Dit bestand kent geen schermen; het paneel staat in delen/overhop.ts.

import wijzigingen from "./wijzigingen.json";
import { isTekst, type Tekst, type Uitgave } from "./model";
import { teksten } from "./teksten";
import { erLooptIets, staat } from "./staat";

const ZES_UUR = 6 * 60 * 60 * 1000;
const SLEUTEL = "hop.versie";

/** Alle uitgaven, de nieuwste bovenaan. */
export const UITGAVEN: Uitgave[] = wijzigingen as Uitgave[];

export const update = {
  /** De versie die nu draait. */
  versie: UITGAVEN[0]?.versie ?? "",
  /** Er is een nieuwere versie. */
  nieuw: null as Uitgave | null,
  /** Wat er nu gebeurt. */
  stand: "rust" as "rust" | "zoeken" | "ophalen" | "herstart",
  gedaan: 0,
  totaal: 0,
  fout: null as Tekst | null,
  /** De app is net bijgewerkt vanaf deze versie en heeft dat nog niet laten zien. */
  bijgewerktVan: null as string | null,
  /** Er moest gezocht worden terwijl er iets liep; dat gebeurt zodra het rustig is. */
  uitgesteld: false,
};

const volgers = new Set<() => void>();

/** Laat de titelbalk en een open paneel weten dat er iets veranderd is. */
function meldUpdate(): void {
  for (const f of [...volgers]) f();
}

export function volgUpdate(f: () => void): () => void {
  volgers.add(f);
  return () => volgers.delete(f);
}

/** Vergelijkt versienummers als 1.10.0 en 1.9.2. Geeft meer dan nul als a nieuwer is. */
export function vergelijk(a: string, b: string): number {
  const x = a.split(".").map((n) => parseInt(n, 10) || 0);
  const y = b.split(".").map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}

/** Wat er nieuw is sinds een versie, de nieuwste bovenaan. Minstens de huidige versie. */
export function nieuwSinds(versie: string): Uitgave[] {
  const lijst = UITGAVEN.filter((u) => vergelijk(u.versie, versie) > 0 && vergelijk(u.versie, update.versie) <= 0);
  if (lijst.length) return lijst;
  const huidig = UITGAVEN.find((u) => u.versie === update.versie);
  return huidig ? [huidig] : [];
}

function bewaard(): string | null {
  try {
    return localStorage.getItem(SLEUTEL);
  } catch {
    return null;
  }
}

function bewaar(versie: string): void {
  try {
    localStorage.setItem(SLEUTEL, versie);
  } catch {
    // Zonder opslag verschijnt "Bijgewerkt" na een update niet; verder werkt alles.
  }
}

/** Mag de app nu iets aanbieden of bijwerken? Niet als er iets loopt. */
export function magStoren(): boolean {
  return !erLooptIets() && update.stand !== "ophalen" && update.stand !== "herstart";
}

/** Eén keer bij het opstarten: versie ophalen, kijken of we net bijgewerkt zijn, en gaan zoeken. */
export async function startBijwerken(): Promise<void> {
  try {
    const uit = await staat.brug.roep("versie_info");
    if (uit?.versie) update.versie = uit.versie;
  } catch {
    // Een schil zonder deze opdracht: dan geldt de nieuwste versie uit wijzigingen.json.
  }
  const vorige = bewaard();
  if (vorige && vergelijk(update.versie, vorige) > 0) update.bijgewerktVan = vorige;
  bewaar(update.versie);
  meldUpdate();

  staat.brug.luister("update_voortgang", ({ gedaan, totaal }) => {
    update.gedaan = gedaan;
    update.totaal = totaal;
    meldUpdate();
  });

  window.setTimeout(() => void zoek(), 2500);
  window.setInterval(() => void zoek(), ZES_UUR);
}

/**
 * Kijkt of er een nieuwe versie is. Loopt er iets, dan wacht het zoeken tot het rustig is,
 * tenzij de gebruiker er zelf om vraagt (`zelf`): kijken stoort niet, bijwerken wel.
 */
export async function zoek(zelf = false): Promise<"nieuw" | "geen" | "fout" | "later"> {
  if (update.stand !== "rust") return "later";
  if (!zelf && erLooptIets()) {
    update.uitgesteld = true;
    return "later";
  }
  update.uitgesteld = false;
  update.stand = "zoeken";
  meldUpdate();
  let uitkomst: "nieuw" | "geen" | "fout" = "geen";
  try {
    const uit = await staat.brug.roep("zoek_update");
    if (uit && vergelijk(uit.versie, update.versie) > 0) {
      update.nieuw = { versie: uit.versie, datum: uit.datum ?? null, punten: uit.punten ?? [] };
      uitkomst = "nieuw";
    } else {
      update.nieuw = null;
    }
  } catch {
    // Geen internet of de server is even weg: stil blijven, over zes uur weer.
    uitkomst = "fout";
  }
  update.stand = "rust";
  meldUpdate();
  return uitkomst;
}

/** Als het weer rustig is: haal een uitgesteld zoeken in. De titelbalk roept dit aan. */
export function haalIn(): void {
  if (update.uitgesteld && update.stand === "rust" && !erLooptIets()) void zoek();
}

/** Haalt de nieuwe versie op en zet hem neer. Daarna start de app vanzelf opnieuw. */
export async function installeer(): Promise<void> {
  if (!update.nieuw || !magStoren()) return;
  update.stand = "ophalen";
  update.fout = null;
  update.gedaan = 0;
  update.totaal = 0;
  meldUpdate();
  try {
    await staat.brug.roep("installeer_update");
    update.stand = "herstart";
  } catch (e) {
    update.stand = "rust";
    update.fout = isTekst(e) ? e : typeof e === "string" && e.trim() ? { nl: e, en: e } : { nl: teksten.update_fout[0], en: teksten.update_fout[1] };
  }
  meldUpdate();
}

/** "Bijgewerkt naar ..." is getoond. */
export function bijgewerktGezien(): void {
  update.bijgewerktVan = null;
  meldUpdate();
}
