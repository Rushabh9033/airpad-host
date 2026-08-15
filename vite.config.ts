import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri requires a fixed port and host so the Rust dev process can
// attach to the webview. See tauri.conf.json -> build.devUrl.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
  },
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
  },
});
