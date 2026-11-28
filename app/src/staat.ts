// De stand van de app: wat er gekozen is, wat er loopt, wat er binnen is.

import type {
  Apparaat,
  Brug,
  Dekking,
  Onderdeel,
  Ontvanger,
  Ontvangst,
  Os,
  Soort,
  Tekst,
  Verslag,
  Voortgang,
} from "./model";

export type Route =
  | { soort: "direct"; ontvanger: Ontvanger | null; adres: string | null; code: string }
  | { soort: "internet"; code: string | null; qr: string | null }
  | { soort: "bestand"; pad: string | null; wachtwoord: string };

/** Meet snelheid en resterende tijd uit de seintjes, zonder mooier te doen dan het is. */
export class Meter {
  laatste: Voortgang | null = null;
  begonnen = Date.now();
  private monsters: { t: number; gedaan: number }[] = [];
  private faseVanMonsters = "";

  bij(v: Voortgang): void {
    this.laatste = v;
    if (v.fase !== this.faseVanMonsters) {
      this.monsters = [];
      this.faseVanMonsters = v.fase;
    }
    const nu = Date.now();
    const vorige = this.monsters[this.monsters.length - 1];
    if (vorige && nu - vorige.t < 60) {
      // Een stoot seintjes vlak na elkaar (bijvoorbeeld bij hervatten, als een deel al binnen
      // is) telt als één meetpunt. Anders lijkt de snelheid even onwaarschijnlijk hoog.
      vorige.t = nu;
      vorige.gedaan = v.gedaan;
      return;
    }
    this.monsters.push({ t: nu, gedaan: v.gedaan });
    // Kijk naar de laatste acht seconden: rustig genoeg om leesbaar te blijven.
    while (this.monsters.length > 2 && nu - this.monsters[0].t > 8000) this.monsters.shift();
  }

  get fractie(): number {
    const v = this.laatste;
    if (!v || v.totaal <= 0) return 0;
    return Math.min(1, Math.max(0, v.gedaan / v.totaal));
  }

  /** Eenheden per seconde, of null als er nog te weinig gemeten is. */
  get snelheid(): number | null {
    if (this.monsters.length < 2) return null;
    const eerste = this.monsters[0];
    const laatste = this.monsters[this.monsters.length - 1];
    const dt = (laatste.t - eerste.t) / 1000;
    if (dt < 1.2) return null;
    const dg = laatste.gedaan - eerste.gedaan;
    return dg > 0 ? dg / dt : null;
  }

  /** Seconden tot het klaar is, of null als dat nog niet te zeggen is. */
  get rest(): number | null {
    const v = this.laatste;
    const s = this.snelheid;
    if (!v || !s) return null;
    return Math.max(0, (v.totaal - v.gedaan) / s);
  }
}

export interface Klus {
  soort: "versturen" | "ontvangen" | "neerzetten";
  meter: Meter;
  fout: Tekst | null;
  gestopt: boolean;
  klaar: boolean;
  /** Onderdelen die al langs zijn gekomen, in volgorde (voor het neerzetten). */
  gezien: string[];
  /** Hoe lang het geduurd heeft, in seconden, als het klaar is. */
  seconden: number;
}

export const staat = {
  brug: null as unknown as Brug,
  /** Draait in de echte app (Tauri) en niet in een gewone browser. */
  inSchil: false,
  /** Alleen in de proefstand: teken de titelbalk alsof we in de app op dit systeem draaien. */
  nepSchil: null as Os | null,
  apparaat: null as Apparaat | null,
  rol: null as "oud" | "nieuw" | null,

  // Oud apparaat
  /** Volledige schijftoegang: true, false, of null als het niet speelt (Windows). */
  toegang: null as boolean | null,
  gescand: false,
  onderdelen: [] as Onderdeel[],
  keuze: new Set<string>(),
  open: new Set<Soort>(),
  uitgeklapt: new Set<Soort>(),
  doelOs: null as Os | null,
  /** Het gekozen apparaat heeft een ander systeem dan in het overzicht was aangegeven. */
  doelVerrast: false,
  ontvangers: [] as Ontvanger[],
  route: null as Route | null,
  /** Programma's die de gebruiker bewust open laat. */
  tochOpen: false,

  // Nieuw apparaat
  wacht: null as { code: string; naam: string; adres: string } | null,
  van: null as Apparaat | null,
  sessie: null as string | null,
  ontvangst: null as Ontvangst | null,
  verslag: null as Verslag | null,
  afgevinkt: new Set<string>(),

  klus: null as Klus | null,

  // Kleine standen van losse schermen
  /** Er loopt een scan (ook als de gebruiker intussen terug is gegaan). */
  scanBezig: false,
  scanVoortgang: null as Voortgang | null,
  scanFout: null as Tekst | null,
  /** Foutmelding bij het formulier dat nu open staat (code, wachtwoord). */
  formFout: null as Tekst | null,
  /** Er loopt een controle van een code of wachtwoord. */
  formBezig: false,
  wachtFout: null as Tekst | null,
  kreegNieuweCode: false,
  /** Programma's die nu open zijn en dicht moeten; null als er nog niet gekeken is. */
  openApps: null as string[] | null,
  sluitBezig: false,
  sluitGeprobeerd: false,
  /** Het neerzetten is gestopt of mislukt voordat er een verslag was. */
  zetGestopt: false,
  terugBezig: false,
  terugFouten: [] as string[],
  bewaardPad: null as string | null,
};

