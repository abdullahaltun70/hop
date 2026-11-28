// Scherm 3 (oud): scannen, dan de zeven groepen.

import { h, vul } from "../ui";
import { t, tk, grootte, getal } from "../taal";
import { kop, knop, melding, ga, herteken, type Beeld } from "../kader";
import { gekozen, som, staat, volg } from "../staat";
import { naarRoute, naarWelkom, scan } from "../verloop";
import { groepen } from "../delen/groepen";
import { voortgangsweg } from "../delen/voortgang";
import type { Os } from "../model";

function scannen(): Beeld {
  const weg = voortgangsweg();
  const nu = h("p", { class: "scan-nu", "aria-live": "polite" });
  const ververs = (): void => {
    const v = staat.scanVoortgang;
    weg.zet(v && v.totaal > 0 ? v.gedaan / v.totaal : 0);
    nu.textContent = v?.tekst ? tk(v.tekst) : "";
  };
  ververs();
  const stop = volg(ververs);
  void scan();
  return {
    blad: h("div", { class: "scan" }, kop(t("scan_kop"), t("scan_uitleg")), weg.el, nu),
    halte: 0,
    weg: stop,
  };
}

function doelkeuze(): HTMLElement {
  const optie = (os: Os, naam: string): HTMLElement =>
    h(
      "button",
      {
        type: "button",
        "aria-pressed": staat.doelOs === os ? "true" : "false",
        "data-focus": `doel:${os}`,
        onclick: () => {
          staat.doelOs = staat.doelOs === os ? null : os;
          herteken();
        },
      },
      naam,
    );
  return h(
    "div",
    { class: "doelkeuze", role: "group", "aria-label": t("doel_vraag") },
    h("span", { class: "vraag" }, t("doel_vraag")),
    h("div", { class: "duo" }, optie("mac", t("mac")), optie("windows", t("windows_pc"))),
  );
}

export function overzicht(): Beeld {
  if (staat.scanFout) {
    return {
      blad: h(
        "div",
        null,
        kop(t("fout_kop")),
        melding("fout", null, tk(staat.scanFout), knop(t("opnieuw"), () => {
          staat.scanFout = null;
          ga("overzicht");
        }, { klasse: "klein" })),
      ),
      halte: 0,
      links: knop(t("terug"), naarWelkom, { soort: "stil" }),
    };
  }
  if (!staat.gescand) return scannen();

  const somEl = h("span", { class: "som", "aria-live": "polite" });
  const verder = knop(t("overzicht_knop"), naarRoute, { soort: "hoofd", focus: "verder" });

  const tel = (): void => {
    const mee = gekozen();
    if (mee.length) {
      vul(somEl, h("strong", null, t("overzicht_som", { n: getal(mee.length), grootte: grootte(som(mee)) })));
    } else {
      vul(somEl, t("overzicht_som_leeg"));
    }
    verder.disabled = mee.length === 0;
  };
  tel();

  return {
    blad: h(
      "div",
      { class: "overzicht" },
      kop(t("overzicht_kop"), t("overzicht_uitleg"), doelkeuze()),
      groepen({ bijWijziging: tel, naarToegang: () => ga("toegang") }),
    ),
    halte: 0,
    links: [knop(t("terug"), naarWelkom, { soort: "stil", focus: "terug" }), somEl],
    rechts: verder,
  };
}
