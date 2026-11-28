// Over Hop, "Wat is er nieuw" en bijwerken: één venster in drie gedaanten.
//   over        versienummer, wat er per versie nieuw is, en de weg naar de site en de broncode
//   update      wat er nieuw is in de versie die klaarstaat, met de knop om bij te werken
//   bijgewerkt  één keer na een update: dit is er nieuw

import { h, vasteCijfers, vul, type Kind } from "../ui";
import { t, tk, taal, grootte } from "../taal";
import type { Uitgave } from "../model";
import { erLooptIets, staat, volg } from "../staat";
import { UITGAVEN, bijgewerktGezien, installeer, magStoren, nieuwSinds, update, vergelijk, volgUpdate, zoek } from "../bijwerken";
import { icoon, merkSvg } from "./iconen";
import { voortgangsweg } from "./voortgang";
import { speel } from "../beweging";

const SITE = "https://hop.aaltun.nl";
const BRON = "https://github.com/abdullahaltun70/hop";

export type Gedaante = "over" | "update" | "bijgewerkt";

let open: HTMLDialogElement | null = null;

function datum(d: string | null): string {
  if (!d) return "";
  const dag = new Date(`${d}T12:00:00`);
  if (isNaN(dag.getTime())) return "";
  return new Intl.DateTimeFormat(taal() === "nl" ? "nl-NL" : "en-GB", { day: "numeric", month: "long", year: "numeric" }).format(dag);
}

function punten(u: Uitgave): HTMLElement {
  return h("ul", { class: "nieuw-punten" }, u.punten.map((p) => h("li", null, icoon("vink"), h("span", null, tk(p)))));
}

function uitgave(u: Uitgave, nu: boolean): HTMLElement {
  return h(
    "section",
    { class: "uitgave" },
    h("h3", null, h("span", { class: "cijfers" }, u.versie), nu ? h("span", { class: "plak goed" }, t("over_deze")) : null, h("span", { class: "uitgave-datum" }, datum(u.datum))),
    punten(u),
  );
}

function link(tekst: string, adres: string, focus: string): HTMLElement {
  return h(
    "button",
    { class: "tekstknop buitenlink", type: "button", "data-focus": focus, onclick: () => void staat.brug.roep("open", { adres }).catch(() => undefined) },
    h("span", null, tekst),
    icoon("open_buiten"),
  );
}

