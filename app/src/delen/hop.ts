// De hop: op Welkom springt de doos van het oude apparaat naar het nieuwe. Dat is het hele
// verhaal van de app in één beweging, en het herhaalt zich rustig zolang het scherm open staat.
//
// De tekeningen zelf blijven zoals ze zijn; een kopie van de doos maakt de sprong, in een laag
// boven de twee kaarten. Niets hier vangt klikken af en niets houdt de keuze tegen.

import { VORM, boog, rustig, speel, tijdlijn } from "../beweging";

const RONDE = 5200;

function toon(el: Element | null, zichtbaar: boolean): void {
  if (el instanceof SVGElement || el instanceof HTMLElement) el.style.opacity = zichtbaar ? "1" : "0";
}

/** Start de hop tussen de twee kaarten. Geeft een functie terug om te stoppen. */
export function hopDoos(keuzes: HTMLElement): () => void {
  if (rustig()) return () => undefined;
  const lijn = tijdlijn();
  let vlucht: HTMLElement | null = null;

  const ronde = (): void => {
    const oud = keuzes.querySelector<SVGSVGElement>(".keuze.oud svg");
    const nieuw = keuzes.querySelector<SVGSVGElement>(".keuze.nieuw svg");
    const oudDoos = oud?.querySelector<SVGGElement>(".t-doos") ?? null;
    const nieuwDoos = nieuw?.querySelector<SVGGElement>(".t-doos") ?? null;
    if (!oud || !nieuw || !oudDoos || !nieuwDoos || !keuzes.isConnected) return;
    if (document.hidden || rustig()) {
      lijn.na(RONDE, ronde);
      return;
    }
    const oudVracht = [...oud.querySelectorAll<SVGGElement>(".t-vracht > g")];
    const nieuwVracht = [...nieuw.querySelectorAll<SVGGElement>(".t-vracht > g")];
    const erbij = nieuw.querySelector<SVGElement>(".t-erbij");

    // Eén keer meten per ronde; daarna beweegt alles met transform.
    const a = oud.getBoundingClientRect();
    const b = nieuw.getBoundingClientRect();
    const k = keuzes.getBoundingClientRect();
    const s = a.width / 240;
    if (s <= 0) return;
    // De voorkant van de doos staat in de oude tekening op (146, 78) en in de nieuwe op (6, 80).
    const dx = b.left - a.left + (6 - 146) * s;
    const dy = b.top - a.top + (80 - 78) * s;
    const hoogte = Math.max(54, Math.min(120, Math.abs(dx) * 0.42));

    if (!vlucht) {
      vlucht = document.createElement("div");
      vlucht.className = "hop-vlucht";
      vlucht.setAttribute("aria-hidden", "true");
      const kopie = oud.cloneNode(false) as SVGSVGElement;
      const doos = oudDoos.cloneNode(true) as SVGGElement;
      doos.querySelector(".t-vracht")?.remove();
      doos.removeAttribute("style");
      kopie.appendChild(doos);
      vlucht.appendChild(kopie);
      keuzes.appendChild(vlucht);
    }
    const v = vlucht;
    v.style.left = `${a.left - k.left}px`;
    v.style.top = `${a.top - k.top}px`;
    v.style.width = `${a.width}px`;
    v.style.height = `${a.height}px`;
    v.style.transformOrigin = `${181 * s}px ${134 * s}px`;
    v.style.transform = "";

    // 1. De laatste spullen zakken in de doos. Aan de nieuwe kant komt plek vrij.
    oudVracht.forEach((g, i) => {
      speel(g, [{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(20px) scale(0.7)" }], { duration: 240, delay: i * 70, easing: VORM.weg, fill: "both" });
    });
    for (const x of [nieuwDoos, ...nieuwVracht, erbij]) {
      speel(x, [{ opacity: 1 }, { opacity: 0 }], { duration: 200 });
      toon(x, false);
    }

    // 2. De doos zakt even door de knieën en springt.
    lijn.na(330, () => {
      for (const g of oudVracht) {
        toon(g, false);
        for (const anim of g.getAnimations()) anim.cancel();
      }
      toon(oudDoos, false);
      v.style.opacity = "1";
      speel(v, [{ transform: "none" }, { transform: "scale(1.08, 0.86)" }, { transform: "scale(0.97, 1.05)" }], { duration: 170, easing: "ease-out" });
    });
    lijn.na(500, () => {
      v.style.transform = `translate(${dx}px, ${dy}px)`;
      speel(v, boog(0, 0, dx, dy, hoogte, 7), { duration: 600, easing: "linear" });
    });

    // 3. Landen: de doos veert, en de spullen komen eruit op het nieuwe scherm.
    lijn.na(1100, () => {
      v.style.opacity = "0";
      toon(nieuwDoos, true);
      speel(nieuwDoos, [{ transform: "scale(1.1, 0.82)" }, { transform: "scale(0.96, 1.06)", offset: 0.5 }, { transform: "none" }], { duration: 360, easing: "ease-out" });
    });
    lijn.na(1240, () => {
      const vanaf = ["translate(-40px, 26px) scale(0.3)", "translate(-8px, 30px) scale(0.3)"];
      nieuwVracht.forEach((g, i) => {
        toon(g, true);
        speel(g, [{ opacity: 0, transform: vanaf[i] ?? vanaf[0] }, { opacity: 1, transform: "none" }], { duration: 460, delay: i * 110, easing: VORM.veer });
      });
    });
    lijn.na(1560, () => {
      toon(erbij, true);
      speel(erbij, [{ opacity: 0, transform: "scale(0.2)" }, { opacity: 1, transform: "none" }], { duration: 420, easing: VORM.veer });
    });

    // 4. Aan de oude kant staat de volgende doos alweer klaar.
    lijn.na(2100, () => {
      toon(oudDoos, true);
      speel(oudDoos, [{ opacity: 0, transform: "translateY(14px) scale(0.86)" }, { opacity: 1, transform: "none" }], { duration: 480, easing: VORM.veer });
      oudVracht.forEach((g, i) => {
        toon(g, true);
        speel(g, [{ opacity: 0, transform: "translateY(-20px)" }, { opacity: 1, transform: "none" }], { duration: 420, delay: 300 + i * 120, easing: VORM.zacht });
      });
    });

    lijn.na(RONDE, ronde);
  };

  lijn.na(1100, ronde);
  return () => {
    lijn.stop();
    vlucht?.remove();
    vlucht = null;
  };
}
