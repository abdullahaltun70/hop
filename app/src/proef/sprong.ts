// Alleen in de proefstand: spring met ?scherm=... meteen naar een scherm, zonder door het
// hele verloop te klikken. Handig om één scherm te beoordelen.

import { ga } from "../kader";
import { gekozenIds, neemOnderdelen, staat } from "../staat";

export async function springNaar(scherm: string): Promise<boolean> {
  const roep = staat.brug.roep;
  if (scherm === "klaar" || scherm === "watkomt") {
    staat.rol = "nieuw";
    staat.sessie = "proef-sessie";
    staat.apparaat = await roep("apparaat");
    const uit = await roep("ontvangst", { sessie: staat.sessie });
    staat.ontvangst = uit;
    staat.doelOs = staat.apparaat.os;
    neemOnderdelen(uit.onderdelen);
    staat.openApps = await roep("draaiende_apps", { namen: uit.sluit_eerst });
    if (scherm === "klaar") {
      staat.verslag = await roep("neerzetten", { sessie: staat.sessie, keuze: gekozenIds() });
      ga("klaar");
    } else {
      ga("watkomt");
    }
    return true;
  }
  return false;
}
