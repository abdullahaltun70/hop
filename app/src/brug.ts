// De echte brug naar de kern: Tauri-opdrachten en seintjes (SPEC 6).

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Brug } from "./model";

export function maakTauriBrug(): Brug {
  return {
    roep: ((opdracht: string, invoer?: Record<string, unknown>) => invoke(opdracht, invoer ?? {})) as Brug["roep"],
    luister: (seintje, bij) => {
      let weg = false;
      let stop: (() => void) | null = null;
      void listen(seintje, (e) => bij(e.payload as never)).then((s) => {
        if (weg) s();
        else stop = s;
      });
      return () => {
        weg = true;
        stop?.();
      };
    },
  };
}
