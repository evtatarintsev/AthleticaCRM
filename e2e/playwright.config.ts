import { defineConfig, devices } from "@playwright/test";

/** Файлы сценариев, меняющих время стенда: идут отдельным последовательным проектом `time`. */
const TIME_SCENARIOS = "**/*.time.spec.ts";

/**
 * Сценарии кабинета клиента: идут отдельным последовательным проектом `cabinet`, потому что вход в кабинет
 * ограничен nginx по IP (`deploy/nginx/prod.conf.template`), а у раннера один IP на все проекты.
 */
const CABINET_SCENARIOS = "cabinet/**/*.spec.ts";

/**
 * Прогон на стенде e2e (`e2e/stand`): CRM доступна раннеру по `app.e2e.test`. Проекты: `ui` — браузерный
 * смоук `tests/`, `scenarios` — API-сценарии `scenarios/`, `cabinet` — сценарии кабинета клиента и `time` —
 * сценарии со временем (оба `--workers 1`, отдельными запусками).
 */
export default defineConfig({
  globalSetup: "./support/globalSetup.ts",
  fullyParallel: true,
  forbidOnly: true,
  retries: 0,
  // снимки пишутся только явным `--update-snapshots`; недостающий снимок — падение
  updateSnapshots: "none",
  // снимки сценариев лежат рядом со спекой и не зависят от проекта и платформы
  snapshotPathTemplate:
    "{testDir}/{testFileDir}/__snapshots__/{testFileName}/{testName}/{arg}{ext}",
  reporter: [
    ["list"],
    ["html", { open: "never", outputFolder: process.env["E2E_REPORT_DIR"] ?? "playwright-report" }],
  ],
  use: {
    baseURL: "https://app.e2e.test",
    ignoreHTTPSErrors: true,
    locale: "ru-RU",
    extraHTTPHeaders: { "Accept-Language": "ru" },
    timezoneId: "Europe/Moscow",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
    video: "retain-on-failure",
  },
  projects: [
    {
      name: "scenarios",
      testDir: "scenarios",
      testIgnore: [TIME_SCENARIOS, CABINET_SCENARIOS],
    },
    {
      name: "cabinet",
      testDir: "scenarios",
      testMatch: CABINET_SCENARIOS,
      fullyParallel: false,
      // запросы входа ждут окна лимита nginx (support/api.ts), а C09 — минуту до второго кода номеру
      timeout: 180_000,
    },
    {
      name: "time",
      testDir: "scenarios",
      testMatch: TIME_SCENARIOS,
      fullyParallel: false,
    },
    {
      name: "admin",
      testDir: "admin",
      timeout: 120_000,
      use: {
        ...devices["Desktop Chrome"],
        actionTimeout: 10_000,
        trace: "off",
        screenshot: "off",
        video: "off",
        launchOptions: { args: ["--ignore-certificate-errors"] },
      },
    },
    {
      name: "ui",
      testDir: "tests",
      use: {
        ...devices["Desktop Chrome"],
        // Сертификат стенда самоподписанный: без флага Chromium засыпает лог ошибками рукопожатия.
        launchOptions: { args: ["--ignore-certificate-errors"] },
      },
    },
  ],
});
