// Codes: de zes cijfers (tonen en typen) en de internetcode met QR.

import { h } from "../ui";
import { t } from "../taal";
import { icoon } from "./iconen";
import { VORM, speel } from "../beweging";

/** De zes cijfers groot in beeld, in twee groepjes van drie. */
export function cijfertoon(code: string, vers = false): HTMLElement {
  const cijfers = code.replace(/\D/g, "").padEnd(6, " ").slice(0, 6).split("");
  const gesproken = cijfers.join(" ");
  return h(
    "div",
    { class: `cijfercode toon${vers ? " vers" : ""}`, role: "img", "aria-label": t("ontvang_code_label", { code: gesproken }) },
    cijfers.map((c, i) => [i === 3 ? h("span", { class: "gat" }) : null, h("span", { class: "vak kiesbaar", "aria-hidden": "true", style: `--n:${i}` }, c.trim())]),
  );
}

export interface Cijferinvoer {
  el: HTMLElement;
  waarde: () => string;
  focus: () => void;
}

/** Zes vakjes om de code in te typen. Plakken en terugtikken werken zoals je verwacht. */
export function cijferinvoer(opties: { begin?: string; fout?: boolean; bijWijziging?: (code: string) => void; bijEnter?: () => void }): Cijferinvoer {
  const vakken: HTMLInputElement[] = [];
  const waarde = (): string => vakken.map((v) => v.value).join("");
  const meld = (): void => opties.bijWijziging?.(waarde());

  const verdeel = (vanaf: number, cijfers: string): void => {
    let i = vanaf;
    for (const c of cijfers) {
      if (i >= vakken.length) break;
      vakken[i].value = c;
      // Een tikje terug bij elk cijfer dat erin valt.
      speel(vakken[i], [{ transform: "translateY(3px) scale(0.94)" }, { transform: "none" }], { duration: 240, easing: VORM.veer, delay: (i - vanaf) * 30 });
      i += 1;
    }
    vakken[Math.min(i, vakken.length - 1)].focus();
    meld();
  };

  for (let i = 0; i < 6; i++) {
    const vak = h("input", {
      class: "vak",
      type: "text",
      inputmode: "numeric",
      pattern: "[0-9]*",
      maxlength: "6",
      autocomplete: "off",
      spellcheck: "false",
      "aria-label": t("code_veld", { n: i + 1 }),
      "data-focus": `cijfer:${i}`,
      value: opties.begin?.[i] ?? "",
    });
    vak.addEventListener("input", () => {
      const cijfers = vak.value.replace(/\D/g, "");
      vak.value = "";
      if (!cijfers) {
        meld();
        return;
      }
      // Eén cijfer vult dit vak; meer cijfers (plakken, automatisch invullen) lopen door.
      verdeel(i, cijfers);
    });
    vak.addEventListener("keydown", (e) => {
      if (e.key === "Backspace" && !vak.value && i > 0) {
        vakken[i - 1].value = "";
        vakken[i - 1].focus();
        meld();
        e.preventDefault();
      } else if (e.key === "ArrowLeft" && i > 0) {
        vakken[i - 1].focus();
        e.preventDefault();
      } else if (e.key === "ArrowRight" && i < 5) {
        vakken[i + 1].focus();
        e.preventDefault();
      } else if (e.key === "Enter") {
        opties.bijEnter?.();
      }
    });
    vak.addEventListener("paste", (e) => {
      const tekst = e.clipboardData?.getData("text") ?? "";
      const cijfers = tekst.replace(/\D/g, "");
      if (cijfers) {
        e.preventDefault();
        for (const v of vakken) v.value = "";
        verdeel(0, cijfers.slice(0, 6));
      }
    });
    vak.addEventListener("focus", () => vak.select());
    vakken.push(vak);
  }

  const el = h(
    "div",
    { class: `cijfercode${opties.fout ? " fout" : ""}`, role: "group", "aria-label": t("code_groep") },
    vakken.map((v, i) => [i === 3 ? h("span", { class: "gat" }) : null, v]),
  );
  return {
    el,
    waarde,
    focus: () => (vakken.find((v) => !v.value) ?? vakken[5]).focus(),
  };
}

/** Zet een internetcode in de vorm XXXXX-XXXXX-XXXXX-XXXXX. */
export function vormInternetcode(ruw: string): string {
  // Crockford-base32 kent geen O, I of L: wie die typt bedoelt 0 of 1.
  const schoon = ruw
    .toUpperCase()
    .replace(/[^A-Z0-9]/g, "")
    .replace(/O/g, "0")
    .replace(/[IL]/g, "1")
    .slice(0, 20);
  return schoon.match(/.{1,5}/g)?.join("-") ?? "";
}

/** De internetcode met QR, zoals het oude apparaat hem toont. */
export function internetcodeToon(code: string, qrSvg: string | null): HTMLElement {
  const knop = h(
    "button",
    {
      class: "knop klein",
      type: "button",
      "data-focus": "kopieer",
      onclick: () => {
        void navigator.clipboard?.writeText(code).then(
          () => {
            label.textContent = t("gekopieerd");
            window.setTimeout(() => (label.textContent = t("kopieer_code")), 1800);
          },
          () => undefined,
        );
      },
    },
    icoon("kopie"),
  );
  const label = h("span", null, t("kopieer_code"));
  knop.appendChild(label);
  const groepen = code.split("-");
  return h(
    "div",
    { class: "internetcode" },
    qrSvg ? h("div", { class: "qr", role: "img", "aria-label": t("internetcode_qr_alt"), html: qrSvg }) : null,
    h(
      "div",
      { class: "internetcode-tekst" },
      h("h2", null, t("internetcode_kop")),
      h(
        "div",
        { class: "lettercode kiesbaar", "aria-label": code.split("").join(" ") },
        groepen.map((g) => h("span", { "aria-hidden": "true" }, g)),
      ),
      h("p", null, t("internetcode_uitleg")),
      qrSvg ? h("p", { class: "zacht klein-tekst" }, t("internetcode_qr")) : null,
      knop,
    ),
  );
}
