// De proefserver voor de schermfoto's en de films, op een eigen poort (HOP_POORT, standaard 5330).
// Staat node_modules als koppeling buiten deze map, dan mag Vite daar toch uit lezen.
// Gebruik: ./node_modules/.bin/vite --config gereedschap/vite.proef.mjs
import { defineConfig, mergeConfig } from "vite";
import basis from "../vite.config.ts";

export default mergeConfig(
  basis,
  defineConfig({
    server: { port: Number(process.env.HOP_POORT ?? 5330), strictPort: true, fs: { strict: false } },
  }),
);
