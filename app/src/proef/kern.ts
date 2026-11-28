// De nagemaakte kern: alle opdrachten en seintjes uit SPEC 6, met geloofwaardige gegevens,
// zodat het hele verloop in een gewone browser te doorlopen is.
//
// Adresparameters:
//   ?rol=oud | nieuw      begin meteen op het oude of het nieuwe apparaat
//   ?doel=windows         het nieuwe apparaat is een Windows-pc
//   ?fout=code            de eerste code of het eerste wachtwoord is fout
//   ?fout=zoeken          er wordt geen ontvanger gevonden
//   ?fout=sluiten         één programma blijft open na "Sluit ze voor me"
//   ?fout=sturen          het versturen breekt halverwege af
//   ?fout=terug           ongedaan maken lukt niet helemaal
//   ?toegang=ja           Volledige schijftoegang staat al aan
//   ?snel=1               alles twintig keer zo snel en zonder beweging (voor de schermfoto's)
//   ?tempo=0.5            het nagemaakte werk duurt half zo lang; de beweging van het scherm blijft gewoon
//   ?stil=1               geen beweging, op gewone snelheid (voor een schermfoto halverwege)
//   ?bevries=0.42         een lopende klus blijft op 42 procent hangen, op gewone snelheid
//   ?wacht=1              het nieuwe apparaat blijft wachten op het oude
//   ?schil=mac | windows  teken de titelbalk zoals in de echte app op dat systeem
//   ?scherm=klaar | watkomt   spring meteen naar dat scherm (zie sprong.ts)
//   ?update=ja            er is een nieuwe versie: het pilletje verschijnt, bijwerken lukt
//   ?update=fout          er is een nieuwe versie, maar het bijwerken breekt halverwege af
//   ?update=klaar         de app is net bijgewerkt: "Bijgewerkt naar ..." verschijnt één keer
//   ?paneel=over | update    open meteen Over Hop of het paneel van de nieuwe versie
//   ?thema=licht | donker, ?taal=nl | en

import type { Apparaat, Brug, Onderdeel, Opdrachten, Os, Seintjes, Tekst, Uitgave, Voortgang } from "../model";
import wijzigingen from "../wijzigingen.json";
import { SCAN_STAPPEN, apparaatNieuw, apparaatOud, maakVerslag, onderdelenVanMac } from "./gegevens";

const T = (nl: string, en: string): Tekst => ({ nl, en });
const MB = 1000 * 1000;

type Luisteraar = (gegevens: never) => void;

