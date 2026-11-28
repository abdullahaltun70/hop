// Klein hulpje om het scherm op te bouwen zonder framework.

export type Kind = Node | string | number | null | undefined | false | Kind[];

type Waarde = string | number | boolean | null | undefined | ((e: never) => void);
export type Attrs = Record<string, Waarde>;

function voegToe(ouder: Node, kind: Kind): void {
  if (kind === null || kind === undefined || kind === false) return;
  if (Array.isArray(kind)) {
    for (const k of kind) voegToe(ouder, k);
    return;
  }
  ouder.appendChild(kind instanceof Node ? kind : document.createTextNode(String(kind)));
}

/** Maakt een element. `on...` is een luisteraar, `html` zet vertrouwde opmaak (eigen svg). */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs?: Attrs | null,
  ...kinderen: Kind[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  if (attrs) {
    for (const [naam, waarde] of Object.entries(attrs)) {
      if (waarde === null || waarde === undefined || waarde === false) continue;
      if (naam.startsWith("on") && typeof waarde === "function") {
        el.addEventListener(naam.slice(2), waarde as EventListener);
      } else if (naam === "html") {
        el.innerHTML = String(waarde);
      } else if (naam === "class") {
        el.className = String(waarde);
      } else if (waarde === true) {
        el.setAttribute(naam, "");
      } else {
        el.setAttribute(naam, String(waarde));
      }
    }
  }
  voegToe(el, kinderen);
  return el;
}

/** Vervangt de inhoud van een element. */
export function vul(el: Element, ...kinderen: Kind[]): void {
  el.replaceChildren();
  voegToe(el, kinderen);
}

/** Klassen samenvoegen, lege waarden vallen weg. */
export function kl(...namen: (string | false | null | undefined)[]): string {
  return namen.filter(Boolean).join(" ");
}

let teller = 0;
/** Uniek id, voor de koppeling tussen een label en zijn veld. */
export function uid(voorvoegsel: string): string {
  teller += 1;
  return `${voorvoegsel}-${teller}`;
}

/** Zegt iets tegen de schermlezer zonder het beeld te veranderen. */
export function zegAan(tekst: string, dringend = false): void {
  const el = document.getElementById(dringend ? "omroep-nu" : "omroep");
  if (!el) return;
  el.textContent = "";
  // Een lege beurt ertussen, zodat dezelfde tekst twee keer achter elkaar ook wordt voorgelezen.
  window.setTimeout(() => {
    el.textContent = tekst;
  }, 30);
}
