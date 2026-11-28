// Een wachtwoordveld met een knop om te tonen wat je typt.

import { h, uid } from "../ui";
import { t } from "../taal";
import { svg } from "./iconen";

export interface Wachtwoordveld {
  el: HTMLElement;
  invoer: HTMLInputElement;
}

export function wachtwoordveld(label: string, focus: string, hulp: string | null, autocomplete: "new-password" | "current-password"): Wachtwoordveld {
  const id = uid("ww");
  const invoer = h("input", {
    class: "invoer",
    id,
    type: "password",
    autocomplete,
    spellcheck: "false",
    autocapitalize: "off",
    "data-focus": focus,
  });
  const oog = h("button", {
    class: "knop oogknop",
    type: "button",
    "aria-label": t("toon_wachtwoord"),
    "aria-pressed": "false",
    "data-focus": `${focus}:oog`,
    html: svg.oog,
    onclick: () => {
      const toon = invoer.type === "password";
      invoer.type = toon ? "text" : "password";
      oog.innerHTML = toon ? svg.oog_dicht : svg.oog;
      oog.setAttribute("aria-pressed", toon ? "true" : "false");
      oog.setAttribute("aria-label", t(toon ? "verberg_wachtwoord" : "toon_wachtwoord"));
    },
  });
  const el = h(
    "div",
    { class: "veld" },
    h("label", { for: id }, label),
    h("div", { class: "invoer-rij" }, invoer, oog),
    hulp ? h("span", { class: "hulp" }, hulp) : null,
  );
  return { el, invoer };
}
