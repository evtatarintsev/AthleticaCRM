import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { anonymous, employee } from "../../support/actors";
import { call, callError } from "../../support/api";
import { connectedClient, enableClientApp, phoneClient } from "../../support/cabinet";
import { addToGroup, createClient, createGroup } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { drain } from "../../support/hooks";
import { smsAeroChannel, smsSent } from "../../support/providers";
import { snap } from "../../support/snap";

scenario("C01 включение кабинета и настройки", async ({ request, owner }) => {
  snap("настройки до включения", await call(request, "client-app-admin/settings", undefined));
  const { clientId } = await phoneClient(request, "Иван");
  snap(
    "приглашение при выключенном кабинете",
    await callError(request, "client-app-admin/invite", { clientId }),
  );
  const manager = await employee(owner, "Менеджер");
  snap("настройки без права", await callError(manager.api, "client-app-admin/settings", undefined));
  snap(
    "включение без права",
    await callError(manager.api, "client-app-admin/set-enabled", { enabled: true }),
  );

  snap("включение", await call(request, "client-app-admin/set-enabled", { enabled: true }));
  snap("выключение", await call(request, "client-app-admin/set-enabled", { enabled: false }));

  const dollars = await anonymous();
  await call(dollars, "auth/sign-up", {
    companyName: "Клуб в долларах",
    userName: "Владелец",
    login: `usd-${uuidv7()}@e2e.test`,
    password: "E2e-password-1",
    timezone: "Europe/Moscow",
    currency: "USD",
  });
  snap(
    "включение в долларах",
    await callError(dollars, "client-app-admin/set-enabled", { enabled: true }),
  );
});

scenario(
  "C02 приглашение клиента: уведомление по SMS, массовое приглашение, напоминание",
  async ({ request }) => {
    await enableClientApp(request);
    const silent = await phoneClient(request, "Тихий");
    snap(
      "приглашение без канала",
      await call(request, "client-app-admin/invite", { clientId: silent.clientId }),
    );

    await smsAeroChannel(request);
    const invited = await phoneClient(request, "Иван");
    snap(
      "приглашение по SMS",
      await call(request, "client-app-admin/invite", { clientId: invited.clientId }),
    );
    await drain(request);
    const sms = await smsSent(request, invited.phone);
    expect(sms).toHaveLength(1);
    snap("SMS приглашения", sms);
    snap(
      "доступ приглашённого",
      await call(request, "client-app-admin/client", { clientId: invited.clientId }),
    );
    snap(
      "напоминание сразу после приглашения",
      await callError(request, "client-app-admin/remind", {
        clientId: invited.clientId,
        phone: invited.phone,
      }),
    );

    const groupId = await createGroup(request, "Взрослые");
    const inGroup = await phoneClient(request, "Пётр");
    await phoneClient(request, "Анна");
    await addToGroup(request, inGroup.clientId, groupId);
    const noPhone = await createClient(request, "Без телефона");
    await addToGroup(request, noPhone, groupId);
    snap(
      "предпросмотр по группе",
      await call(request, "client-app-admin/invite-preview", { groupIds: [groupId] }),
    );
    snap(
      "предпросмотр всех",
      await call(request, "client-app-admin/invite-preview", { groupIds: null }),
    );
    snap(
      "массовое приглашение группы",
      await call(request, "client-app-admin/bulk-invite", { groupIds: [groupId] }),
    );
    snap(
      "повторное массовое приглашение группы",
      await call(request, "client-app-admin/bulk-invite", { groupIds: [groupId] }),
    );
    await drain(request);
    expect(await smsSent(request, inGroup.phone)).toHaveLength(1);
    snap(
      "приглашение клиента без телефона",
      await call(request, "client-app-admin/invite", { clientId: noPhone }),
    );
    snap(
      "доступ клиента без телефона",
      await call(request, "client-app-admin/client", { clientId: noPhone }),
    );
  },
);

scenario("C12 отключение доступа клиента", async ({ request }) => {
  const client = await connectedClient(request, "Иван");
  const profile = { orgId: client.orgId, clientId: client.clientId };
  snap(
    "доступ подключённого",
    await call(request, "client-app-admin/client", { clientId: client.clientId }),
  );

  await call(request, "client-app-admin/disable", {
    clientId: client.clientId,
    phone: client.phone,
  });
  snap(
    "доступ после отключения",
    await call(request, "client-app-admin/client", { clientId: client.clientId }),
  );
  snap("профили после отключения", await call(client.api, "client-app/profiles", undefined));
  snap("главная после отключения", await callError(client.api, "client-app/home", profile));
  snap(
    "повторное отключение",
    await callError(request, "client-app-admin/disable", {
      clientId: client.clientId,
      phone: client.phone,
    }),
  );

  await call(request, "client-app-admin/invite", { clientId: client.clientId });
  snap(
    "приглашения после повторного приглашения",
    await call(client.api, "client-app/invitations", undefined),
  );
});
