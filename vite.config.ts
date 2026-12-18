import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Everything is bundled locally: no CDN, no remote assets.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "es2022", chunkSizeWarningLimit: 4000 },
  worker: { format: "es" },
});
