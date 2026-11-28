// Het moment Klaar: de doos is uitgepakt. Een handvol spullen springt uit de doos omhoog en valt
// weer neer, zoals de tegels op Welkom. Geen regen over het hele scherm; één worp, en dan is het
// scherm weer rustig.

import { rustig } from "../beweging";

const KLEUREN = ["var(--den)", "var(--band)", "#6d83d8", "var(--karton)"];

/** Laat een handvol tegels en stukjes plakband uit de doos springen. `doos` is het beeld van de doos. */
export function uitpakken(doos: Element | null, aantal = 16, wacht = 520): void {
  if (!doos || rustig()) return;
  window.setTimeout(() => {
    const r = doos.getBoundingClientRect();
    if (!r.width || !doos.isConnected) return;
    const laag = document.createElement("div");
    laag.className = "feest";
    laag.setAttribute("aria-hidden", "true");
    const x0 = r.left + r.width / 2;
    const y0 = r.top + r.height * 0.46;
    let langst = 0;

    for (let i = 0; i < aantal; i++) {
      const stuk = document.createElement("span");
      const soort = i % 5 === 2 ? "band" : i % 5 === 4 ? "rond" : "";
      stuk.className = `stuk ${soort}`.trim();
      stuk.style.background = soort === "band" ? "var(--band)" : KLEUREN[i % KLEUREN.length];
      stuk.style.left = `${x0}px`;
      stuk.style.top = `${y0}px`;

      // Een waaier naar links en rechts, met vaste afwisseling zodat het elke keer goed valt.
      const kant = (i + 0.5) / aantal - 0.5; // van -0,5 tot 0,5
      const wissel = ((i * 61) % 37) / 37; // 0 tot 1, steeds anders
      // De doos staat links in het venster: de worp gaat daarom iets meer naar rechts.
      const dx = kant * 340 + 46 + (wissel - 0.5) * 40;
      const hoogte = 70 + (1 - Math.abs(kant) * 1.4) * 60 + wissel * 34;
      const dy = 38 + wissel * 44;
      const draai = (kant < 0 ? -1 : 1) * (180 + wissel * 300);
      const duur = 950 + wissel * 380;
      const vertraging = (i % 4) * 34;
      langst = Math.max(langst, duur + vertraging);

      const beelden: Keyframe[] = [];
      const stappen = 16;
      for (let s = 0; s <= stappen; s++) {
        const p = s / stappen;
        const x = dx * p;
        const y = dy * p - hoogte * 4 * p * (1 - p);
        const schaal = p < 0.15 ? 0.3 + (p / 0.15) * 0.7 : 1;
        const zicht = p < 0.08 ? p / 0.08 : p > 0.72 ? Math.max(0, 1 - (p - 0.72) / 0.28) : 1;
        beelden.push({
          transform: `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) rotate(${(draai * p).toFixed(0)}deg) scale(${schaal.toFixed(2)})`,
          opacity: zicht,
        });
      }
      stuk.animate(beelden, { duration: duur, delay: vertraging, easing: "linear", fill: "both" });
      laag.appendChild(stuk);
    }
    document.body.appendChild(laag);
    window.setTimeout(() => laag.remove(), langst + 80);
  }, wacht);
}
