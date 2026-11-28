// De vormen van de gegevens, gelijk aan kern/src/model.rs en SPEC.md sectie 6.

export type Os = "mac" | "windows";

export interface Tekst {
  nl: string;
  en: string;
}

export interface Apparaat {
  os: Os;
  os_versie: string;
  arch: string;
  naam: string;
  gebruiker: string;
  thuis: string;
  verhuis_versie: string;
}

/** De zeven groepen, in de volgorde waarin de gebruiker ze ziet. */
export type Soort =
  | "apps"
  | "app_gegevens"
  | "browsers"
  | "sleutels"
  | "systeem"
  | "bestanden"
  | "ontwikkelaar";

export const SOORTEN: Soort[] = [
  "apps",
  "app_gegevens",
  "browsers",
  "sleutels",
  "systeem",
  "bestanden",
  "ontwikkelaar",
];

export type Dekking =
  | { soort: "volledig" }
  | { soort: "deels"; uitleg: Tekst }
  | { soort: "niet"; uitleg: Tekst };

export type Toestemming =
  | { soort: "sleutelhanger"; aantal: number }
  | { soort: "beheerder" }
  | { soort: "volledige_schijftoegang" };

export interface Onderdeel {
  id: string;
  soort: Soort;
  naam: Tekst;
  uitleg: Tekst | null;
  grootte: number;
  aantal: number | null;
  standaard_aan: boolean;
  hoort_bij: string | null;
  naar_mac: Dekking;
  naar_windows: Dekking;
  icoon: string | null;
  vraagt: Toestemming[];
  sluit_eerst: string[];
}

export type Status = "gelukt" | "deels" | "mislukt" | "overgeslagen";

export interface Stap {
  tekst: Tekst;
  open: string | null;
  knop: Tekst | null;
}

export interface Uitkomst {
  id: string;
  status: Status;
  regels: Tekst[];
  handmatig: Stap[];
}

export interface Voortgang {
  fase: string;
  onderdeel: string | null;
  tekst: Tekst | null;
  gedaan: number;
  totaal: number;
}

export interface Verslag {
  sessie: string;
  bron: Apparaat;
  doel: Apparaat;
  uitkomsten: Uitkomst[];
  handmatig: Stap[];
  seconden: number;
}

export interface Ontvanger {
  id: string;
  naam: string;
  os: Os;
  adres: string;
}

export interface Ontvangst {
  bron: Apparaat;
  onderdelen: Onderdeel[];
  sluit_eerst: string[];
  beheerder: boolean;
}

/** Alle opdrachten uit SPEC 6: naam, invoer en uitvoer. */
export interface Opdrachten {
  apparaat: { in: void; uit: Apparaat };
  toegang: { in: void; uit: { volledige_schijftoegang: boolean | null } };
  open_toegang: { in: void; uit: void };
  herstart: { in: void; uit: void };
  scan: { in: void; uit: { apparaat: Apparaat; onderdelen: Onderdeel[] } };
  draaiende_apps: { in: { namen: string[] }; uit: string[] };
  sluit_apps: { in: { namen: string[] }; uit: string[] };
  zoek_ontvangers: { in: void; uit: void };
  stop_zoeken: { in: void; uit: void };
  verstuur_direct: { in: { ontvanger: string; code: string; keuze: string[] }; uit: void };
  verstuur_internet: { in: { keuze: string[] }; uit: { code: string; qr_svg: string } };
  verstuur_bestand: { in: { keuze: string[]; pad: string; wachtwoord: string }; uit: void };
  kies_opslaan: { in: { naam: string }; uit: string | null };
  kies_openen: { in: void; uit: string | null };
  ontvang_direct: { in: void; uit: { code: string; naam: string; adres: string } };
  ontvang_internet: { in: { code: string }; uit: { sessie: string } };
  ontvang_bestand: { in: { pad: string; wachtwoord: string }; uit: { sessie: string } };
  ontvangst: { in: { sessie: string }; uit: Ontvangst };
  neerzetten: { in: { sessie: string; keuze: string[] }; uit: Verslag };
  terugdraaien: { in: { sessie: string }; uit: { fouten: string[] } };
  bewaar_verslag: { in: { sessie: string }; uit: string };
  annuleer: { in: void; uit: void };
  open: { in: { adres: string }; uit: void };
  /** De versie van de app die nu draait. */
  versie_info: { in: void; uit: { versie: string } };
  /** Kijkt of er een nieuwere versie is; null als dit de nieuwste is. */
  zoek_update: { in: void; uit: Uitgave | null };
  /** Haalt de nieuwe versie op en zet hem neer. Daarna start de app vanzelf opnieuw. */
  installeer_update: { in: void; uit: void };
}

/** Eén versie met wat erin veranderd is (zie wijzigingen.json). */
export interface Uitgave {
  versie: string;
  datum: string | null;
  punten: Tekst[];
}

/** Alle seintjes uit SPEC 6. */
export interface Seintjes {
  voortgang: Voortgang;
  fout: Tekst;
  ontvanger: Ontvanger;
  ontvanger_weg: { id: string };
  verzonden: unknown;
  verbonden: { van: Apparaat };
  ontvangen: { sessie: string };
  /** Niet in SPEC 6: de ontvanger kreeg een nieuwe code na drie foute pogingen. */
  nieuwe_code: { code: string };
  /** Hoe ver het ophalen van een nieuwe versie is, in bytes. */
  update_voortgang: { gedaan: number; totaal: number };
}

export type Roep = <K extends keyof Opdrachten>(
  opdracht: K,
  ...invoer: Opdrachten[K]["in"] extends void ? [] : [Opdrachten[K]["in"]]
) => Promise<Opdrachten[K]["uit"]>;

export type Luister = <K extends keyof Seintjes>(
  seintje: K,
  bij: (gegevens: Seintjes[K]) => void,
) => () => void;

export interface Brug {
  roep: Roep;
  luister: Luister;
}

export function isTekst(x: unknown): x is Tekst {
  return (
    typeof x === "object" &&
    x !== null &&
    typeof (x as Tekst).nl === "string" &&
    typeof (x as Tekst).en === "string"
  );
}
