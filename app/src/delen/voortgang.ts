// De weg van oud naar nieuw: een balk waar een doosje overheen rijdt.

import { h } from "../ui";
import { t, getal } from "../taal";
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
