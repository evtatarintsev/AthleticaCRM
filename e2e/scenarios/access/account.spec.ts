import type { APIRequestContext } from "@playwright/test";
import { anonymous } from "../../support/actors";
import { call, callError } from "../../support/api";
import { expect, scenario, type Owner } from "../../support/fixtures";
import { drain } from "../../support/hooks";
import { mailFor } from "../../support/mailbox";
import { snap } from "../../support/snap";

/** Новая сессия владельца [owner] с паролем [password] в текущем филиале. */
async function logIn(owner: Owner, password = owner.password): Promise<APIRequestContext> {
  const api = await anonymous();
  const { branches } = await call(api, "auth/branches", { username: owner.email, password });
  await call(api, "auth/login", {
    username: owner.email,
    password,
    branchId: branches[0]?.id ?? "",
  });
  return api;
}

/** Статус `auth/me` для сессии [api]. */
async function meStatus(api: APIRequestContext): Promise<number> {
  return (await api.get("/api/auth/me")).status();
}

scenario(
  "P02 регистрация создаёт организацию с владельцем и филиалом",
  async ({ owner, request }) => {
    const me = await call(request, "auth/me", undefined);
    expect(me.orgInfo.name).toBe("Клуб");
    expect(me.emailVerificationPending).toBe(true);
    snap("me", me);
    snap(
      "занятый логин",
      await callError(await anonymous(), "auth/sign-up", {
        companyName: "Другой клуб",
        userName: "Другой",
        login: owner.email,
        password: owner.password,
        timezone: "Europe/Moscow",
        currency: "RUB",
      }),
    );
  },
);

scenario("P03 P04 вход, обновление токена и выход", async ({ owner }) => {
  const session = await logIn(owner);
  expect(await meStatus(session)).toBe(200);
  await call(session, "auth/refresh-token", undefined);
  expect(await meStatus(session)).toBe(200);

  await call(session, "auth/logout", undefined);

  expect(await meStatus(session)).toBe(401);
  snap("refresh после выхода", await callError(session, "auth/refresh-token", undefined));
  const { currentBranch } = await call(owner.api, "auth/me", undefined);
  snap(
    "неверный пароль",
    await callError(await anonymous(), "auth/login", {
      username: owner.email,
      password: "wrong-password",
      branchId: currentBranch.id,
    }),
  );
});

scenario("P05 свои сессии: список и завершение", async ({ owner, request }) => {
  const second = await logIn(owner);
  const third = await logIn(owner);
  const { items } = await call(request, "auth/sessions", undefined);
  expect(items.length).toBe(3);
  expect(items.filter((item) => item.current).length).toBe(1);
  snap(
    "sessions",
    items.map(({ browser, os, platform, current }) => ({ browser, os, platform, current })),
  );

  const secondId = (await call(second, "auth/sessions", undefined)).items.find(
    (i) => i.current,
  )?.id;
  await call(request, "auth/sessions/terminate", { sessionId: secondId ?? "" });
  expect(await meStatus(second)).toBe(401);
  await call(request, "auth/sessions/terminate-others", undefined);
  expect(await meStatus(third)).toBe(401);
  expect(await meStatus(request)).toBe(200);
  expect((await call(request, "auth/sessions", undefined)).items.length).toBe(1);
  snap(
    "чужая сессия",
    await callError(request, "auth/sessions/terminate", {
      sessionId: "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
    }),
  );
});

scenario("P06 подтверждение email по ссылке из письма", async ({ owner, request }) => {
  await drain(request);
  const token = await mailFor(request, owner.email, /confirm-email#token=(\S+)/, 2_000);

  snap("confirm", await call(request, "auth/confirm-email", { token }));

  expect((await call(request, "auth/me", undefined)).emailVerificationPending).toBe(false);
  snap("повторное подтверждение", await call(request, "auth/confirm-email", { token }));
  snap("неверный токен", await callError(request, "auth/confirm-email", { token: "invalid" }));
});

scenario("P07 сброс пароля по письму", async ({ owner, request }) => {
  const { currentBranch } = await call(request, "auth/me", undefined);
  await call(await anonymous(), "auth/forgot-password", { email: owner.email });
  await drain(request);
  const token = await mailFor(request, owner.email, /reset-password#token=(\S+)/, 2_000);

  await call(await anonymous(), "auth/reset-password", { token, newPassword: "New-password-2" });

  snap("сессия после сброса", { status: await meStatus(request) });
  snap(
    "старый пароль",
    await callError(await anonymous(), "auth/login", {
      username: owner.email,
      password: owner.password,
      branchId: currentBranch.id,
    }),
  );
  expect(await meStatus(await logIn(owner, "New-password-2"))).toBe(200);
  snap(
    "повторный сброс",
    await callError(await anonymous(), "auth/reset-password", {
      token,
      newPassword: "New-password-3",
    }),
  );
});

scenario("P08 профиль и смена пароля", async ({ owner, request }) => {
  await call(request, "auth/me/update", { name: "Анна Владелец" });
  expect((await call(request, "auth/me", undefined)).name).toBe("Анна Владелец");
  snap(
    "неверный текущий пароль",
    await callError(request, "auth/me/change-password", {
      oldPassword: "wrong",
      newPassword: "New-password-2",
    }),
  );

  await call(request, "auth/me/change-password", {
    oldPassword: owner.password,
    newPassword: "New-password-2",
  });

  expect(await meStatus(await logIn(owner, "New-password-2"))).toBe(200);
  snap("me", await call(request, "auth/me", undefined));
});
