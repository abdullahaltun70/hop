// De hop: op Welkom vertellen de twee tekeningen het hele verhaal van de app.
//
//   1. Het oude apparaat is vol, het nieuwe is leeg: dezelfde plekken, nog zonder tegels.
//   2. De doos pakt kopieën in. Het oude scherm blijft vol: Hop wist niets.
//   3. De doos springt naar het nieuwe apparaat.
//   4. Daar vullen de lege plekken zich één voor één met dezelfde tegels op dezelfde plek.
//   5. Eindbeeld: twee gelijke, volle schermen. Na een pauze begint het rustig opnieuw.
//
// De tekening in de opmaak is het eindbeeld. Dat is ook wat je ziet bij "minder beweging" en op
// schermfoto's. Hier wordt bij het starten de beginstand gezet en het verhaal gespeeld. Alles
// beweegt met transform en opacity; niets vangt klikken af en niets houdt de keuze tegen.

import { VORM, boog, rustig, speel, tijdlijn } from "../beweging";
import { TEKENING } from "./iconen";

/** Eén ronde, van inpakken tot en met de pauze op het eindbeeld. */
const RONDE = 8400;
/** Zo lang na het uitpakken begint de volgende ronde met leegmaken van het nieuwe scherm. */
const TERUG = 7500;

type Deel = SVGElement | HTMLElement;

function zet(el: Deel | null | undefined, zichtbaar: boolean): void {
  if (el) el.style.opacity = zichtbaar ? "1" : "0";
}

/** Een vlucht van (x0, y0) naar (x1, y1) met een boog, terwijl het ding groeit of krimpt. */
function vlucht(x0: number, y0: number, x1: number, y1: number, hoogte: number, schaal0: number, schaal1: number, draai: number): Keyframe[] {
  const uit: Keyframe[] = [];
  const stappen = 12;
  for (let i = 0; i <= stappen; i++) {
    const p = i / stappen;
    const x = x0 + (x1 - x0) * p;
    const y = y0 + (y1 - y0) * p - hoogte * 4 * p * (1 - p);
    const schaal = schaal0 + (schaal1 - schaal0) * p;
    uit.push({ transform: `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) rotate(${(draai * Math.sin(p * Math.PI)).toFixed(1)}deg) scale(${schaal.toFixed(2)})` });
  }
  return uit;
}

