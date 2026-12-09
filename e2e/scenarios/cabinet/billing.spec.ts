import { call, callError } from "../../support/api";
import { cabinet, enableClientApp, phoneClient } from "../../support/cabinet";
import { scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

/**
 * Вход звонком на стенде стоит 600 ₽ (`stand/e2e.env`), порог долга — 500 ₽: первый вход звонком
 * переводит организацию за порог.
 */
scenario(
  "C13 вход оплачивает организация; долг за порогом приостанавливает вход",
  async ({ request }) => {
    await enableClientApp(request);
    const first = await phoneClient(request, "Иван");
    const second = await phoneClient(request, "Пётр");
    await call(request, "client-app-admin/invite", { clientId: first.clientId });
    await call(request, "client-app-admin/invite", { clientId: second.clientId });

    const api = await cabinet();
    const started = await call(api, "client-app/auth/request-call", { phone: `+${first.phone}` });
    await call(api, "client-app/auth/login", {
      phone: `+${first.phone}`,
      callSecret: started.callSecret,
      acceptedTermsVersion: started.termsVersion,
    });
    snap("баланс организации после звонка", await call(request, "org-balance/detail", undefined));
    snap("настройки кабинета в долгу", await call(request, "client-app-admin/settings", undefined));
    snap(
      "уведомления владельца",
      (await call(request, "notifications", {})).notifications.map((it) => ({
        title: it.title,
        body: it.body,
      })),
    );

    const blocked = await cabinet();
    const { callSecret } = await call(blocked, "client-app/auth/request-call", {
      phone: `+${second.phone}`,
    });
    snap(
      "вход второго клиента",
      await callError(blocked, "client-app/auth/login", {
        phone: `+${second.phone}`,
        callSecret,
        acceptedTermsVersion: started.termsVersion,
      }),
    );
    await call(request, "client-app-admin/set-enabled", { enabled: false });
    snap(
      "повторное включение в долгу",
      await callError(request, "client-app-admin/set-enabled", { enabled: true }),
    );
  },
);
