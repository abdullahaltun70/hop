import "@fontsource-variable/aleo/wght.css";
import "@fontsource-variable/atkinson-hyperlegible-next/wght.css";
import "./stijl/basis.css";
import "./stijl/delen.css";
import "./stijl/schermen.css";
import "./stijl/beweging.css";

import { bouwKader, ga, herteken, registreer } from "./kader";
import { staat } from "./staat";
import { zetStil } from "./beweging";
import { startBijwerken, zoek } from "./bijwerken";
import { openPaneel } from "./delen/overhop";
import { bewaardeTaal, bijTaalwissel, systeemTaal, zetTaal } from "./taal";
import { hervatNaHerstart, kiesRol, luisterMee } from "./verloop";
import { welkom } from "./schermen/welkom";
import { overzicht } from "./schermen/overzicht";
import { klaar, teruggezet } from "./schermen/klaar";
import { bestand, code, route, toegang, versturen, verzonden, voorbereiden } from "./schermen/oud";
import { binnenkomen, internetcode, neerzetten, ontvangen, openbestand, watkomt } from "./schermen/nieuw";

async function start(): Promise<void> {
  const params = new URLSearchParams(window.location.search);
  staat.inSchil = "__TAURI_INTERNALS__" in window;
  staat.brug = staat.inSchil ? (await import("./brug")).maakTauriBrug() : (await import("./proef/kern")).maakProefKern(params);

  // Voor vaste schermfoto's: geen beweging, elk scherm staat meteen in zijn eindstand.
  if (!staat.inSchil && (params.get("snel") || params.get("stil"))) zetStil();

  const thema = params.get("thema");
  if (thema === "donker" || thema === "licht") document.documentElement.dataset.thema = thema;

  const gevraagd = params.get("taal");
  zetTaal(gevraagd === "nl" || gevraagd === "en" ? gevraagd : (bewaardeTaal() ?? systeemTaal()), false);

  try {
    staat.apparaat = await staat.brug.roep("apparaat");
  } catch {
    staat.apparaat = null;
  }

  if (!staat.inSchil) {
    const schil = params.get("schil");
    if (schil === "mac" || schil === "windows") staat.nepSchil = schil;
  }

  bouwKader();
  registreer("welkom", welkom);
  registreer("overzicht", overzicht);
  registreer("toegang", toegang);
  registreer("route", route);
  registreer("code", code);
  registreer("bestand", bestand);
  registreer("voorbereiden", voorbereiden);
  registreer("versturen", versturen);
  registreer("verzonden", verzonden);
  registreer("ontvangen", ontvangen);
  registreer("internetcode", internetcode);
  registreer("openbestand", openbestand);
  registreer("binnenkomen", binnenkomen);
  registreer("watkomt", watkomt);
  registreer("neerzetten", neerzetten);
  registreer("klaar", klaar);
  registreer("teruggezet", teruggezet);
  luisterMee();
  bijTaalwissel(herteken);

  if (staat.inSchil) {
    // In de app hoort geen browsermenu met "Opnieuw laden"; in tekstvelden mag het wel.
    window.addEventListener("contextmenu", (e) => {
      if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
    });
  }

  // Versie, "Wat is er nieuw" en bijwerken. Wacht nergens op: het scherm staat er al.
  void startBijwerken().then(async () => {
    if (staat.inSchil) return;
    const paneel = params.get("paneel");
    if (paneel === "over") openPaneel("over");
    else if (paneel === "update" && (await zoek(true)) === "nieuw") openPaneel("update");
  });

  const rol = params.get("rol");
  if (!staat.inSchil) {
    if (params.get("doel") === "windows" && rol !== "nieuw") staat.doelOs = "windows";
    const scherm = params.get("scherm");
    if (scherm && (await (await import("./proef/sprong")).springNaar(scherm))) return;
  }
  if (rol === "oud" || hervatNaHerstart() === "oud") await kiesRol("oud");
  else if (rol === "nieuw") await kiesRol("nieuw");
  else ga("welkom");
}

void start();
