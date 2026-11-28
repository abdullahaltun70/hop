// Scherm 11 (nieuw): het verslag. Wat gelukt is, wat je zelf nog doet, ongedaan maken, bewaren.

import { h, uid, vul, type Kind } from "../ui";
import { t, tk, mv, geduurd, getal } from "../taal";
import type { Sleutel } from "../teksten";
import { SOORTEN, type Soort, type Stap, type Status, type Uitkomst } from "../model";
import { kop, knop, melding, herteken, ga, sluitApp, vraag, type Beeld } from "../kader";
import { staat, volg } from "../staat";
import { bewaarVerslag, maakOngedaan, openAdres } from "../verloop";
import { doosTegel, icoon, tekeningKlaar, type IcoonNaam } from "../delen/iconen";
import { groepNaam } from "../delen/groepen";
import { uitpakken } from "../delen/feest";
import { VORM, loopOp, schuifMee, speel } from "../beweging";

const VOLGORDE: Status[] = ["mislukt", "deels", "overgeslagen", "gelukt"];
const STATUS_NAAM: Record<Status, Sleutel> = {
  gelukt: "klaar_gelukt",
  deels: "klaar_deels",
  mislukt: "klaar_mislukt",
  overgeslagen: "klaar_overgeslagen",
};
const STATUS_ICOON: Record<Status, IcoonNaam> = { gelukt: "vink", deels: "info", mislukt: "kruis", overgeslagen: "min" };

export async function vraagOngedaan(): Promise<void> {
  const ja = await vraag({
    kop: t("ongedaan_kop"),
    uitleg: t("ongedaan_uitleg"),
    ja: t("ongedaan_ja"),
    nee: t("ongedaan_nee"),
    gevaar: true,
  });
  if (ja) void maakOngedaan();
}

