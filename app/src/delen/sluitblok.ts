// Programma's die even dicht moeten: lijst, "Sluit ze voor me", en wat er open bleef.

import { h, type Kind } from "../ui";
import { t } from "../taal";
import { knop, melding } from "../kader";
import { staat, meld } from "../staat";
import { kijkOpnieuw, sluitApps } from "../verloop";

/** Geeft null als er niets dicht hoeft en er ook niets geprobeerd is. */
export function sluitblok(): Kind {
  const open = staat.openApps ?? [];
  if (!open.length) {
    return staat.sluitGeprobeerd ? melding("goed", t("voor_apps_dicht"), null) : null;
  }
  const lijst = h("ul", { class: "applijst" }, open.map((naam) => h("li", null, naam)));
  if (staat.sluitBezig) {
    return melding("gewoon", t("voor_apps_bezig"), lijst, h("div", { class: "draai" }));
  }
  const uitleg = t(staat.rol === "nieuw" ? "voor_apps_uitleg_nieuw" : "voor_apps_uitleg");
  if (staat.sluitGeprobeerd) {
    return melding("let-op", t("voor_apps_bleef"), lijst, [
      knop(t("voor_apps_kijk"), () => void kijkOpnieuw(), { klasse: "klein", focus: "kijk-opnieuw" }),
      staat.tochOpen
        ? null
        : knop(t("voor_toch"), () => {
            staat.tochOpen = true;
            meld();
          }, { klasse: "klein", soort: "stil", focus: "toch-door" }),
    ]);
  }
  return melding(
    "let-op",
    open.length === 1 ? t("voor_apps_kop_1") : t("voor_apps_kop"),
    [lijst, h("p", null, uitleg)],
    knop(open.length === 1 ? t("voor_apps_knop_1") : t("voor_apps_knop"), () => void sluitApps(), { klasse: "klein", focus: "sluit-apps" }),
  );
}

/** Mag de gebruiker verder? Ja als alles dicht is, of als hij bewust doorgaat. */
export function magVerder(): boolean {
  return !(staat.openApps ?? []).length || staat.tochOpen;
}
