// De schermen van het nieuwe apparaat: ontvangen, internetcode, bestand openen,
// binnenkomen, wat er komt en neerzetten.

import { h, uid, vasteCijfers, vul, type Kind } from "../ui";
import { t, tk, mv, grootte, getal } from "../taal";
import { SOORTEN, type Soort } from "../model";
import { kop, knop, melding, herteken, vraag, type Beeld } from "../kader";
import { dekkingVoor, gekozen, som, staat, volg } from "../staat";
import {
  haalInternetcode,
  kiesVerhuisbestand,
  naarAndereOntvangst,
  naarOntvangen,
  naarWelkom,
  openBestand,
  startNeerzetten,
  startWachten,
  stopKlus,
} from "../verloop";
import { doosTegel, icoon } from "../delen/iconen";
import { cijfertoon, vormInternetcode } from "../delen/code";
import { loopOp } from "../beweging";
import { voortgangsblok, voortgangsweg } from "../delen/voortgang";
import { groepen, groepNaam } from "../delen/groepen";
import { magVerder, sluitblok } from "../delen/sluitblok";
import { wachtwoordveld } from "../delen/veld";
import { vraagOngedaan } from "./klaar";

// ── Ontvangen: de zes cijfers ──

export function ontvangen(): Beeld {
  const midden = h("div", { class: "ontvang-midden" });
  let getoond = "";

  const teken = (): void => {
    const w = staat.wacht;
    if (staat.wachtFout) {
      vul(midden, melding("fout", null, tk(staat.wachtFout), knop(t("opnieuw"), () => void startWachten(), { klasse: "klein", focus: "opnieuw" })));
      return;
    }
    if (!w) {
      vul(midden, h("div", { class: "zoekt" }, h("div", { class: "draai" }), h("strong", null, t("ontvang_start"))));
      return;
    }
    // Een code die net binnen is verschijnt rustig, cijfer voor cijfer.
    const vers = w.code !== getoond;
    getoond = w.code;
    vul(
      midden,
      cijfertoon(w.code, vers),
      staat.kreegNieuweCode ? melding("let-op", null, t("nieuwe_code")) : null,
      h(
        "div",
        { class: "ontvang-onder" },
        h("div", { class: "zoekt klein" }, h("div", { class: "draai" }), h("strong", null, t("ontvang_wacht"))),
        h("p", null, t("ontvang_naam", { naam: w.naam })),
        h("p", { class: "zacht klein-tekst kiesbaar" }, t("ontvang_adres", { adres: w.adres })),
      ),
    );
  };
  teken();
  const stop = volg(teken);

  return {
    blad: h("div", { class: "ontvangen" }, kop(t("ontvang_kop"), t("ontvang_wacht_uitleg")), midden),
    halte: 0,
    weg: stop,
    links: knop(t("terug"), naarWelkom, { soort: "stil", focus: "terug" }),
    rechts: [
      knop(t("ontvang_internet"), () => naarAndereOntvangst("internetcode"), { icoon: "wereld", focus: "internetcode" }),
      knop(t("ontvang_bestand"), () => naarAndereOntvangst("openbestand"), { icoon: "schijf", focus: "bestand" }),
    ],
  };
}

// ── Internetcode ──

let getypteCode = "";

export function internetcode(): Beeld {
  const id = uid("icode");
  const veld = h("input", {
    class: "invoer lettercode-invoer",
    id,
    type: "text",
    autocomplete: "off",
    autocapitalize: "characters",
    spellcheck: "false",
    maxlength: "27",
    placeholder: "XXXXX-XXXXX-XXXXX-XXXXX",
    value: getypteCode,
    "data-focus": "icode",
    "aria-invalid": staat.formFout ? "true" : "false",
  });
  const fout = h("div", { "aria-live": "assertive" }, staat.formFout ? melding("fout", null, tk(staat.formFout)) : null);
  veld.addEventListener("input", () => {
    const eind = veld.selectionStart === veld.value.length;
    veld.value = vormInternetcode(veld.value);
    getypteCode = veld.value;
    if (eind) veld.setSelectionRange(veld.value.length, veld.value.length);
  });
  const haal = (): void => {
    if (staat.formBezig) return;
    getypteCode = vormInternetcode(veld.value);
    if (getypteCode.replace(/-/g, "").length !== 20) {
      veld.setAttribute("aria-invalid", "true");
      vul(fout, melding("fout", null, t("icode_fout_vorm")));
      return;
    }
    void haalInternetcode(getypteCode);
  };
  veld.addEventListener("keydown", (e) => {
    if (e.key === "Enter") haal();
  });
  if (!staat.formBezig) window.setTimeout(() => veld.focus(), 60);
  const stop = volg(herteken);

  return {
    blad: h(
      "div",
      { class: "smal formulier" },
      kop(t("icode_kop"), t("icode_uitleg")),
      h("div", { class: "veld" }, h("label", { for: id }, t("icode_veld")), veld),
      fout,
    ),
    halte: 0,
    weg: stop,
    links: knop(t("terug"), naarOntvangen, { soort: "stil", focus: "terug" }),
    rechts: staat.formBezig
      ? h("div", { class: "zoekt klein" }, h("div", { class: "draai" }), h("strong", null, t("code_controle")))
      : knop(t("icode_knop"), haal, { soort: "hoofd", focus: "haal" }),
  };
}

