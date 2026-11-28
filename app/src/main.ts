import "@fontsource-variable/aleo/wght.css";
import "@fontsource-variable/atkinson-hyperlegible-next/wght.css";
import "./stijl/basis.css";
import "./stijl/delen.css";
import "./stijl/schermen.css";

import { bouwKader, ga, herteken, registreer } from "./kader";
import { staat } from "./staat";
import { bewaardeTaal, bijTaalwissel, systeemTaal, zetTaal } from "./taal";
import { hervatNaHerstart, kiesRol, luisterMee } from "./verloop";
import { welkom } from "./schermen/welkom";
import { overzicht } from "./schermen/overzicht";
import { klaar, teruggezet } from "./schermen/klaar";

async function start(): Promise<void> {
  const params = new URLSearchParams(window.location.search);
  staat.inSchil = "__TAURI_INTERNALS__" in window;
  staat.brug = staat.inSchil ? (await import("./brug")).maakTauriBrug() : (await import("./proef/kern")).maakProefKern(params);

  const thema = params.get("thema");
  if (thema === "donker" || thema === "licht") document.documentElement.dataset.thema = thema;

  const gevraagd = params.get("taal");
  zetTaal(gevraagd === "nl" || gevraagd === "en" ? gevraagd : (bewaardeTaal() ?? systeemTaal()), false);

  try {
    staat.apparaat = await staat.brug.roep("apparaat");
  } catch {
    staat.apparaat = null;
  }

  bouwKader();
  registreer("welkom", welkom);
  registreer("overzicht", overzicht);
  registreer("klaar", klaar);
  registreer("teruggezet", teruggezet);
  luisterMee();
  bijTaalwissel(herteken);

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