/** Opent het venster. Is er al een open, dan wisselt het van gedaante. */
export function openPaneel(gedaante: Gedaante): void {
  open?.close();
  const kopId = "paneel-kop";
  // Over Hop heeft als kop alleen "Hop"; de schermlezer krijgt daar de volledige naam.
  const d = h("dialog", { class: `paneel ${gedaante}`, "aria-labelledby": gedaante === "over" ? null : kopId, "aria-label": gedaante === "over" ? t("over_knop") : null });
  const binnen = h("div", { class: "binnen" });
  d.appendChild(binnen);
  let zoekUitkomst: "nieuw" | "geen" | "fout" | "later" | null = null;
  let weg: ReturnType<typeof voortgangsweg> | null = null;

  const sluit = (): void => d.close();
  const sluitknop = (): HTMLElement =>
    h("button", { class: "paneel-sluit", type: "button", "aria-label": t("sluit"), title: t("sluit"), "data-focus": "paneel-sluit", onclick: sluit }, icoon("kruis"));

  function tekenOver(): Kind {
    const bezig = update.stand === "zoeken";
    let stand: Kind;
    if (update.nieuw) {
      stand = h(
        "div",
        { class: "melding goed over-update" },
        icoon("bewaar"),
        h(
          "div",
          { class: "inhoud" },
          h("strong", null, t("update_staat_klaar", { v: update.nieuw.versie })),
          magStoren() ? null : h("div", null, t("update_wacht")),
          h("div", { class: "acties" }, h("button", { class: "knop klein", type: "button", "data-focus": "naar-update", onclick: () => openPaneel("update") }, h("span", null, t("update_bekijk")))),
        ),
      );
    } else if (bezig) {
      stand = h("p", { class: "over-stand" }, h("span", { class: "draai" }), t("over_zoeken"));
    } else if (zoekUitkomst === "geen") {
      stand = h("p", { class: "over-stand goed", role: "status" }, icoon("vink"), t("over_nieuwste"));
    } else if (zoekUitkomst === "fout") {
      stand = h("p", { class: "over-stand", role: "status" }, t("over_zoek_fout"));
    } else {
      stand = h(
        "button",
        {
          class: "tekstknop",
          type: "button",
          "data-focus": "zoek-update",
          onclick: async () => {
            zoekUitkomst = await zoek(true);
            teken(true);
          },
        },
        t("over_zoek"),
      );
    }
    return [
      h(
        "div",
        { class: "over-kop" },
        h("span", { class: "over-merk", html: merkSvg, "aria-hidden": "true" }),
        h("div", null, h("h2", { id: kopId }, "Hop"), h("p", { class: "over-versie cijfers" }, t("over_versie", { v: update.versie }))),
        sluitknop(),
      ),
      h("p", { class: "over-uitleg" }, t("over_uitleg")),
      h("div", { class: "over-update-vak", "aria-live": "polite" }, stand),
      h("h3", { class: "paneel-tussenkop" }, t("over_nieuw_kop")),
      h("div", { class: "uitgaven", tabindex: "0", role: "group", "aria-label": t("over_nieuw_kop") }, UITGAVEN.filter((u) => vergelijk(u.versie, update.versie) <= 0).map((u) => uitgave(u, u.versie === update.versie))),
      h("div", { class: "paneel-voet" }, h("div", { class: "links" }, link(t("over_site"), SITE, "site"), link(t("over_bron"), BRON, "bron")), h("button", { class: "knop", type: "button", "data-focus": "paneel-klaar", autofocus: true, onclick: sluit }, h("span", null, t("sluit")))),
    ];
  }

  function tekenUpdate(): Kind {
    const u = update.nieuw;
    if (!u) return tekenOver();
    const ophalen = update.stand === "ophalen";
    const herstart = update.stand === "herstart";
    let onder: Kind;
    if (ophalen || herstart) {
      weg ??= voortgangsweg();
      const f = herstart ? 1 : update.totaal > 0 ? update.gedaan / update.totaal : 0;
      weg.zet(f);
      const maat = h("span", { class: "cijfers" });
      vasteCijfers(maat, update.totaal > 0 && !herstart ? t("voortgang_van", { gedaan: grootte(update.gedaan) || "0 MB", totaal: grootte(update.totaal) }) : "");
      const klaarMetOphalen = update.totaal > 0 && update.gedaan >= update.totaal;
      onder = h(
        "div",
        { class: "update-loopt", role: "status" },
        h("div", { class: "update-regel" }, h("strong", null, herstart ? t("update_herstart") : klaarMetOphalen ? t("update_neerzetten") : t("update_ophalen")), maat),
        weg.el,
      );
    } else {
      const mag = magStoren();
      onder = [
        update.fout ? h("div", { class: "melding fout", role: "alert" }, icoon("uitroep"), h("div", { class: "inhoud" }, h("strong", null, t("update_fout_kop")), h("div", null, tk(update.fout)))) : null,
        h("p", { class: "paneel-noot" }, mag ? t("update_uitleg") : t("update_wacht")),
        h(
          "div",
          { class: "paneel-voet" },
          h("button", { class: "knop stil", type: "button", "data-focus": "update-later", onclick: sluit }, h("span", null, t("update_later"))),
          h(
            "button",
            { class: "knop hoofd", type: "button", "data-focus": "update-nu", disabled: !mag, autofocus: mag, onclick: () => void installeer() },
            h("span", null, update.fout ? t("opnieuw") : t("update_knop")),
          ),
        ),
      ];
    }
    return [
      h("div", { class: "paneel-kop" }, h("span", { class: "over-merk", html: merkSvg, "aria-hidden": "true" }), h("div", null, h("h2", { id: kopId }, t("update_kop", { v: u.versie })), h("p", { class: "uitgave-datum" }, datum(u.datum))), ophalen || herstart ? null : sluitknop()),
      punten(u),
      onder,
    ];
  }

  function tekenBijgewerkt(): Kind {
    const lijst = nieuwSinds(update.bijgewerktVan ?? "");
    return [
      h("div", { class: "paneel-kop" }, h("span", { class: "over-merk met-vink", "aria-hidden": "true" }, h("span", { html: merkSvg }), h("span", { class: "doos-vink" }, icoon("vink"))), h("div", null, h("h2", { id: kopId }, t("bijgewerkt_kop", { v: update.versie })), h("p", { class: "uitgave-datum" }, t("bijgewerkt_uitleg")))),
      lijst.length > 1 ? h("div", { class: "uitgaven", tabindex: "0" }, lijst.map((u) => uitgave(u, false))) : lijst[0] ? punten(lijst[0]) : null,
      h("div", { class: "paneel-voet" }, h("span", null), h("button", { class: "knop hoofd", type: "button", "data-focus": "bijgewerkt-klaar", autofocus: true, onclick: sluit }, h("span", null, t("bijgewerkt_knop")))),
    ];
  }

  /** Tekent de inhoud opnieuw; de focus blijft op dezelfde knop. */
  function teken(zacht = false): void {
    const actief = (document.activeElement as HTMLElement | null)?.dataset?.focus;
    vul(binnen, gedaante === "over" ? tekenOver() : gedaante === "update" ? tekenUpdate() : tekenBijgewerkt());
    const terug = actief ? binnen.querySelector<HTMLElement>(`[data-focus="${CSS.escape(actief)}"]`) : null;
    if (terug && !(terug as HTMLButtonElement).disabled) terug.focus({ preventScroll: true });
    else if (d.open && !binnen.contains(document.activeElement)) {
      // De knop die telt krijgt de focus, niet het kruisje.
      const doel = binnen.querySelector<HTMLElement>("[autofocus]") ?? binnen.querySelector<HTMLElement>(".paneel-voet .knop") ?? binnen.querySelector<HTMLElement>("button");
      (doel ?? d).focus({ preventScroll: true });
    }
    if (zacht) speel(binnen.querySelector(".over-update-vak"), [{ opacity: 0, transform: "translateY(4px)" }, { opacity: 1, transform: "none" }], { duration: 260 });
  }

  // Loopt het ophalen, dan alleen de balk bijwerken: zo blijft hij vloeiend lopen.
  let vorigeStand = update.stand;
  const stopUpdate = volgUpdate(() => {
    if (gedaante === "update" && update.stand === "ophalen" && vorigeStand === "ophalen" && weg) {
      const klaarMetOphalen = update.totaal > 0 && update.gedaan >= update.totaal;
      weg.zet(update.totaal > 0 ? update.gedaan / update.totaal : 0);
      const maat = binnen.querySelector<HTMLElement>(".update-regel .cijfers");
      if (maat) vasteCijfers(maat, update.totaal > 0 ? t("voortgang_van", { gedaan: grootte(update.gedaan) || "0 MB", totaal: grootte(update.totaal) }) : "");
      const kop = binnen.querySelector<HTMLElement>(".update-regel strong");
      if (kop) kop.textContent = klaarMetOphalen ? t("update_neerzetten") : t("update_ophalen");
      return;
    }
    vorigeStand = update.stand;
    teken();
  });
  // Begint er iets terwijl het venster open staat (er komt een verhuizing binnen), dan gaat de knop uit.
  let liep = erLooptIets();
  const stopStaat = volg(() => {
    if (erLooptIets() !== liep) {
      liep = erLooptIets();
      if (update.stand === "rust") teken();
    }
  });

  d.addEventListener("cancel", (e) => {
    // Tijdens het ophalen blijft het venster staan: Escape breekt niets half af.
    if (update.stand === "ophalen" || update.stand === "herstart") e.preventDefault();
  });
  d.addEventListener("click", (e) => {
    if (e.target === d && update.stand !== "ophalen" && update.stand !== "herstart") sluit();
  });
  d.addEventListener("close", () => {
    stopUpdate();
    stopStaat();
    if (open === d) open = null;
    if (gedaante === "bijgewerkt") bijgewerktGezien();
    d.remove();
  });

  teken();
  document.body.appendChild(d);
  open = d;
  d.showModal();
}

export function paneelOpen(): boolean {
  return open !== null;
}