// ── Bestand openen ──

let gekozenBestand: string | null = null;
let getyptWachtwoord = "";

export function openbestand(): Beeld {
  const ww = wachtwoordveld(t("obestand_wachtwoord"), "ww", null, "current-password");
  ww.invoer.value = getyptWachtwoord;
  ww.invoer.addEventListener("input", () => (getyptWachtwoord = ww.invoer.value));
  const fout = h("div", { "aria-live": "assertive" }, staat.formFout ? melding("fout", null, tk(staat.formFout)) : null);

  const kies = async (): Promise<void> => {
    const pad = await kiesVerhuisbestand();
    if (pad) {
      gekozenBestand = pad;
      herteken();
      document.querySelector<HTMLElement>('[data-focus="ww"]')?.focus();
    }
  };
  const open = (): void => {
    if (staat.formBezig) return;
    if (!gekozenBestand) {
      vul(fout, melding("fout", null, t("obestand_fout_plek")));
      return;
    }
    if (!ww.invoer.value) {
      vul(fout, melding("fout", null, t("obestand_fout_ww")));
      return;
    }
    void openBestand(gekozenBestand, ww.invoer.value);
  };
  ww.invoer.addEventListener("keydown", (e) => {
    if (e.key === "Enter") open();
  });
  const stop = volg(herteken);

  return {
    blad: h(
      "div",
      { class: "smal formulier" },
      kop(t("obestand_kop"), t("obestand_uitleg")),
      h(
        "div",
        { class: "veld" },
        gekozenBestand ? h("span", { class: "pad kiesbaar gekozen-pad" }, icoon("schijf"), gekozenBestand) : null,
        h(
          "div",
          { class: "invoer-rij" },
          knop(gekozenBestand ? t("obestand_kies_anders") : t("obestand_kies"), () => void kies(), {
            icoon: gekozenBestand ? undefined : "map",
            focus: "kies-bestand",
            klasse: gekozenBestand ? "klein" : "",
          }),
        ),
      ),
      ww.el,
      fout,
    ),
    halte: 0,
    weg: stop,
    links: knop(t("terug"), naarOntvangen, { soort: "stil", focus: "terug" }),
    rechts: staat.formBezig
      ? h("div", { class: "zoekt klein" }, h("div", { class: "draai" }), h("strong", null, t("code_controle")))
      : knop(t("obestand_knop"), open, { soort: "hoofd", focus: "open" }),
  };
}

// ── Binnenkomen ──

export function binnenkomen(): Beeld {
  const klus = staat.klus;
  if (!klus) return { blad: h("div", null, kop(t("fout_kop"), t("fout_onbekend"))), halte: 0 };
  if (klus.fout) {
    return {
      blad: h("div", { class: "smal" }, kop(t("ontvang_fout_kop")), melding("fout", null, tk(klus.fout))),
      halte: 0,
      rechts: knop(t("opnieuw"), naarOntvangen, { soort: "hoofd", focus: "opnieuw" }),
    };
  }
  const blok = voortgangsblok("voortgang_binnen_kop");
  let foutGezien = false;
  const ververs = (): void => {
    if (klus.fout && !foutGezien) {
      foutGezien = true;
      herteken();
      return;
    }
    blok.ververs(klus);
  };
  ververs();
  const stop = volg(ververs);
  const van = staat.van?.naam;
  return {
    blad: h(
      "div",
      { class: "versturen" },
      kop(t("ontvang_binnen_kop"), `${van ? `${t("ontvang_van", { naam: van })}. ` : ""}${t(van ? "ontvang_laat_aan" : "ontvang_laat_aan_internet")}`),
      blok.el,
    ),
    halte: 0,
    bezig: true,
    weg: stop,
    links: knop(
      t("stop"),
      async () => {
        const ja = await vraag({ kop: t("stop_ontvang_kop"), uitleg: t("stop_ontvang_uitleg"), ja: t("stop_ja"), nee: t("ga_door") });
        if (ja) {
          await stopKlus();
          void startWachten();
        }
      },
      { soort: "stil", focus: "stop" },
    ),
  };
}

