import { defineConfig } from "vite";

// Het scherm van Verhuis. De proefserver draait op een vaste poort, zodat
// Tauri en de schermfoto's hem altijd op dezelfde plek vinden.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 5310,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  preview: { port: 5310, strictPort: true },
  build: { target: "es2022", chunkSizeWarningLimit: 900 },
});
