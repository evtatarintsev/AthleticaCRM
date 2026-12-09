import type { APIRequestContext } from "@playwright/test";
import { call, callError } from "../../support/api";
import {
  cabinet,
  connectedClient,
  enableClientApp,
  phoneClient,
  requestCode,
  sentCodes,
} from "../../support/cabinet";
import { expect, scenario } from "../../support/fixtures";
import { PROVIDER, providerCalls } from "../../support/providers";
import { snap } from "../../support/snap";

/** Приглашённый клиент организации сотрудника [request] с включённым кабинетом: его номер. */
async function invitedPhone(request: APIRequestContext): Promise<string> {
  await enableClientApp(request);
  const { clientId, phone } = await phoneClient(request, "Иван");
  await call(request, "client-app-admin/invite", { clientId });
  return phone;
}

scenario(
  "C03 вход по коду из Telegram; неверный код и исчерпанные попытки",
  async ({ request }) => {
    const phone = await invitedPhone(request);
    const api = await cabinet();
    const { code, termsVersion } = await requestCode(api, phone);
    // ожидание окна лимита nginx сдвигает момент запроса, поэтому секунды проверяются диапазоном
    const { retryAfterSeconds, ...again } = await call(api, "client-app/auth/request-code", {
      phone: `+${phone}`,
    });
    snap("повторный запрос кода сразу", again);
    expect(retryAfterSeconds).toBeGreaterThan(0);
    expect(retryAfterSeconds).toBeLessThanOrEqual(60);
    const wrong = code === "000000" ? "111111" : "000000";
    snap(
      "неверный код",
      await callError(api, "client-app/auth/login", {
        phone: `+${phone}`,
        code: wrong,
        acceptedTermsVersion: termsVersion,
      }),
    );
    await call(api, "client-app/auth/login", {
      phone: `+${phone}`,
      code,
      acceptedTermsVersion: termsVersion,
    });
    snap("приглашения", await call(api, "client-app/invitations", undefined));
    snap(
      "код повторно",
      await callError(api, "client-app/auth/login", {
        phone: `+${phone}`,
        code,
        acceptedTermsVersion: termsVersion,
      }),
    );
    snap("баланс организации после кода", await call(request, "org-balance/detail", undefined));

    const other = await invitedPhone(request);
    const guesser = await cabinet();
    const issued = await requestCode(guesser, other);
    const miss = issued.code === "000000" ? "111111" : "000000";
    for (let attempt = 0; attempt < 5; attempt++) {
      await callError(guesser, "client-app/auth/login", {
        phone: `+${other}`,
        code: miss,
        acceptedTermsVersion: issued.termsVersion,
      });
    }
    snap(
      "верный код после пяти неверных",
      await callError(guesser, "client-app/auth/login", {
        phone: `+${other}`,
        code: issued.code,
        acceptedTermsVersion: issued.termsVersion,
      }),
    );
    snap("номер без цифр", await callError(api, "client-app/auth/request-code", { phone: "abc" }));
    snap(
      "номер с буквой",
      await callError(api, "client-app/auth/request-code", { phone: "+796343s14676" }),
    );
    snap(
      "номер из 9 цифр",
      await callError(api, "client-app/auth/request-code", { phone: "+796343146" }),
    );
  },
);

scenario("C04 вход звонком через заглушку sms.ru и выход", async ({ request }) => {
  const phone = await invitedPhone(request);
  const api = await cabinet();
  snap(
    "вход без запуска звонка",
    await callError(api, "client-app/auth/login", { phone: `+${phone}` }),
  );
  const { callSecret, ...started } = await call(api, "client-app/auth/request-call", {
    phone: `+${phone}`,
  });
  snap("звонок запущен", started);
  expect(callSecret).toEqual(expect.any(String));
  const checks = (await providerCalls(api, `${PROVIDER.smsRu}/callcheck/add`)).filter(
    (it) => it.query.get("phone") === phone,
  );
  expect(checks).toHaveLength(1);
  // заглушка sms.ru сразу подтверждает звонок: посторонний, знающий номер, опрашивает вход без секрета (issue #420)
  const stranger = await cabinet();
  for (const secret of [null, "выдуманный"]) {
    expect(
      await callError(stranger, "client-app/auth/login", {
        phone: `+${phone}`,
        callSecret: secret,
        acceptedTermsVersion: started.termsVersion,
      }),
    ).toMatchObject({ status: 400, code: "CLIENT_APP_CODE_EXPIRED" });
  }
  await call(api, "client-app/auth/login", {
    phone: `+${phone}`,
    callSecret,
    acceptedTermsVersion: started.termsVersion,
  });
  snap("приглашения", await call(api, "client-app/invitations", undefined));
  await call(api, "client-app/auth/logout", undefined);
  snap("после выхода", await callError(api, "client-app/invitations", undefined));
  snap(
    "звонок вне России",
    await callError(api, "client-app/auth/request-call", { phone: "+12025550123" }),
  );
  snap(
    "звонок на номер с буквой",
    await callError(api, "client-app/auth/request-call", { phone: "+796343s14676" }),
  );
});