/** Start het verhaal tussen de twee kaarten. Geeft een functie terug om te stoppen. */
export function hopDoos(keuzes: HTMLElement): () => void {
  if (rustig()) return () => undefined;
  const oud = keuzes.querySelector<SVGSVGElement>(".keuze.oud svg");
  const nieuw = keuzes.querySelector<SVGSVGElement>(".keuze.nieuw svg");
  if (!oud || !nieuw) return () => undefined;

  const oudDoos = [...oud.querySelectorAll<SVGGElement>(".t-doos-deel")];
  const nieuwDoos = [...nieuw.querySelectorAll<SVGGElement>(".t-doos-deel")];
  const vol = [...oud.querySelectorAll<SVGElement>(".t-vol")];
  const kopieen = [...oud.querySelectorAll<SVGGElement>(".t-kopie")];
  const tegels = [...nieuw.querySelectorAll<SVGGElement>(".t-tegel")];
  const leeg = [...nieuw.querySelectorAll<SVGElement>(".t-leeg")];

  const lijn = tijdlijn();
  let vliegend: HTMLElement | null = null;

  /** De beginstand: het nieuwe scherm is leeg en de doos staat nog bij het oude apparaat. */
  const begin = (zacht: boolean): void => {
    for (const t of tegels) {
      if (zacht) speel(t, [{ opacity: 1 }, { opacity: 0 }], { duration: 420, easing: "ease-out" });
      zet(t, false);
    }
    for (const l of leeg) {
      if (zacht) speel(l, [{ opacity: 0 }, { opacity: 1 }], { duration: 420, easing: "ease-out" });
      zet(l, true);
    }
    for (const d of nieuwDoos) {
      if (zacht) speel(d, [{ opacity: 1 }, { opacity: 0 }], { duration: 320, easing: "ease-out" });
      zet(d, false);
    }
  };

  const ronde = (): void => {
    if (!keuzes.isConnected) return;
    if (document.hidden || rustig()) {
      lijn.na(2000, ronde);
      return;
    }
    const T = TEKENING;

    // 1. Inpakken: van elke tegel springt een kopie in de doos. De tegel zelf blijft staan.
    const opening = { x: T.oud.doos + T.opening.x, y: T.opening.y + 22 };
    kopieen.forEach((kopie, i) => {
      const plek = T.tegel(T.tegels[i].kolom, T.tegels[i].rij);
      const dx = opening.x - (T.oud.scherm + plek.x) + (i % 3 - 1) * 9;
      const dy = opening.y - plek.y;
      const start = i * 170;
      speel(vol[i], [{ transform: "scale(1)" }, { transform: "scale(1.16)" }, { transform: "scale(1)" }], { duration: 300, delay: start, easing: "ease-out" });
      speel(kopie, vlucht(0, 0, dx, dy, 34, 1, 0.7, 24), { duration: 540, delay: start, easing: "linear", fill: "both" });
      speel(kopie, [{ opacity: 0 }, { opacity: 1, offset: 0.08 }, { opacity: 1, offset: 0.92 }, { opacity: 0 }], { duration: 540, delay: start, easing: "linear" });
    });
    // De doos veert even bij elke tegel die erin valt.
    for (let i = 0; i < kopieen.length; i++) {
      lijn.na(i * 170 + 470, () => {
        for (const d of oudDoos) speel(d, [{ transform: "none" }, { transform: "scale(1.03, 0.95)" }, { transform: "none" }], { duration: 160, easing: "ease-out" });
      });
    }

    // 2. De doos zakt door de knieën en springt. Een kopie van de doos maakt de sprong, in een laag
    //    boven de twee kaarten; pas nu wordt er gemeten, daarna beweegt alles met transform.
    lijn.na(1560, () => {
      for (const k of kopieen) for (const anim of k.getAnimations()) anim.cancel();
      const a = oud.getBoundingClientRect();
      const b = nieuw.getBoundingClientRect();
      const k = keuzes.getBoundingClientRect();
      const s = a.width / 240;
      if (s <= 0) return;
      const dx = b.left - a.left + (T.nieuw.doos - T.oud.doos) * s;
      const dy = b.top - a.top;
      const hoogte = Math.max(54, Math.min(120, Math.abs(dx) * 0.42));

      if (!vliegend) {
        vliegend = document.createElement("div");
        vliegend.className = "hop-vlucht";
        vliegend.setAttribute("aria-hidden", "true");
        const kopie = oud.cloneNode(false) as SVGSVGElement;
        for (const deel of oudDoos) {
          const d = deel.cloneNode(true) as SVGGElement;
          d.removeAttribute("style");
          kopie.appendChild(d);
        }
        vliegend.appendChild(kopie);
        keuzes.appendChild(vliegend);
      }
      const v = vliegend;
      v.style.left = `${a.left - k.left}px`;
      v.style.top = `${a.top - k.top}px`;
      v.style.width = `${a.width}px`;
      v.style.height = `${a.height}px`;
      v.style.transformOrigin = `${(T.oud.doos + T.voet.x) * s}px ${T.voet.y * s}px`;
      v.style.transform = "";

      for (const d of oudDoos) zet(d, false);
      v.style.opacity = "1";
      speel(v, [{ transform: "none" }, { transform: "scale(1.08, 0.86)" }, { transform: "scale(0.97, 1.05)" }], { duration: 170, easing: "ease-out" });
      lijn.na(170, () => {
        v.style.transform = `translate(${dx}px, ${dy}px)`;
        speel(v, boog(0, 0, dx, dy, hoogte, 7), { duration: 620, easing: "linear" });
      });
      // Landen: de doos staat nu bij het nieuwe apparaat en veert na.
      lijn.na(790, () => {
        v.style.opacity = "0";
        for (const d of nieuwDoos) {
          zet(d, true);
          speel(d, [{ transform: "scale(1.1, 0.82)" }, { transform: "scale(0.96, 1.06)", offset: 0.5 }, { transform: "none" }], { duration: 360, easing: "ease-out" });
        }
      });
    });

    // 3. Uitpakken: de lege plekken vullen zich één voor één, met dezelfde tegel op dezelfde plek.
    const uit = { x: T.nieuw.doos + T.opening.x, y: T.opening.y + 20 };
    tegels.forEach((tegel, i) => {
      const plek = T.tegel(T.tegels[i].kolom, T.tegels[i].rij);
      const dx = uit.x - (T.nieuw.scherm + plek.x);
      const dy = uit.y - plek.y;
      const start = 2560 + i * 250;
      lijn.na(start, () => {
        zet(tegel, true);
        speel(tegel, vlucht(dx, dy, 0, 0, 30, 0.6, 1, -20), { duration: 440, easing: "linear" });
        speel(tegel, [{ opacity: 0 }, { opacity: 1 }], { duration: 110, easing: "linear" });
        // De plop bij het neerkomen.
        speel(tegel.firstElementChild, [{ transform: "scale(1.26)" }, { transform: "scale(0.92)", offset: 0.55 }, { transform: "none" }], { duration: 320, delay: 440, easing: "ease-out" });
      });
      lijn.na(start + 430, () => zet(leeg[i], false));
    });

    // 4. Eindbeeld: twee gelijke, volle schermen. Bij het oude apparaat staat weer een doos klaar.
    lijn.na(4700, () => {
      for (const d of oudDoos) {
        zet(d, true);
        speel(d, [{ opacity: 0, transform: "translateY(12px) scale(0.86)" }, { opacity: 1, transform: "none" }], { duration: 480, easing: VORM.veer });
      }
    });

    // 5. Na de pauze rustig terug naar het begin, en opnieuw.
    lijn.na(TERUG, () => begin(true));
    lijn.na(RONDE, ronde);
  };

  begin(false);
  lijn.na(1000, ronde);
  return () => {
    lijn.stop();
    vliegend?.remove();
    vliegend = null;
  };
}