export function klaar(): Beeld {
  const v = staat.verslag;
  if (!v) {
    return { blad: h("div", null, kop(t("fout_kop"), t("fout_onbekend"))), halte: 3 };
  }
  if (staat.terugBezig) {
    return {
      blad: h("div", { class: "wachtblok" }, h("div", { class: "draai groot" }), kop(t("ongedaan_bezig"))),
      halte: 3,
      ritKlaar: true,
    };
  }

  const bij = new Map(staat.onderdelen.map((o) => [o.id, o]));
  const naam = (u: Uitkomst): string => {
    const o = bij.get(u.id);
    return o ? tk(o.naam) : u.id;
  };
  const soortVan = (u: Uitkomst): Soort | null => bij.get(u.id)?.soort ?? null;

  const tel: Record<Status, number> = { gelukt: 0, deels: 0, mislukt: 0, overgeslagen: 0 };
  for (const u of v.uitkomsten) tel[u.status] += 1;
  const totaal = Math.max(1, v.uitkomsten.length);

  // ── Wat de gebruiker zelf nog doet: eerst wat mislukt is.
  const stappen: { sleutel: string; stap: Stap; status: Status | null }[] = [];
  for (const status of VOLGORDE) {
    for (const u of v.uitkomsten) {
      if (u.status !== status) continue;
      u.handmatig.forEach((stap, i) => stappen.push({ sleutel: `${u.id}#${i}`, stap, status: u.status }));
    }
  }
  v.handmatig.forEach((stap, i) => stappen.push({ sleutel: `algemeen#${i}`, stap, status: null }));

  const teller = h("span", { class: "stappen-teller cijfers", "aria-live": "polite" });
  const zetTeller = (): void => {
    const af = stappen.filter((s) => staat.afgevinkt.has(s.sleutel)).length;
    teller.textContent = stappen.length ? t("klaar_zelf_teller", { a: getal(af), n: getal(stappen.length) }) : "";
  };
  zetTeller();

  const stapRij = (s: (typeof stappen)[number]): HTMLElement => {
    const id = uid("stap");
    const tekst = tk(s.stap.tekst);
    const li = h(
      "li",
      { class: `stap${staat.afgevinkt.has(s.sleutel) ? " af" : ""}` },
      h(
        "span",
        { class: "vinkje groot" },
        h("input", {
          type: "checkbox",
          id,
          checked: staat.afgevinkt.has(s.sleutel),
          "aria-label": t("klaar_zelf_afvinken", { tekst }),
          "data-focus": `stap:${s.sleutel}`,
          onchange: (e: Event) => {
            if ((e.target as HTMLInputElement).checked) staat.afgevinkt.add(s.sleutel);
            else staat.afgevinkt.delete(s.sleutel);
            li.classList.toggle("af", staat.afgevinkt.has(s.sleutel));
            speel(e.target as HTMLElement, [{ transform: "scale(0.8)" }, { transform: "none" }], { duration: 300, easing: VORM.veer });
            zetTeller();
          },
        }),
      ),
      h(
        "label",
        { class: "stap-tekst", for: id },
        s.status === "mislukt" ? h("span", { class: "plak niet" }, t("klaar_mislukt")) : null,
        h("span", null, tekst),
      ),
      s.stap.open
        ? knop(tk(s.stap.knop) || t("klaar_bewaard_open"), () => openAdres(s.stap.open as string), {
            klasse: "klein",
            focus: `open:${s.sleutel}`,
          })
        : null,
    );
    return li;
  };

  // ── Wat er is neergezet, per groep.
  const groep = (soort: Soort): HTMLElement | null => {
    const lijst = v.uitkomsten.filter((u) => soortVan(u) === soort);
    if (!lijst.length) return null;
    const open = staat.open.has(soort);
    const n: Record<Status, number> = { gelukt: 0, deels: 0, mislukt: 0, overgeslagen: 0 };
    for (const u of lijst) n[u.status] += 1;
    const paneel = `uitkomst-${soort}`;
    const gesorteerd = VOLGORDE.flatMap((s) => lijst.filter((u) => u.status === s));
    return h(
      "section",
      { class: `uitgroep${open ? " open" : ""}`, "data-sleutel": soort },
      h(
        "button",
        {
          class: "uitgroep-kop",
          type: "button",
          "aria-expanded": open ? "true" : "false",
          "aria-controls": paneel,
          "data-focus": `u:${soort}`,
          onclick: () => {
            const scherm = document.getElementById("scherm") as HTMLElement;
            const schuif = schuifMee(scherm, ".uitgroep");
            if (open) staat.open.delete(soort);
            else staat.open.add(soort);
            herteken();
            schuif();
            if (!open) {
              scherm.querySelectorAll<HTMLElement>(`.uitgroep[data-sleutel="${soort}"] .uitkomst`).forEach((rij, i) => {
                if (i < 14) speel(rij, [{ opacity: 0, transform: "translateY(-8px)" }, { opacity: 1, transform: "none" }], { duration: 280, delay: 50 + i * 22 });
              });
            }
          },
        },
        doosTegel(soort, true),
        h("span", { class: "uitgroep-naam" }, groepNaam(soort)),
        h(
          "span",
          { class: "uitgroep-tel cijfers" },
          n.mislukt ? h("span", { class: "plak niet" }, `${getal(n.mislukt)} ${t("klaar_mislukt").toLowerCase()}`) : null,
          n.deels ? h("span", { class: "plak" }, `${getal(n.deels)} ${t("klaar_deels").toLowerCase()}`) : null,
          h("span", { class: "plak goed" }, `${getal(n.gelukt)} ${t("klaar_gelukt").toLowerCase()}`),
        ),
        icoon("winkel", "winkel"),
      ),
      open
        ? h(
            "ul",
            { class: "uitkomsten", id: paneel },
            gesorteerd.map((u) =>
              h(
                "li",
                { class: `uitkomst ${u.status}` },
                h("span", { class: "status", title: t(STATUS_NAAM[u.status]) }, icoon(STATUS_ICOON[u.status]), h("span", { class: "alleen-lezer" }, t(STATUS_NAAM[u.status]))),
                h("span", null, h("span", { class: "rij-naam" }, naam(u)), u.regels.map((r) => h("span", { class: "rij-uitleg" }, tk(r)))),
              ),
            ),
          )
        : null,
    );
  };

  const balk = h(
    "div",
    {
      class: "uitslag",
      role: "img",
      "aria-label": t("klaar_balk", { gelukt: getal(tel.gelukt), deels: getal(tel.deels), mislukt: getal(tel.mislukt), over: getal(tel.overgeslagen) }),
    },
    (["gelukt", "deels", "mislukt", "overgeslagen"] as Status[]).map((s) =>
      tel[s] ? h("span", { class: `stuk ${s}`, style: `flex-grow:${Math.max(tel[s] / totaal, 0.012)}` }) : null,
    ),
  );
  const tellers: [HTMLElement, number][] = [];
  const legenda = h(
    "ul",
    { class: "legenda cijfers", "aria-hidden": "true" },
    (["gelukt", "deels", "mislukt", "overgeslagen"] as Status[]).map((s) => {
      if (!tel[s]) return null;
      const aantal = h("strong", null, getal(tel[s]));
      tellers.push([aantal, tel[s]]);
      return h("li", { class: s }, h("span", { class: "bol" }), aantal, ` ${t(STATUS_NAAM[s]).toLowerCase()}`);
    }),
  );

  const bewaard: Kind = staat.bewaardPad
    ? melding(
        "goed",
        t("klaar_bewaard"),
        h("span", { class: "kiesbaar pad" }, staat.bewaardPad),
        knop(t("klaar_bewaard_open"), () => openAdres(staat.bewaardPad as string), { klasse: "klein", focus: "open-verslag" }),
      )
    : staat.formFout
      ? melding("fout", null, tk(staat.formFout))
      : null;

  const zelf = h("div", { class: "zelf" });
  vul(
    zelf,
    h("div", { class: "tussenkop" }, h("h2", null, mv(stappen.length, "klaar_zelf_kop_1", "klaar_zelf_kop")), teller),
    stappen.length ? h("ul", { class: "stappen" }, stappen.map(stapRij)) : h("p", { class: "zacht" }, t("klaar_zelf_geen")),
  );

  const blad = h(
    "div",
    { class: "klaar" },
    h(
      "div",
      { class: "klaar-kop" },
      h("span", { class: "klaar-beeld", html: tekeningKlaar }),
      h(
        "div",
        null,
        h("h1", null, t("klaar_kop")),
        h("p", null, t("klaar_uitleg", { bron: v.bron.naam, doel: v.doel.naam, tijd: geduurd(v.seconden) })),
      ),
    ),
    h("div", { class: "uitslag-blok" }, balk, legenda),
    bewaard,
    h(
      "div",
      { class: "klaar-kolommen" },
      zelf,
      h("div", { class: "gedaan-lijst" }, h("div", { class: "tussenkop" }, h("h2", null, t("klaar_gedaan_kop"))), SOORTEN.map(groep)),
    ),
  );

  const stop = volg(herteken);
  let stopTellers: (() => void) | null = null;
  let tellerKlok = 0;
  return {
    blad,
    halte: 3,
    ritKlaar: true,
    weg: () => {
      stop();
      window.clearTimeout(tellerKlok);
      stopTellers?.();
    },
    // Het moment zelf: de vink komt uit de doos, er springt wat mee omhoog, en de cijfers lopen op.
    binnen: () => {
      if (tel.gelukt > 0) uitpakken(blad.querySelector(".klaar-beeld svg"));
      tellerKlok = window.setTimeout(() => {
        stopTellers = loopOp((deel) => {
          for (const [el, n] of tellers) el.textContent = getal(Math.round(n * deel));
        }, 1000);
      }, 560);
    },
    links: knop(t("klaar_ongedaan"), () => void vraagOngedaan(), { soort: "stil", icoon: "terugdraai", focus: "ongedaan" }),
    rechts: [
      knop(t("klaar_bewaar"), () => void bewaarVerslag(), { icoon: "bewaar", focus: "bewaar" }),
      knop(t("sluit_app"), sluitApp, { soort: "hoofd", focus: "sluit" }),
    ],
  };
}

export function teruggezet(): Beeld {
  const fouten = staat.terugFouten;
  return {
    blad: h(
      "div",
      { class: "smal" },
      kop(t("ongedaan_klaar_kop"), t("ongedaan_klaar_uitleg")),
      fouten.length
        ? melding("let-op", t("ongedaan_fouten_kop"), h("ul", { class: "puntjes" }, fouten.map((f) => h("li", null, f))))
        : null,
    ),
    halte: 1,
    links: null,
    rechts: [
      knop(t("sluit_app"), sluitApp, { focus: "sluit" }),
      staat.ontvangst ? knop(t("ongedaan_opnieuw"), () => ga("watkomt"), { soort: "hoofd", focus: "opnieuw" }) : null,
    ],
  };
}
