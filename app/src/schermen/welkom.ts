// Scherm 1: wat is dit apparaat?

import { h } from "../ui";
import { t } from "../taal";
import type { Sleutel } from "../teksten";
import { kop, type Beeld } from "../kader";
import { staat } from "../staat";
import { kiesRol } from "../verloop";
import { icoon, tekeningNieuw, tekeningOud, type IcoonNaam } from "../delen/iconen";
import { hopDoos } from "../delen/hop";

function keuze(rol: "oud" | "nieuw"): HTMLElement {
  const titel = t(rol === "oud" ? "welkom_oud" : "welkom_nieuw");
  const uitleg = t(rol === "oud" ? "welkom_oud_uitleg" : "welkom_nieuw_uitleg");
  return h(
    "button",
    { class: `keuze ${rol}`, type: "button", "data-focus": `rol:${rol}`, onclick: () => void kiesRol(rol) },
    h("span", { class: "beeld", html: rol === "oud" ? tekeningOud : tekeningNieuw }),
    h("span", { class: "tekst" }, h("span", { class: "titel" }, titel), h("span", { class: "uitleg" }, uitleg)),
  );
}

export function welkom(): Beeld {
  const beloftes: [IcoonNaam, Sleutel][] = [
    ["schild", "belofte_niets_weg"],
    ["slot", "belofte_versleuteld"],
    ["terugdraai", "belofte_terug"],
  ];
  const keuzes = h("div", { class: "keuzes" }, keuze("oud"), keuze("nieuw"));
  const blad = h("div", { class: "welkom" }, kop(t("welkom_kop"), t("welkom_intro")), keuzes);
  return {
    blad,
    halte: null,
    weg: hopDoos(keuzes),
    links: h(
      "ul",
      { class: "beloftes" },
      beloftes.map(([beeld, sleutel]) => h("li", null, icoon(beeld), t(sleutel))),
    ),
    rechts: staat.apparaat?.naam ? h("span", { class: "som" }, t("welkom_dit_is", { naam: staat.apparaat.naam })) : null,
  };
}
