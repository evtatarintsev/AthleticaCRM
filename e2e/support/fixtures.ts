import { randomUUID } from "node:crypto";
import { test as base, type APIRequestContext, type Page } from "@playwright/test";
import { call } from "./api";
import { t } from "./i18n";

/** Владелец организации, зарегистрированной для одного сценария. */
export interface Owner {
  /** Логин и адрес почты владельца, уникальный на сценарий. */
  readonly email: string;
  /** Пароль владельца. */
  readonly password: string;
  /** Имя владельца. */
  readonly name: string;
  /** Название организации. */
  readonly companyName: string;
  /** Клиент API с сессией владельца: для подготовки данных сценария. */
  readonly api: APIRequestContext;
}

/** Пароль владельцев тестовых организаций. */
export const OWNER_PASSWORD = "E2e-password-1";

/** Уникальный адрес почты на домене стенда с префиксом [prefix]. */
export function uniqueEmail(prefix: string): string {
  return `${prefix}-${randomUUID()}@e2e.test`;
}

/**
 * Тест со своей организацией: фикстура `owner` регистрирует её через API, а сессия владельца
 * действует и в `request`, и в браузерном `context` — сценарий начинается в кабинете.
 */
export const test = base.extend<{ owner: Owner }>({
  owner: async ({ request, context }, use) => {
    const id = randomUUID().slice(0, 8);
    const owner = await signUp(request, `Владелец ${id}`, `Клуб ${id}`);
    await context.addCookies((await request.storageState()).cookies);
    await use(owner);
  },
});

/**
 * Тест API-сценария (`scenarios/`): та же организация на тест, что у [test], но без браузера.
 * Организация регистрируется всегда, даже если тест не берёт `owner`: `request` — сессия владельца.
 * Имена владельца и организации постоянны, чтобы попадать в снимки без нормализации.
 */
export const scenario = base.extend<{ owner: Owner }>({
  owner: [
    async ({ request }, use) => {
      await use(await signUp(request, "Владелец", "Клуб"));
    },
    { auto: true },
  ],
});

/** Регистрирует организацию [companyName] с владельцем [name]; сессия владельца остаётся в [request]. */
export async function signUp(
  request: APIRequestContext,
  name: string,
  companyName: string,
): Promise<Owner> {
  const owner: Owner = {
    email: uniqueEmail("owner"),
    password: OWNER_PASSWORD,
    name,
    companyName,
    api: request,
  };
  await call(request, "auth/sign-up", {
    companyName,
    userName: name,
    login: owner.email,
    password: owner.password,
    timezone: "Europe/Moscow",
    currency: "RUB",
  });
  return owner;
}

/** Вход по логину [email] и паролю [password] на открытой странице входа. */
export async function logIn(page: Page, email: string, password: string): Promise<void> {
  await page.getByLabel(t["auth.email"]).fill(email);
  await page.getByLabel(t["auth.password"], { exact: true }).fill(password);
  await page.getByRole("button", { name: t["auth.actionLogin"] }).click();
}

export { expect } from "@playwright/test";