// ── Wat er komt ──

export function watkomt(): Beeld {
  const o = staat.ontvangst;
  if (!o) {
    if (staat.formFout) {
      return {
        blad: h("div", { class: "smal" }, kop(t("fout_kop")), melding("fout", null, tk(staat.formFout))),
        halte: 1,
        rechts: knop(t("naar_begin"), naarWelkom, { focus: "begin" }),
      };
    }
    return { blad: h("div", { class: "wachtblok" }, h("div", { class: "draai groot" }), kop(t("komt_laden"))), halte: 1 };
  }

  const isMac = staat.apparaat?.os === "mac";
  const somEl = h("span", { class: "som", "aria-live": "polite" });
  const zet = knop(t("komt_knop"), () => void startNeerzetten(), { soort: "hoofd", focus: "zet-neer" });
  let stopTeller: (() => void) | null = null;
  const tel = (): void => {
    stopTeller?.();
    stopTeller = null;
    somEl.removeAttribute("aria-busy");
    const mee = gekozen();
    vul(somEl, mee.length ? h("strong", null, t("komt_som", { n: getal(mee.length), grootte: grootte(som(mee)) })) : t("overzicht_som_leeg"));
    zet.disabled = mee.length === 0 || !magVerder() || staat.sluitBezig;
  };
  tel();
  /** Bij binnenkomst telt de som op, net als op het oude apparaat. */
  const telOp = (): void => {
    const mee = gekozen();
    if (!mee.length) return;
    const sterk = h("strong", null);
    const totaal = som(mee);
    somEl.setAttribute("aria-busy", "true");
    vul(somEl, sterk);
    stopTeller = loopOp((deel) => {
      vasteCijfers(sterk, t("komt_som", { n: getal(Math.round(mee.length * deel)), grootte: grootte(Math.max(1, totaal * deel)) }));
      if (deel >= 1) tel();
    }, 900);
  };

  const zelf = staat.onderdelen.filter((x) => {
    const d = dekkingVoor(x, staat.doelOs);
    return d && d.soort !== "volledig";
  }).length;

  const stop = volg(herteken);
  const vooraf: Kind[] = [
    staat.zetGestopt
      ? melding("let-op", t("zet_fout_kop"), t("zet_gestopt_uitleg"), knop(t("klaar_ongedaan"), () => void vraagOngedaan(), { klasse: "klein", icoon: "terugdraai", focus: "ongedaan" }))
      : null,
    sluitblok(),
    o.beheerder ? melding("gewoon", t(isMac ? "voor_beheerder_kop_mac" : "voor_beheerder_kop_win"), t("voor_beheerder_uitleg_nieuw")) : null,
    zelf ? melding("gewoon", mv(zelf, "komt_zelf_kop_1", "komt_zelf_kop"), t("komt_zelf_uitleg")) : null,
  ];

  return {
    blad: h(
      "div",
      { class: "watkomt" },
      kop(t("komt_kop"), t("komt_uitleg", { naam: o.bron.naam })),
      h("div", { class: "watkomt-kolommen" }, groepen({ bijWijziging: tel }), h("aside", { class: "vooraf" }, vooraf, h("p", { class: "belofte-regel" }, icoon("schild"), t("komt_veilig")))),
    ),
    halte: 1,
    weg: () => {
      stop();
      stopTeller?.();
    },
    binnen: telOp,
    links: somEl,
    rechts: zet,
  };
}

// ── Neerzetten ──

const ZET_VOLGORDE: Soort[] = ["apps", "app_gegevens", "browsers", "sleutels", "systeem", "ontwikkelaar", "bestanden"];

