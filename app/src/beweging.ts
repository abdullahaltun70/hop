// Beweging: één plek voor tempo en vorm, en voor de regel "minder beweging".
//
// Afspraken:
// - Alleen transform en opacity bewegen, zodat de opmaak niet opnieuw berekend wordt.
// - Niets wacht op een animatie. Het nieuwe scherm staat er meteen en is meteen te bedienen;
//   wat weggaat is een schim zonder knoppen.
// - Vraagt het systeem om minder beweging, dan blijft alleen rustig vervagen over.
// - In de proefstand met ?snel=1 staat alles stil, zodat schermfoto's altijd de eindstand tonen.

const minder = window.matchMedia("(prefers-reduced-motion: reduce)");
let stil = false;

/** Zet alle beweging uit (proefstand, voor vaste schermfoto's). */
export function zetStil(): void {
  stil = true;
  document.documentElement.classList.add("stil");
}

/** Helemaal geen beweging, ook geen vervagen. */
export function helemaalStil(): boolean {
  return stil;
}

/** Geen verplaatsing: het systeem vraagt om minder beweging, of alles staat stil. */
export function rustig(): boolean {
  return stil || minder.matches;
}

export const VORM = {
  /** Snel op gang, zacht aankomen. */
  zacht: "cubic-bezier(0.22, 1, 0.36, 1)",
  /** Schiet een klein beetje door, zoals een doos die neerkomt. */
  veer: "cubic-bezier(0.34, 1.56, 0.64, 1)",
  /** Vertrekken: langzaam los, dan weg. */
  weg: "cubic-bezier(0.4, 0, 1, 1)",
} as const;

/**
 * Speelt een animatie op een element. De ruststand staat al in de opmaak; de animatie loopt
 * ernaartoe en laat niets achter. Bij "minder beweging" gebeurt er niets, tenzij `ookRustig`
 * (dan hoort er alleen opacity in te zitten).
 */
export function speel(
  el: Element | null | undefined,
  beelden: Keyframe[],
  opties: KeyframeAnimationOptions = {},
  ookRustig = false,
): Animation | null {
  if (!el || stil || typeof el.animate !== "function") return null;
  if (minder.matches && !ookRustig) return null;
  return el.animate(beelden, { duration: 280, easing: VORM.zacht, fill: "backwards", ...opties });
}

/**
 * Een sprong van (x0, y0) naar (x1, y1): gelijkmatig opzij, omhoog en weer omlaag.
 * `draai` kantelt onderweg een paar graden mee.
 */
export function boog(x0: number, y0: number, x1: number, y1: number, hoogte: number, draai = 0, stappen = 14): Keyframe[] {
  const uit: Keyframe[] = [];
  for (let i = 0; i <= stappen; i++) {
    const p = i / stappen;
    const x = x0 + (x1 - x0) * p;
    const y = y0 + (y1 - y0) * p - hoogte * 4 * p * (1 - p);
    const r = draai * Math.sin(p * Math.PI * 2) * (1 - p * 0.4);
    uit.push({ transform: `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) rotate(${r.toFixed(2)}deg)`, easing: "linear" });
  }
  return uit;
}

/**
 * Laat een getal oplopen. `zet` krijgt een deel van 0 tot 1; de laatste aanroep is altijd 1.
 * Geeft een functie terug om te stoppen.
 */
export function loopOp(zet: (deel: number) => void, ms = 700): () => void {
  if (rustig()) {
    zet(1);
    return () => undefined;
  }
  const begin = performance.now();
  let id = 0;
  let gestopt = false;
  const stap = (nu: number): void => {
    if (gestopt) return;
    const p = Math.min(1, (nu - begin) / ms);
    zet(p >= 1 ? 1 : 1 - Math.pow(1 - p, 3));
    if (p < 1) id = requestAnimationFrame(stap);
  };
  zet(0);
  id = requestAnimationFrame(stap);
  return () => {
    gestopt = true;
    cancelAnimationFrame(id);
  };
}

/** Een rij klokken die je in één keer kunt stoppen, voor een animatie in stappen. */
export function tijdlijn(): { na: (ms: number, doe: () => void) => void; stop: () => void } {
  const klokken = new Set<number>();
  return {
    na(ms, doe) {
      const id = window.setTimeout(() => {
        klokken.delete(id);
        doe();
      }, ms);
      klokken.add(id);
    },
    stop() {
      for (const id of klokken) window.clearTimeout(id);
      klokken.clear();
    },
  };
}

/**
 * Voor een stuk scherm dat opnieuw wordt opgebouwd (een groep klapt open, er komt een rij bij):
 * onthoudt waar de elementen met `data-sleutel` staan. Roep na het opbouwen de teruggegeven
 * functie aan; dan schuift elk element van zijn oude plek naar de nieuwe, en wat gegroeid is
 * groeit zichtbaar mee. De opmaak staat dan al goed; alleen transform en clip-path bewegen.
 */
export function schuifMee(wortel: ParentNode, kies: string): () => void {
  if (rustig()) return () => undefined;
  const voor = new Map<string, DOMRect>();
  for (const el of wortel.querySelectorAll<HTMLElement>(kies)) {
    if (el.dataset.sleutel) voor.set(el.dataset.sleutel, el.getBoundingClientRect());
  }
  return () => {
    const werk: { el: HTMLElement; dy: number; groei: number }[] = [];
    for (const el of wortel.querySelectorAll<HTMLElement>(kies)) {
      const oud = el.dataset.sleutel ? voor.get(el.dataset.sleutel) : undefined;
      if (!oud) continue;
      const nu = el.getBoundingClientRect();
      const dy = oud.top - nu.top;
      const groei = nu.height - oud.height;
      if (Math.abs(dy) > 0.5 || groei > 0.5) werk.push({ el, dy, groei: Math.max(0, groei) });
    }
    for (const { el, dy, groei } of werk) {
      const van: Keyframe = { transform: `translateY(${dy.toFixed(1)}px)` };
      const naar: Keyframe = { transform: "none" };
      if (groei > 0.5) {
        // Ruim buiten de randen, zodat de schaduw opzij en boven blijft staan.
        van.clipPath = `inset(-40px -40px ${groei.toFixed(1)}px -40px)`;
        naar.clipPath = "inset(-40px -40px 0px -40px)";
      }
      el.animate([van, naar], { duration: 300, easing: VORM.zacht });
    }
  };
}
