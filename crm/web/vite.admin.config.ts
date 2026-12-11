import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: "platform-admin",
  publicDir: false,
  plugins: [react()],
  build: {
    outDir: "../dist-admin",
    emptyOutDir: true,
  },
});
