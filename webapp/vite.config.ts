import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 1420, // 与 app/src-tauri/tauri.conf.json 的 devUrl 对齐
    // 开发时前端在 1420，控制面在 8420 —— 把接口代理过去，
    // 这样前端不用知道控制面在哪。
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8420",
        changeOrigin: true,
      },
    },
  },
  build: {
    outDir: "dist",
  },
});
