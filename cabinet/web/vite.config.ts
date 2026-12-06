/// <reference types="vitest/config" />
import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

/**
 * Кабинет клиента отдаётся с корня хоста `clients.<домен>`.
 * В dev-режиме /api проксируется через dev-nginx (`https://clients.athletica.crm`), который делит API
 * между Ktor и Rust; другой адрес задаётся переменной окружения API_PROXY (например, http://localhost:8080).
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
      // через dev-nginx: он делит /api между Ktor и Rust (dev/nginx/dev.conf); сертификат самоподписанный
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
