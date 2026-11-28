// De weg van oud naar nieuw: een balk waar een doosje overheen rijdt.

import { h, vasteCijfers, zegAan } from "../ui";
import { t, tk, getal, grootte, duur } from "../taal";
import type { Sleutel } from "../teksten";
import type { Klus } from "../staat";
import { merkSvg } from "./iconen";

export interface Voortgangsweg {
  el: HTMLElement;
  zet: (fractie: number) => void;
}

export function voortgangsweg(): Voortgangsweg {
  const gedaan = h("div", { class: "gedaan" });
  const doosje = h("div", { class: "doosje", html: merkSvg });
  const el = h(
    "div",
    { class: "weg", role: "progressbar", "aria-label": t("voortgang_label"), "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": "0" },
    h("div", { class: "baan" }, gedaan),
    doosje,
  );
  return {
    el,
    zet(fractie: number) {
      const f = Math.min(1, Math.max(0, fractie));
      const procent = Math.round(f * 100);
      gedaan.style.width = `${f * 100}%`;
      // Het doosje blijft binnen de baan.
      doosje.style.left = `calc(17px + (100% - 34px) * ${f})`;
      el.setAttribute("aria-valuenow", String(procent));
      el.setAttribute("aria-valuetext", t("voortgang_procent", { n: getal(procent) }));
    },
  };
}

// ── Het hele voortgangsblok: procent, de weg, en eerlijk wat er nog komt ──

export interface Voortgangsblok {
  el: HTMLElement;
  ververs: (klus: Klus) => void;
}

const FASE: Record<string, Sleutel> = {
  scannen: "fase_scannen",
  inpakken: "fase_inpakken",
  versturen: "fase_versturen",
  ontvangen: "fase_ontvangen",
  neerzetten: "fase_neerzetten",
  installeren: "fase_installeren",
};

export function faseNaam(fase: string): string {
  const sleutel = FASE[fase];
  return sleutel ? t(sleutel) : "";
}

/** Voortgang van iets dat in bytes gemeten wordt: versturen, ontvangen, een bestand maken. */
export function voortgangsblok(gedaanKop: Sleutel): Voortgangsblok {
  const weg = voortgangsweg();
  const procent = h("span", null, "0");
  const nu = h("div", { class: "voortgang-nu" });
  const gedaan = h("dd", null, "");
  const snelheid = h("dd", null, "");
  const rest = h("dd", null, "");
  let laatsteKwart = 0;

  const el = h(
    "div",
    { class: "voortgang" },
    h("div", { class: "voortgang-kop" }, h("div", { class: "voortgang-procent", "aria-hidden": "true" }, procent, h("small", null, "%")), nu),
    weg.el,
    h(
      "dl",
      { class: "maten" },
      h("div", { class: "maat" }, h("dt", null, t(gedaanKop)), gedaan),
      h("div", { class: "maat" }, h("dt", null, t("voortgang_snelheid_kop")), snelheid),
      h("div", { class: "maat" }, h("dt", null, t("voortgang_rest_kop")), rest),
    ),
  );

  return {
    el,
    ververs(klus: Klus) {
      const m = klus.meter;
      const v = m.laatste;
      const f = klus.klaar ? 1 : m.fractie;
      const p = Math.floor(f * 100);
      weg.zet(f);
      vasteCijfers(procent, getal(p));
      const tekst = v?.tekst ? tk(v.tekst) : "";
      const fase = v ? faseNaam(v.fase) : "";
      nu.replaceChildren();
      if (fase || tekst) {
        if (tekst) nu.append(h("span", null, `${fase ? `${fase}: ` : ""}`), h("strong", null, tekst));
        else nu.append(h("span", null, fase));
      }
      const totaal = v?.totaal ?? 0;
      vasteCijfers(gedaan, totaal > 0 ? t("voortgang_van", { gedaan: grootte(v?.gedaan ?? 0) || "0 MB", totaal: grootte(totaal) }) : "");
      const s = m.snelheid;
      vasteCijfers(snelheid, s && v && v.gedaan > 0 ? t("voortgang_snelheid", { n: grootte(s) }) : "");
      const r = m.rest;
      const restTekst = klus.klaar
        ? ""
        : r !== null && v && v.gedaan > 0
          ? r < 50
            ? t("voortgang_rest_kort")
            : t("voortgang_rest", { tijd: duur(r) })
          : t("voortgang_rest_rekenen");
      vasteCijfers(rest, restTekst);
      const kwart = Math.floor(p / 25);
      if (kwart > laatsteKwart && p < 100) {
        laatsteKwart = kwart;
        zegAan(`${t("voortgang_procent", { n: getal(p) })}. ${t("voortgang_rest_kop")}: ${restTekst}`);
      }
    },
  };
}
