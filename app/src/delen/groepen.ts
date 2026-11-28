// De zeven groepen als dozen, met wat erin zit. Gebruikt op het oude apparaat
// (overzicht) en op het nieuwe (wat er komt).

import { h, vul, uid, type Kind } from "../ui";
import { t, tk, mv, grootte, getal } from "../taal";
import type { Sleutel } from "../teksten";
import { SOORTEN, type Onderdeel, type Soort } from "../model";
import { staat, dekkingVoor, gaatMee, kanMee, kinderenVan, ouderVan, som, vraagtSchijftoegang, zetAan } from "../staat";
import { doosTegel, drukSvg, icoon } from "./iconen";
import { VORM, rustig, schuifMee, speel } from "../beweging";

export interface GroepenOpties {
  bijWijziging: () => void;
  /** Knop "Geef toegang" bij onderdelen die Volledige schijftoegang vragen. */
  naarToegang?: () => void;
}

const TEL: Record<Soort, [Sleutel, Sleutel]> = {
  apps: ["tel_apps_1", "tel_apps"],
  app_gegevens: ["tel_apps_1", "tel_apps"],
  browsers: ["tel_browsers_1", "tel_browsers"],
  sleutels: ["tel_onderdelen_1", "tel_onderdelen"],
  systeem: ["tel_onderdelen_1", "tel_onderdelen"],
  bestanden: ["tel_mappen_1", "tel_mappen"],
  ontwikkelaar: ["tel_onderdelen_1", "tel_onderdelen"],
};

const EERST = 8;

export function groepNaam(soort: Soort): string {
  return t(`groep_${soort}` as Sleutel);
}

function groepUitleg(soort: Soort): string {
  if (soort === "systeem") {
    const bron = staat.rol === "nieuw" ? staat.ontvangst?.bron.os : staat.apparaat?.os;
    if (bron === "windows") return t("groep_systeem_uitleg_win");
  }
  return t(`groep_${soort}_uitleg` as Sleutel);
}

function kleurVan(naam: string): string {
  let n = 0;
  for (let i = 0; i < naam.length; i++) n = (n * 31 + naam.charCodeAt(i)) % 360;
  return `hsl(${n} 42% 40%)`;
}

function rijIcoon(o: Onderdeel): HTMLElement {
  if (o.icoon) return h("span", { class: "rij-icoon" }, h("img", { src: o.icoon, alt: "" }));
  const metLetter = o.soort === "apps" || o.soort === "app_gegevens" || (o.soort === "sleutels" && o.hoort_bij);
  if (metLetter) {
    const naam = tk(o.naam);
    return h("span", { class: "rij-icoon", style: `background:${kleurVan(naam)}`, "aria-hidden": "true" }, naam.trim().charAt(0).toUpperCase());
  }
  return h("span", { class: "rij-icoon lijn", "aria-hidden": "true", html: drukSvg(o.soort) });
}

function nietPlak(): string {
  if (staat.rol === "nieuw") return t("dekking_niet_hier");
  return staat.doelOs === "windows" ? t("dekking_niet_windows") : t("dekking_niet_mac");
}

function standVan(el: HTMLElement): string {
  if (el.getAttribute("aria-checked") !== "true") return "uit";
  return el.classList.contains("deels") ? "deels" : "aan";
}

const KLEUR: Record<string, string> = {
  uit: "var(--lijn-sterk)",
  aan: "var(--den)",
  deels: "color-mix(in srgb, var(--den) 50%, var(--lijn-sterk))",
};

/** Laat het bolletje van een schakelaar van zijn oude stand naar de nieuwe schuiven. */
function schuifSchakelaar(el: HTMLElement, oud: string): void {
  const nieuw = standVan(el);
  const weg = el.classList.contains("klein") ? 16 : 20;
  const plek = (stand: string): number => (stand === "aan" ? weg : stand === "deels" ? 10 : 0);
  try {
    el.animate([{ transform: `translateX(${plek(oud)}px)` }, { transform: `translateX(${plek(nieuw)}px)` }], {
      duration: 260,
      easing: VORM.veer,
      pseudoElement: "::after",
    });
    el.animate([{ backgroundColor: KLEUR[oud] }, { backgroundColor: KLEUR[nieuw] }], { duration: 200, easing: "ease-out" });
  } catch {
    // Kan deze motor dat niet, dan springt de schakelaar gewoon om.
  }
}

