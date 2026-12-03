import { defineConfig } from "@playwright/test";
import base from "../playwright.config";

/** Подготовка прогона фаззера (`prepare.spec.ts`): тот же стенд и ожидание его готовности, что у смоук-набора. */
export default defineConfig({
  testDir: ".",
  testMatch: "prepare.spec.ts",
  globalSetup: "../support/globalSetup.ts",
  forbidOnly: true,
  retries: 0,
  reporter: "list",
  use: { baseURL: base.use?.baseURL, ignoreHTTPSErrors: true },
});
