import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 1420, // 与 app/src-tauri/tauri.conf.json 的 devUrl 对齐
  },
  build: {
    outDir: "dist",
  },
});