scenario("C09 сессии кабинета: обновление, мобильный вход, завершение", async ({ request }) => {
  const client = await connectedClient(request, "Иван");
  await call(client.api, "client-app/auth/refresh", undefined);
  snap("сессии после входа", await call(client.api, "client-app/sessions", undefined));

  // один номер получает код не чаще раза в минуту: второй вход — когда лимит истечёт
  const anonymousApi = await cabinet();
  const before = (await sentCodes(request, client.phone)).length;
  await expect
    .poll(
      async () =>
        (await call(anonymousApi, "client-app/auth/request-code", { phone: `+${client.phone}` }))
          .sent,
      { timeout: 90_000, intervals: [10_000] },
    )
    .toBe(true);
  await expect.poll(async () => (await sentCodes(request, client.phone)).length).toBe(before + 1);
  const tokens = await call(anonymousApi, "client-app/auth/mobile/login", {
    phone: `+${client.phone}`,
    code: (await sentCodes(request, client.phone)).at(-1) ?? "",
  });
  const mobile = await cabinet({ Authorization: `Bearer ${tokens.accessToken}` });
  const sessions = await call(mobile, "client-app/sessions", undefined);
  snap("сессии с мобильного", sessions);

  const current = sessions.sessions.find((it) => it.current)?.id ?? "";
  const web = sessions.sessions.find((it) => !it.current)?.id ?? "";
  snap(
    "завершение текущей сессии",
    await callError(mobile, "client-app/sessions/terminate", { sessionId: current }),
  );
  await call(mobile, "client-app/sessions/terminate", { sessionId: web });
  snap(
    "веб после завершения с мобильного",
    await callError(client.api, "client-app/profiles", undefined),
  );
  snap(
    "refresh завершённой веб-сессии",
    await callError(client.api, "client-app/auth/refresh", undefined),
  );

  const refresh = (refreshToken: string) =>
    call(anonymousApi, "client-app/auth/mobile/refresh", { refreshToken });
  const second = await refresh(tokens.refreshToken);
  // предыдущий токен принимается в окне параллельного обновления (ROTATION_GRACE) и не ротирует сеанс
  await refresh(tokens.refreshToken);
  const third = await refresh(second.refreshToken);
  snap(
    "refresh на две ротации назад",
    await callError(anonymousApi, "client-app/auth/mobile/refresh", {
      refreshToken: tokens.refreshToken,
    }),
  );
  snap(
    "свежий refresh после завершения сеанса",
    await callError(anonymousApi, "client-app/auth/mobile/refresh", {
      refreshToken: third.refreshToken,
    }),
  );
  snap(
    "мобильный после повтора refresh",
    await callError(mobile, "client-app/profiles", undefined),
  );
});

scenario("C10 удаление аккаунта", async ({ request }) => {
  const client = await connectedClient(request, "Иван");
  await call(client.api, "client-app/account/delete", undefined);
  snap("после удаления", await callError(client.api, "client-app/profiles", undefined));
  snap(
    "доступ после удаления",
    await call(request, "client-app-admin/client", { clientId: client.clientId }),
  );
});

scenario("C11 согласие с условиями", async ({ request }) => {
  const phone = await invitedPhone(request);
  const api = await cabinet();
  const { code, termsVersion } = await requestCode(api, phone);
  snap(
    "вход без согласия",
    await callError(api, "client-app/auth/login", { phone: `+${phone}`, code }),
  );
  snap(
    "вход со старой версией условий",
    await callError(api, "client-app/auth/login", {
      phone: `+${phone}`,
      code,
      acceptedTermsVersion: "2000-01-01",
    }),
  );
  await call(api, "client-app/auth/login", {
    phone: `+${phone}`,
    code,
    acceptedTermsVersion: termsVersion,
  });
  snap("приглашения", await call(api, "client-app/invitations", undefined));

  const policy = await call(await cabinet(), "client-app/privacy-policy", undefined);
  expect(policy.markdown.length).toBeGreaterThan(0);
});
