/// <reference types="vitest/config" />
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

/**
 * Кабинет клиента отдаётся с корня хоста `clients.<домен>`.
 * В dev-режиме /api проксируется через dev-nginx (`https://clients.athletica.crm`), который отправляет API
 * на сервер (`mise run server`, порт 8081); другой адрес задаётся переменной окружения API_PROXY (например, http://localhost:8081).
 */
export default defineConfig({
  base: "/",
  plugins: [react()],
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  server: {
    port: 5174,
    host: true,
    allowedHosts: ["clients.athletica.crm"],
    proxy: {
      // через dev-nginx: он отправляет /api на сервер (dev/nginx/dev.conf); сертификат самоподписанный
      "/api": {
        target: process.env["API_PROXY"] ?? "https://clients.athletica.crm",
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
