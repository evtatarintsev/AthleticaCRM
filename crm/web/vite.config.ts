/// <reference types="vitest/config" />
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

/**
 * Веб-фронтенд отдаётся с корня хоста CRM (`app.<домен>`).
 * В dev-режиме /api проксируется через dev-nginx (`https://app.athletica.crm`), который делит API
 * между Ktor и Rust; другой адрес задаётся переменной окружения API_PROXY (например, http://localhost:8080).
 */
const BASE_PATH = "";

export default defineConfig({
  base: "/",
  define: { __BASE_PATH__: JSON.stringify(BASE_PATH) },
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  server: {
    port: 5173,
    host: true,
    allowedHosts: ["app.athletica.crm"],
    proxy: {
      // через dev-nginx: он делит /api между Ktor и Rust (dev/nginx/dev.conf); сертификат самоподписанный
      "/api": {
        target: process.env["API_PROXY"] ?? "https://app.athletica.crm",
        changeOrigin: true,
        secure: false,
      },
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test-setup.ts"],
  },
});