export function neerzetten(): Beeld {
  const klus = staat.klus;
  const o = staat.ontvangst;
  if (!klus || !o) return { blad: h("div", null, kop(t("fout_kop"), t("fout_onbekend"))), halte: 2 };

  if (klus.fout) {
    return {
      blad: h("div", { class: "smal stapel" }, kop(t("zet_fout_kop")), melding("fout", null, tk(klus.fout)), h("p", { class: "belofte-regel" }, icoon("schild"), t("komt_veilig"))),
      halte: 2,
      links: knop(t("klaar_ongedaan"), () => void vraagOngedaan(), { soort: "stil", icoon: "terugdraai", focus: "ongedaan" }),
      rechts: knop(t("opnieuw"), () => void startNeerzetten(), { soort: "hoofd", focus: "opnieuw" }),
    };
  }

  const mee = gekozen();
  const perSoort = new Map<Soort, string[]>();
  for (const x of mee) perSoort.set(x.soort, [...(perSoort.get(x.soort) ?? []), x.id]);
  const naamVan = new Map(mee.map((x) => [x.id, tk(x.naam)]));
  const isMac = staat.apparaat?.os === "mac";

  const weg = voortgangsweg();
  const totaalTekst = h("span", { class: "zet-totaal cijfers" });
  const rijen = new Map<Soort, { rij: HTMLElement; stand: HTMLElement; balk: HTMLElement; nu: HTMLElement }>();
  const lijst = h(
    "ol",
    { class: "zetlijst" },
    ZET_VOLGORDE.filter((s) => SOORTEN.includes(s) && perSoort.has(s)).map((s) => {
      const stand = h("span", { class: "zet-stand cijfers" });
      const balk = h("span", { class: "zet-balk" }, h("span", null));
      const nu = h("span", { class: "zet-nu" });
      const rij = h("li", { class: "zetrij" }, doosTegel(s, true), h("span", { class: "zet-naam" }, h("strong", null, groepNaam(s)), nu), balk, stand);
      rijen.set(s, { rij, stand, balk, nu });
      return rij;
    }),
  );

  let foutGezien = false;
  let vorigeGroep: Soort | null = null;
  const ververs = (): void => {
    if (klus.fout && !foutGezien) {
      foutGezien = true;
      herteken();
      return;
    }
    const gezien = new Set(klus.gezien);
    const huidig = klus.klaar ? null : (klus.meter.laatste?.onderdeel ?? null);
    let klaarTotaal = 0;
    for (const [soort, ids] of perSoort) {
      const r = rijen.get(soort);
      if (!r) continue;
      const begonnen = ids.filter((id) => gezien.has(id)).length;
      const bezigHier = huidig !== null && ids.includes(huidig);
      const af = klus.klaar ? ids.length : Math.max(0, begonnen - (bezigHier ? 1 : 0));
      klaarTotaal += af;
      const klaar = af === ids.length;
      r.rij.className = `zetrij${klaar ? " klaar" : bezigHier ? " bezig" : begonnen ? " bezig" : ""}`;
      (r.balk.firstElementChild as HTMLElement).style.transform = af > 0 ? `translateX(${((af / ids.length - 1) * 100).toFixed(2)}%)` : "";
      const stand = klaar ? "klaar" : begonnen ? t("zet_bezig", { a: getal(af), n: getal(ids.length) }) : "wacht";
      if (r.stand.dataset.stand !== stand) {
        r.stand.dataset.stand = stand;
        r.stand.replaceChildren();
        if (klaar) r.stand.append(icoon("vink"), t("zet_klaar"));
        else if (begonnen) {
          const tel = h("span", null);
          vasteCijfers(tel, stand);
          r.stand.append(tel);
        } else r.stand.append(t("zet_wacht"));
      }
      const tekst = bezigHier ? tk(klus.meter.laatste?.tekst) || naamVan.get(huidig as string) || "" : "";
      r.nu.textContent = tekst;
      if (bezigHier && vorigeGroep !== soort) {
        vorigeGroep = soort;
        r.rij.scrollIntoView({ block: "nearest" });
      }
    }
    const f = mee.length ? klaarTotaal / mee.length : 0;
    weg.zet(f);
    vasteCijfers(totaalTekst, t("zet_bezig", { a: getal(klaarTotaal), n: getal(mee.length) }));
  };
  ververs();
  const stop = volg(ververs);

  return {
    blad: h(
      "div",
      { class: "neerzetten" },
      kop(t("zet_kop"), t("zet_uitleg"), totaalTekst),
      weg.el,
      lijst,
    ),
    halte: 2,
    bezig: true,
    weg: stop,
    links: knop(
      t("stop"),
      async () => {
        const ja = await vraag({ kop: t("stop_zet_kop"), uitleg: t("stop_zet_uitleg"), ja: t("stop_ja"), nee: t("ga_door") });
        if (ja) void stopKlus();
      },
      { soort: "stil", focus: "stop" },
    ),
    rechts: o.beheerder ? h("p", { class: "belofte-regel" }, icoon("slot"), t(isMac ? "zet_beheerder_mac" : "zet_beheerder_win")) : null,
  };
}