const volgers = new Set<() => void>();

/** Laat het huidige scherm weten dat er iets veranderd is. */
export function meld(): void {
  for (const f of [...volgers]) f();
}

export function volg(f: () => void): () => void {
  volgers.add(f);
  return () => volgers.delete(f);
}

/** Loopt er iets dat niet gestoord mag worden: scannen, versturen, ontvangen, neerzetten, terugzetten? */
export function erLooptIets(): boolean {
  const k = staat.klus;
  if (k && !k.klaar && !k.fout && !k.gestopt) return true;
  return staat.scanBezig || staat.terugBezig || staat.sluitBezig || staat.formBezig;
}

export function nieuweKlus(soort: Klus["soort"]): Klus {
  const k: Klus = { soort, meter: new Meter(), fout: null, gestopt: false, klaar: false, gezien: [], seconden: 0 };
  staat.klus = k;
  return k;
}

// ── Kiezen ──

export function dekkingVoor(o: Onderdeel, os: Os | null): Dekking | null {
  if (!os) return null;
  return os === "mac" ? o.naar_mac : o.naar_windows;
}

export function vraagtSchijftoegang(o: Onderdeel): boolean {
  return o.vraagt.some((v) => v.soort === "volledige_schijftoegang");
}

/** Kan dit onderdeel mee, gegeven het doel en de toegang? */
export function kanMee(o: Onderdeel): boolean {
  const d = dekkingVoor(o, staat.doelOs);
  if (d && d.soort === "niet") return false;
  if (staat.rol === "oud" && staat.toegang === false && vraagtSchijftoegang(o)) return false;
  return true;
}

export function ouderVan(o: Onderdeel): Onderdeel | null {
  if (!o.hoort_bij) return null;
  return staat.onderdelen.find((x) => x.id === o.hoort_bij) ?? null;
}

export function kinderenVan(id: string): Onderdeel[] {
  return staat.onderdelen.filter((x) => x.hoort_bij === id);
}

/** Staat het aan en gaat het ook echt mee? */
export function gaatMee(o: Onderdeel): boolean {
  if (!staat.keuze.has(o.id) || !kanMee(o)) return false;
  const ouder = ouderVan(o);
  if (ouder && !gaatMee(ouder)) return false;
  return true;
}

export function zetAan(o: Onderdeel, aan: boolean): void {
  if (aan) {
    staat.keuze.add(o.id);
    // Een programma weer aanzetten zet ook zijn instellingen terug zoals ze standaard stonden.
    for (const kind of kinderenVan(o.id)) if (kind.standaard_aan) staat.keuze.add(kind.id);
    const ouder = ouderVan(o);
    if (ouder) staat.keuze.add(ouder.id);
  } else {
    staat.keuze.delete(o.id);
    for (const kind of kinderenVan(o.id)) staat.keuze.delete(kind.id);
  }
}

export function gekozen(): Onderdeel[] {
  return staat.onderdelen.filter(gaatMee);
}

export function gekozenIds(): string[] {
  return gekozen().map((o) => o.id);
}

export function som(lijst: Onderdeel[]): number {
  return lijst.reduce((s, o) => s + (o.grootte || 0), 0);
}

export function neemOnderdelen(onderdelen: Onderdeel[]): void {
  staat.onderdelen = onderdelen;
  staat.keuze = new Set(onderdelen.filter((o) => o.standaard_aan).map((o) => o.id));
  staat.open = new Set();
  staat.uitgeklapt = new Set();
}

/** Programma's die dicht moeten voor wat er gekozen is. */
export function teSluiten(): string[] {
  const namen = new Set<string>();
  for (const o of gekozen()) for (const n of o.sluit_eerst) namen.add(n);
  return [...namen];
}

export function aantalSleutelvragen(): number {
  let n = 0;
  for (const o of gekozen()) for (const v of o.vraagt) if (v.soort === "sleutelhanger") n += v.aantal;
  return n;
}

export function vraagtBeheerder(): boolean {
  return gekozen().some((o) => o.vraagt.some((v) => v.soort === "beheerder"));
}