export function maakProefKern(params: URLSearchParams): Brug {
  const tempo = params.get("snel") ? 0.05 : Math.min(4, Math.max(0.01, Number(params.get("tempo")) || 1));
  const bevries = params.has("bevries") ? Math.min(0.98, Math.max(0.02, Number(params.get("bevries")) || 0.42)) : null;
  const fout = params.get("fout");
  const doelOs: Os = params.get("doel") === "windows" ? "windows" : "mac";
  let rol: "oud" | "nieuw" = params.get("rol") === "nieuw" ? "nieuw" : "oud";
  let toegang = params.get("toegang") === "ja";
  let pogingen = 0;
  let open = new Set(["Google Chrome", "Slack", "Spotify", "Safari"]);

  // Bijwerken: de proef doet alsof deze app één versie achterloopt op wijzigingen.json.
  const update = params.get("update");
  const uitgaven = wijzigingen as Uitgave[];
  const nieuwste = uitgaven[0];
  const vorige = uitgaven[1] ?? nieuwste;
  const loptAchter = update === "ja" || update === "fout";
  try {
    // Wat de app van de vorige keer onthield, passend bij de proefstand.
    if (update === "klaar") localStorage.setItem("hop.versie", vorige.versie);
    else if (update) localStorage.setItem("hop.versie", vorige.versie);
    else localStorage.removeItem("hop.versie");
  } catch {
    // Zonder opslag verschijnt "Bijgewerkt" gewoon niet.
  }
  let sluitPogingen = 0;

  const luisteraars = new Map<string, Set<Luisteraar>>();
  const klokken = new Set<number>();
  let zoekKlokken: number[] = [];
  let ontvangKlokken: number[] = [];
  let stopKlus: ((reden: Tekst) => void) | null = null;

  function sein<K extends keyof Seintjes>(naam: K, gegevens: Seintjes[K]): void {
    for (const f of luisteraars.get(naam) ?? []) (f as (g: Seintjes[K]) => void)(gegevens);
  }

  function straks(ms: number, doe: () => void): number {
    const id = window.setTimeout(() => {
      klokken.delete(id);
      doe();
    }, ms * tempo);
    klokken.add(id);
    return id;
  }

  function wacht(ms: number): Promise<void> {
    return new Promise((klaar) => straks(ms, klaar));
  }

  function ditApparaat(): Apparaat {
    return rol === "nieuw" ? apparaatNieuw(doelOs) : apparaatOud();
  }

  function alleOnderdelen(): Onderdeel[] {
    return onderdelenVanMac();
  }

  function melding(tekst: string): void {
    // Klein briefje onderin, alleen in de proefstand: wat de echte app nu zou doen.
    const oud = document.getElementById("proef-briefje");
    oud?.remove();
    const el = document.createElement("div");
    el.id = "proef-briefje";
    el.textContent = `Proef: ${tekst}`;
    el.setAttribute("aria-hidden", "true");
    el.style.cssText =
      "position:fixed;left:50%;bottom:92px;transform:translateX(-50%);z-index:50;padding:8px 14px;border-radius:10px;" +
      "background:var(--inkt);color:var(--grond);font-size:14px;max-width:80vw;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;";
    document.body.appendChild(el);
    window.setTimeout(() => el.remove(), 2600);
  }

  /** Een klus die bytes verplaatst, met seintjes onderweg. Te stoppen met annuleer. */
  function overdracht(fase: string, onderdelen: Onderdeel[], duurMs: number, metInpakken: boolean): Promise<void> {
    const totaal = Math.max(1, onderdelen.reduce((s, o) => s + o.grootte, 0));
    const grenzen: { tot: number; o: Onderdeel }[] = [];
    let loop = 0;
    for (const o of onderdelen) {
      if (o.grootte <= 0) continue;
      loop += o.grootte;
      grenzen.push({ tot: loop, o });
    }
    const bij = (gedaan: number): Onderdeel | null => grenzen.find((g) => gedaan <= g.tot)?.o ?? grenzen[grenzen.length - 1]?.o ?? null;

    return new Promise((klaar, mis) => {
      let gestopt = false;
      let klok = 0;
      stopKlus = (reden) => {
        gestopt = true;
        window.clearInterval(klok);
        stopKlus = null;
        mis(reden);
      };

      const stuur = (f: string, gedaan: number, tekst: Tekst | null, id: string | null): void => {
        const v: Voortgang = { fase: f, onderdeel: id, tekst, gedaan: Math.round(gedaan), totaal };
        sein("voortgang", v);
      };

      const begin = (): void => {
        if (gestopt) return;
        const stap = 200;
        let gedaan = 0;
        let tikken = 0;
        const perTik = bevries !== null ? 86 * MB * (stap / 1000) : totaal / (duurMs / stap);
        if (bevries !== null) {
          gedaan = totaal * bevries - perTik * 40;
          // Wat al voorbij is krijgt toch zijn seintje, zoals bij een echte overdracht.
          for (const g of grenzen) if (g.tot < gedaan) stuur(fase, g.tot, g.o.naam, g.o.id);
          const nu = bij(gedaan);
          stuur(fase, gedaan, nu ? nu.naam : null, nu ? nu.id : null);
        }
        klok = window.setInterval(
          () => {
            if (gestopt) return;
            tikken += 1;
            gedaan += perTik * (0.85 + Math.random() * 0.3);
            if (bevries !== null) gedaan = Math.min(gedaan, totaal * 0.985);
            if (fout === "sturen" && pogingen === 0 && gedaan > totaal * 0.37) {
              pogingen += 1;
              stopKlus?.(
                T(
                  "De verbinding met je nieuwe apparaat viel weg. Wat al binnen is blijft bewaard: probeer het opnieuw en Hop gaat verder waar het was.",
                  "The connection to your new device was lost. What has arrived is kept: try again and Hop continues where it left off.",
                ),
              );
              return;
            }
            if (gedaan >= totaal) {
              window.clearInterval(klok);
              stopKlus = null;
              stuur(fase, totaal, null, null);
              klaar();
              return;
            }
            const o = bij(gedaan);
            stuur(fase, gedaan, o ? o.naam : null, o ? o.id : null);
          },
          bevries !== null ? stap : Math.max(16, stap * tempo),
        );
      };

      if (metInpakken) {
        const stappen: Tekst[] = [
          T("Sleutelhanger lezen", "Reading the keychain"),
          T("Browsers inpakken", "Packing browsers"),
          T("Instellingen inpakken", "Packing settings"),
        ];
        stappen.forEach((tekst, i) => straks(i * 700, () => !gestopt && stuur("inpakken", 0, tekst, null)));
        straks(bevries !== null ? 0 : stappen.length * 700, begin);
      } else {
        begin();
      }
    });
  }

  function kiesOnderdelen(keuze: string[]): Onderdeel[] {
    const set = new Set(keuze);
    return alleOnderdelen().filter((o) => set.has(o.id));
  }

  function nepQr(code: string): string {
    const n = 29;
    let zaad = 7;
    for (const c of code) zaad = (zaad * 33 + c.charCodeAt(0)) >>> 0;
    const kans = (): number => {
      zaad = (zaad * 1664525 + 1013904223) >>> 0;
      return zaad / 0xffffffff;
    };
    const inZoeker = (x: number, y: number): [boolean, boolean] => {
      for (const [ox, oy] of [
        [0, 0],
        [n - 7, 0],
        [0, n - 7],
      ]) {
        const dx = x - ox;
        const dy = y - oy;
        if (dx >= -1 && dx <= 7 && dy >= -1 && dy <= 7) {
          if (dx < 0 || dx > 6 || dy < 0 || dy > 6) return [true, false];
          const rand = dx === 0 || dx === 6 || dy === 0 || dy === 6;
          const kern = dx >= 2 && dx <= 4 && dy >= 2 && dy <= 4;
          return [true, rand || kern];
        }
      }
      return [false, false];
    };
    let vakken = "";
    for (let y = 0; y < n; y++) {
      for (let x = 0; x < n; x++) {
        const [zoeker, zwart] = inZoeker(x, y);
        if (zoeker ? zwart : kans() > 0.52) vakken += `M${x} ${y}h1v1h-1z`;
      }
    }
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="-2 -2 ${n + 4} ${n + 4}" shape-rendering="crispEdges"><rect x="-2" y="-2" width="${n + 4}" height="${n + 4}" fill="#fff"/><path d="${vakken}" fill="#000"/></svg>`;
  }

  const opdrachten: { [K in keyof Opdrachten]: (invoer: Opdrachten[K]["in"]) => Promise<Opdrachten[K]["uit"]> } = {
    async apparaat() {
      return ditApparaat();
    },

    async toegang() {
      return { volledige_schijftoegang: ditApparaat().os === "mac" ? toegang : null };
    },

    async open_toegang() {
      melding("Systeeminstellingen gaat open bij Volledige schijftoegang");
    },

    async herstart() {
      const adres = new URL(window.location.href);
      adres.searchParams.set("toegang", "ja");
      window.location.href = adres.toString();
    },

    async scan() {
      rol = "oud";
      for (let i = 0; i < SCAN_STAPPEN.length; i++) {
        sein("voortgang", { fase: "scannen", onderdeel: null, tekst: SCAN_STAPPEN[i], gedaan: i, totaal: SCAN_STAPPEN.length });
        await wacht(360);
      }
      sein("voortgang", { fase: "scannen", onderdeel: null, tekst: null, gedaan: SCAN_STAPPEN.length, totaal: SCAN_STAPPEN.length });
      // ?echt=<adres>: een echte scan (uitvoer van `cargo run --example scanjson`) tonen.
      const echt = new URLSearchParams(window.location.search).get("echt");
      if (echt) return await (await fetch(echt)).json();
      return { apparaat: ditApparaat(), onderdelen: alleOnderdelen() };
    },

    async draaiende_apps({ namen }) {
      await wacht(150);
      return namen.filter((n) => open.has(n));
    },

    async sluit_apps({ namen }) {
      await wacht(1400);
      sluitPogingen += 1;
      const blijft = fout === "sluiten" && sluitPogingen === 1 ? "Spotify" : null;
      for (const n of namen) if (n !== blijft) open.delete(n);
      return namen.filter((n) => open.has(n));
    },

    async zoek_ontvangers() {
      if (fout === "zoeken") return;
      const eerste =
        doelOs === "windows"
          ? { id: "o1", naam: "Laptop van Sara", os: "windows" as Os, adres: "192.168.1.24:51820" }
          : { id: "o1", naam: "MacBook Air van Sara", os: "mac" as Os, adres: "192.168.1.24:51820" };
      zoekKlokken = [
        straks(1500, () => sein("ontvanger", eerste)),
        straks(3200, () => sein("ontvanger", { id: "o2", naam: "Mac mini in de studeerkamer", os: "mac", adres: "192.168.1.31:49822" })),
      ];
    },

    async stop_zoeken() {
      for (const id of zoekKlokken) window.clearTimeout(id);
      zoekKlokken = [];
    },

    async verstuur_direct({ code, keuze }) {
      await wacht(900);
      if ((fout === "code" && pogingen === 0) || code.length !== 6) {
        pogingen += 1;
        throw T(
          "Die code klopt niet. Kijk op je nieuwe apparaat en typ de zes cijfers opnieuw.",
          "That code isn't right. Check your new device and enter the six digits again.",
        );
      }
      await overdracht("versturen", kiesOnderdelen(keuze), 16000, true);
    },

    async verstuur_internet({ keuze }) {
      const code = "7K2QF-M9XPA-3DW8R-HT5CN";
      void overdracht("versturen", kiesOnderdelen(keuze), 14000, true).then(
        () => sein("verzonden", null),
        (reden: Tekst) => sein("fout", reden),
      );
      return { code, qr_svg: nepQr(code) };
    },

    async verstuur_bestand({ keuze }) {
      await overdracht("inpakken", kiesOnderdelen(keuze), 11000, false);
    },

    async kies_opslaan({ naam }) {
      await wacht(200);
      return ditApparaat().os === "windows" ? `E:\\${naam}.hop` : `/Volumes/USB-schijf/${naam}.hop`;
    },

    async kies_openen() {
      await wacht(200);
      const naam = "Verhuizing van iMac van Sara.hop";
      return ditApparaat().os === "windows" ? `E:\\${naam}` : `/Volumes/USB-schijf/${naam}`;
    },

    async ontvang_direct() {
      rol = "nieuw";
      const ik = ditApparaat();
      for (const id of ontvangKlokken) window.clearTimeout(id);
      ontvangKlokken = [];
      if (!params.get("wacht")) {
        const id = straks(2600, () => {
          sein("verbonden", { van: apparaatOud() });
          const onderdelen = alleOnderdelen().filter((o) => o.standaard_aan);
          overdracht("ontvangen", onderdelen, 14000, false).then(
            () => sein("ontvangen", { sessie: "proef-sessie" }),
            () => undefined,
          );
        });
        ontvangKlokken.push(id);
      } else if (fout === "code") {
        ontvangKlokken.push(straks(1800, () => sein("nieuwe_code", { code: "905271" })));
      }
      return { code: "428613", naam: ik.naam, adres: "192.168.1.24:51820" };
    },

    async ontvang_internet({ code }) {
      rol = "nieuw";
      await wacht(900);
      if ((fout === "code" && pogingen === 0) || code.replace(/[^A-Za-z0-9]/g, "").length !== 20) {
        pogingen += 1;
        throw T(
          "Die code kennen we niet. Kijk nog eens op je oude apparaat. Na 72 uur vervalt een code.",
          "We don't know that code. Check your old device again. A code expires after 72 hours.",
        );
      }
      const klein = alleOnderdelen().filter((o) => o.standaard_aan && o.soort !== "bestanden");
      await overdracht("ontvangen", klein, 12000, false);
      return { sessie: "proef-sessie" };
    },

    async ontvang_bestand({ wachtwoord }) {
      rol = "nieuw";
      await wacht(900);
      if ((fout === "code" && pogingen === 0) || !wachtwoord) {
        pogingen += 1;
        throw T(
          "Dat wachtwoord klopt niet. Typ het wachtwoord dat je op je oude apparaat koos.",
          "That password isn't right. Enter the password you chose on your old device.",
        );
      }
      await overdracht("ontvangen", alleOnderdelen().filter((o) => o.standaard_aan), 9000, false);
      return { sessie: "proef-sessie" };
    },

    async ontvangst() {
      await wacht(500);
      return { bron: apparaatOud(), onderdelen: alleOnderdelen(), sluit_eerst: ["Safari"], beheerder: true };
    },

    async neerzetten({ sessie, keuze }) {
      const volgorde = ["apps", "app_gegevens", "browsers", "sleutels", "systeem", "ontwikkelaar", "bestanden"];
      const lijst = kiesOnderdelen(keuze).sort((a, b) => volgorde.indexOf(a.soort) - volgorde.indexOf(b.soort));
      const totaal = lijst.length;
      await new Promise<void>((klaar, mis) => {
        let gestopt = false;
        let i = 0;
        stopKlus = (reden) => {
          gestopt = true;
          stopKlus = null;
          mis(reden);
        };
        const volgende = (): void => {
          if (gestopt) return;
          if (i >= totaal) {
            stopKlus = null;
            sein("voortgang", { fase: "neerzetten", onderdeel: null, tekst: null, gedaan: totaal, totaal });
            klaar();
            return;
          }
          const o = lijst[i];
          const app = o.soort === "apps";
          sein("voortgang", {
            fase: app ? "installeren" : "neerzetten",
            onderdeel: o.id,
            tekst: app
              ? T(`${o.naam.nl} downloaden en installeren`, `Downloading and installing ${o.naam.en}`)
              : T(`${o.naam.nl} neerzetten`, `Putting ${o.naam.en} in place`),
            gedaan: i,
            totaal,
          });
          if (bevries !== null && i >= Math.floor(totaal * bevries)) return;
          i += 1;
          const duur = bevries !== null ? 0 : app ? 260 : o.soort === "bestanden" ? 700 : 70;
          straks(duur, volgende);
        };
        volgende();
      });
      const doel = ditApparaat();
      return maakVerslag(sessie, apparaatOud(), doel, lijst);
    },

    async terugdraaien() {
      await wacht(2200);
      return {
        fouten:
          fout === "terug"
            ? ["Lettertypen: 2 bestanden waren in gebruik en staan er nog.", "Zoom: het programma was open en is niet verwijderd."]
            : [],
      };
    },

    async bewaar_verslag() {
      await wacht(300);
      return ditApparaat().os === "windows" ? "C:\\Users\\sara\\Desktop\\Hop-verslag.html" : "/Users/sara/Desktop/Hop-verslag.html";
    },

    async annuleer() {
      stopKlus?.(T("Gestopt.", "Stopped."));
      for (const id of ontvangKlokken) window.clearTimeout(id);
      ontvangKlokken = [];
    },

    async open({ adres }) {
      melding(`opent ${adres}`);
    },

    async versie_info() {
      return { versie: loptAchter ? vorige.versie : nieuwste.versie };
    },

    async zoek_update() {
      await wacht(700);
      return loptAchter ? nieuwste : null;
    },

    async installeer_update() {
      const totaal = 9.4 * MB;
      for (let i = 1; i <= 24; i++) {
        await wacht(130);
        sein("update_voortgang", { gedaan: Math.round((totaal * i) / 24), totaal });
        if (update === "fout" && i === 10) {
          throw T(
            "De nieuwe versie kon niet worden opgehaald. Je huidige versie werkt gewoon door.",
            "The new version could not be downloaded. Your current version keeps working.",
          );
        }
      }
      await wacht(900);
      // De echte app start nu opnieuw op in de nieuwe versie.
      const adres = new URL(window.location.href);
      adres.searchParams.set("update", "klaar");
      adres.searchParams.delete("paneel");
      window.location.href = adres.toString();
      await new Promise(() => undefined);
    },
  };

  return {
    roep: ((opdracht: keyof Opdrachten, invoer?: unknown) =>
      (opdrachten[opdracht] as (i: unknown) => Promise<unknown>)(invoer)) as Brug["roep"],
    luister: (seintje, bij) => {
      let set = luisteraars.get(seintje);
      if (!set) {
        set = new Set();
        luisteraars.set(seintje, set);
      }
      const f = bij as unknown as Luisteraar;
      set.add(f);
      return () => set.delete(f);
    },
  };
}