export function groepen(opties: GroepenOpties): HTMLElement {
  const wortel = h("div", { class: "groepen" });

  /** De stand van elke schakelaar, om na het opbouwen te zien welke is omgegaan. */
  function schakelstanden(): Map<string, string> {
    const uit = new Map<string, string>();
    for (const el of wortel.querySelectorAll<HTMLElement>(".schakelaar")) {
      if (el.dataset.focus) uit.set(el.dataset.focus, standVan(el));
    }
    return uit;
  }

  function wijzig(doe: () => void): void {
    const actief = (document.activeElement as HTMLElement | null)?.dataset?.focus;
    // Wat hierna verschijnt hoort niet opnieuw "binnen te komen" zoals bij een nieuw scherm.
    wortel.closest(".blad")?.classList.remove("komt");
    const beweeg = !rustig();
    const schuif = schuifMee(wortel, ".groep");
    const standen = beweeg ? schakelstanden() : null;
    const wasOpen = new Set(staat.open);
    doe();
    // Een groep die dichtgaat: bewaar een kopie van de inhoud, die straks zichtbaar oprolt.
    const rollen: [Soort, HTMLElement][] = [];
    if (beweeg) {
      for (const soort of wasOpen) {
        if (staat.open.has(soort)) continue;
        const inhoud = wortel.querySelector<HTMLElement>(`.groep[data-sleutel="${soort}"] .groep-inhoud`);
        if (!inhoud) continue;
        const kopie = inhoud.cloneNode(true) as HTMLElement;
        kopie.classList.add("groep-schim");
        kopie.inert = true;
        kopie.setAttribute("aria-hidden", "true");
        for (const x of [kopie, ...kopie.querySelectorAll("[id], [data-focus], [for]")]) {
          x.removeAttribute("id");
          x.removeAttribute("data-focus");
          x.removeAttribute("for");
        }
        rollen.push([soort, kopie]);
      }
    }
    vul(wortel, bouw());
    for (const [soort, kopie] of rollen) {
      const g = wortel.querySelector<HTMLElement>(`.groep[data-sleutel="${soort}"]`);
      if (!g) continue;
      g.classList.add("sluit");
      g.appendChild(kopie);
      const rol = kopie.animate(
        [
          { clipPath: "inset(0 -2px 0 -2px)", opacity: 1 },
          { clipPath: "inset(0 -2px 100% -2px)", opacity: 0.5 },
        ],
        { duration: 300, easing: VORM.zacht, fill: "forwards" },
      );
      const klaar = (): void => {
        kopie.remove();
        g.classList.remove("sluit");
      };
      rol.finished.then(klaar, klaar);
    }
    if (actief) wortel.querySelector<HTMLElement>(`[data-focus="${CSS.escape(actief)}"]`)?.focus({ preventScroll: true });
    schuif();
    if (standen) {
      // Schakelaars die zijn omgegaan schuiven van hun oude stand naar de nieuwe.
      for (const el of wortel.querySelectorAll<HTMLElement>(".schakelaar")) {
        const oud = el.dataset.focus ? standen.get(el.dataset.focus) : undefined;
        if (oud && oud !== standVan(el)) schuifSchakelaar(el, oud);
      }
      // De rijen van een groep die net open ging komen na elkaar in beeld.
      for (const soort of staat.open) {
        if (wasOpen.has(soort)) continue;
        const rijen = wortel.querySelectorAll<HTMLElement>(`.groep[data-sleutel="${soort}"] .groep-inhoud > *`);
        rijen.forEach((rij, i) => {
          if (i < 14) speel(rij, [{ opacity: 0, transform: "translateY(-8px)" }, { opacity: 1, transform: "none" }], { duration: 280, delay: 50 + i * 22 });
        });
      }
    }
    opties.bijWijziging();
  }

  function schakelaar(aan: boolean, naam: string, focus: string, bij: () => void, extra: { uit?: boolean; deels?: boolean; klein?: boolean } = {}): HTMLElement {
    return h("button", {
      class: `schakelaar${extra.deels ? " deels" : ""}${extra.klein ? " klein" : ""}`,
      type: "button",
      role: "switch",
      "aria-checked": aan ? "true" : "false",
      "aria-label": naam,
      disabled: extra.uit ?? false,
      "data-focus": focus,
      onclick: bij,
    });
  }

  function rij(o: Onderdeel, metKinderen: boolean): HTMLElement {
    const aan = gaatMee(o);
    const kan = kanMee(o);
    const ouder = ouderVan(o);
    const dekking = dekkingVoor(o, staat.doelOs);
    const zonderToegang = staat.rol === "oud" && staat.toegang === false && vraagtSchijftoegang(o);

    let onder: Kind;
    if (dekking && dekking.soort !== "volledig") {
      onder = h(
        "span",
        { class: "rij-dekking" },
        h("span", { class: `plak${dekking.soort === "niet" ? " niet" : ""}` }, dekking.soort === "niet" ? nietPlak() : t("dekking_deels")),
        h("span", null, tk(dekking.uitleg)),
      );
    } else if (zonderToegang) {
      onder = h(
        "span",
        { class: "rij-dekking" },
        h("span", { class: "plak stil" }, t("vraagt_schijftoegang")),
        opties.naarToegang ? h("button", { class: "tekstknop", type: "button", "data-focus": `t:${o.id}`, onclick: opties.naarToegang }, t("geef_toegang")) : null,
      );
    } else {
      onder = o.uitleg ? h("span", { class: "rij-uitleg" }, tk(o.uitleg)) : null;
    }

    let bijhorend: Kind = null;
    if (metKinderen) {
      const kinderen = kinderenVan(o.id);
      if (kinderen.length) {
        bijhorend = h(
          "span",
          { class: "bijhorend" },
          kinderen.map((kind) => {
            const id = uid("vink");
            const label = kind.soort === "app_gegevens" ? t("hoort_bij_instellingen") : tk(kind.uitleg) || tk(kind.naam);
            const maat = grootte(kind.grootte);
            return h(
              "label",
              { class: "vinkje", for: id },
              h("input", {
                type: "checkbox",
                id,
                checked: gaatMee(kind),
                disabled: !aan || !kanMee(kind),
                "data-focus": `k:${kind.id}`,
                onchange: (e: Event) => {
                  const nu = (e.target as HTMLInputElement).checked;
                  wijzig(() => zetAan(kind, nu));
                },
              }),
              h("span", null, maat ? `${label}, ${maat}` : label),
            );
          }),
        );
      }
    }

    return h(
      "div",
      { class: `rij${aan ? "" : " uit"}` },
      rijIcoon(o),
      h("div", { class: "rij-tekst" }, h("span", { class: "rij-naam" }, tk(o.naam)), onder, bijhorend),
      h("span", { class: "rij-maat cijfers" }, grootte(o.grootte)),
      schakelaar(aan, t("onderdeel_schakelaar", { naam: tk(o.naam) }), `o:${o.id}`, () => wijzig(() => zetAan(o, !aan)), {
        uit: !kan || Boolean(ouder && !kanMee(ouder)),
        klein: true,
      }),
    );
  }

  function groep(soort: Soort): HTMLElement | null {
    const alle = staat.onderdelen.filter((o) => o.soort === soort);
    if (!alle.length) return null;
    const mee = alle.filter(gaatMee);
    const open = staat.open.has(soort);
    const naam = groepNaam(soort);
    const [enkel, meer] = TEL[soort];
    const paneel = `groep-${soort}`;

    const kanNiet = staat.doelOs ? alle.filter((o) => dekkingVoor(o, staat.doelOs)?.soort === "niet").length : 0;
    const telTekst = mee.length === alle.length ? mv(alle.length, enkel, meer) : t("tel_van", { a: getal(mee.length), n: mv(alle.length, enkel, meer) });
    const gewicht = grootte(som(mee));

    // In de groep Programma's hangen instellingen onder hun programma.
    const rijen = soort === "apps" ? alle.filter((o) => !o.hoort_bij) : alle;
    const allesTonen = staat.uitgeklapt.has(soort) || rijen.length <= EERST + 2;
    const zichtbaar = allesTonen ? rijen : rijen.slice(0, EERST);

    return h(
      "section",
      { class: `groep${open ? " open" : ""}${mee.length ? "" : " leeg"}`, "aria-label": naam, "data-sleutel": soort },
      h(
        "div",
        { class: "groep-kop" },
        h(
          "button",
          {
            class: "groep-open",
            type: "button",
            "aria-expanded": open ? "true" : "false",
            "aria-controls": paneel,
            "data-focus": `g:${soort}`,
            onclick: () =>
              wijzig(() => {
                if (open) staat.open.delete(soort);
                else staat.open.add(soort);
              }),
          },
          doosTegel(soort),
          h("span", null, h("span", { class: "groep-naam" }, naam), h("span", { class: "groep-uitleg" }, groepUitleg(soort))),
          h(
            "span",
            { class: "groep-maat cijfers" },
            h("span", { class: "tel" }, telTekst),
            kanNiet
              ? h("span", { class: "waarschuw" }, mv(kanNiet, "dekking_tel_niet_1", "dekking_tel_niet"))
              : gewicht
                ? h("span", { class: "gewicht" }, gewicht)
                : null,
          ),
          icoon("winkel", "winkel"),
        ),
        schakelaar(mee.length > 0, t("groep_schakelaar", { naam }), `s:${soort}`, () =>
          wijzig(() => {
            const aan = mee.length === 0 || mee.length < alle.filter(kanMee).length;
            for (const o of alle) if (kanMee(o) || !aan) zetAan(o, aan);
          }),
          { deels: mee.length > 0 && mee.length < alle.filter(kanMee).length },
        ),
      ),
      open
        ? h(
            "div",
            { class: "groep-inhoud", id: paneel },
            zichtbaar.map((o) => rij(o, soort === "apps")),
            rijen.length > zichtbaar.length || (staat.uitgeklapt.has(soort) && rijen.length > EERST + 2)
              ? h(
                  "button",
                  {
                    class: "tekstknop meer",
                    type: "button",
                    "data-focus": `meer:${soort}`,
                    onclick: () =>
                      wijzig(() => {
                        if (staat.uitgeklapt.has(soort)) staat.uitgeklapt.delete(soort);
                        else staat.uitgeklapt.add(soort);
                      }),
                  },
                  staat.uitgeklapt.has(soort) ? t("minder_tonen") : t("meer_tonen", { n: getal(rijen.length) }),
                )
              : null,
          )
        : null,
    );
  }

  function bouw(): Kind {
    return SOORTEN.map(groep);
  }

  vul(wortel, bouw());
  return wortel;
}
