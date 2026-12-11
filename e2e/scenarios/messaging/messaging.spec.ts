import { z } from "zod";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { phoneClient } from "../../support/cabinet";
import { createClient, createGroup } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { drain } from "../../support/hooks";
import {
  smsAeroChannel,
  smsSent,
  stubTelegramInbound,
  telegramSent,
  telegramToken,
} from "../../support/providers";
import { snap } from "../../support/snap";

scenario("N01 подключение каналов Telegram и SMS Aero", async ({ request }) => {
  const token = telegramToken();
  await call(request, "channels/create", {
    id: uuidv7(),
    name: "Бот",
    config: { type: "telegram_bot", botToken: ` ${token} ` },
  });
  await smsAeroChannel(request);
  snap("каналы", await call(request, "channels/list", undefined));

  snap(
    "бот уже подключён",
    await callError(request, "channels/create", {
      id: uuidv7(),
      name: "Бот второй",
      config: { type: "telegram_bot", botToken: token },
    }),
  );
  snap(
    "токен с косой чертой",
    await callError(request, "channels/create", {
      id: uuidv7(),
      name: "Бот",
      config: { type: "telegram_bot", botToken: "1/2" },
    }),
  );
  snap(
    "неизвестная подпись SMS Aero",
    await callError(request, "channels/create", {
      id: uuidv7(),
      name: "SMS",
      config: { type: "sms_aero_sms", email: "sms@e2e.test", apiKey: "e2e", sign: "NOPE" },
    }),
  );
  snap(
    "пустые поля SMS Aero",
    await callError(request, "channels/create", {
      id: uuidv7(),
      name: "SMS",
      config: { type: "sms_aero_sms", email: " ", apiKey: "e2e", sign: "E2E" },
    }),
  );
});

scenario("N02 изменение, выключение и удаление канала", async ({ request }) => {
  const id = await smsAeroChannel(request);
  await call(request, "channels/update", {
    id,
    name: "SMS клуба",
    config: { type: "sms_aero_sms", email: "club@e2e.test", apiKey: null, sign: "E2E" },
  });
  await call(request, "channels/set-enabled", { id, enabled: false });
  snap("после правки и выключения", await call(request, "channels/list", undefined));

  const stranger = await otherOrganization();
  snap(
    "правка канала другой организации",
    await callError(stranger.api, "channels/update", {
      id,
      name: "Чужой",
      config: { type: "sms_aero_sms", email: "x@e2e.test", apiKey: null, sign: "E2E" },
    }),
  );
  snap(
    "включение канала другой организации",
    await callError(stranger.api, "channels/set-enabled", { id, enabled: true }),
  );
  // удаление идемпотентно: чужой канал не находится, ответ 200, канал остаётся (снимок ниже)
  await call(stranger.api, "channels/delete", { id });
  snap("после попыток другой организации", await call(request, "channels/list", undefined));

  await call(request, "channels/delete", { id });
  snap("после удаления", await call(request, "channels/list", undefined));
});

scenario("N03 сообщение клиенту по SMS доходит до провайдера после drain", async ({ request }) => {
  const channelId = await smsAeroChannel(request);
  const client = await phoneClient(request, "Иван");
  const conversation = await call(request, "messaging/send", {
    clientId: client.clientId,
    channelIntegrationId: channelId,
    body: "Занятие переносится на 19:00",
  });
  snap("переписка после отправки", conversation);
  await drain(request);
  snap("SMS у провайдера", await smsSent(request, client.phone));
  snap("переписка после доставки", await call(request, "messaging/conversation", client));

  await call(request, "channels/set-enabled", { id: channelId, enabled: false });
  snap(
    "отправка в выключенный канал",
    await callError(request, "messaging/send", {
      clientId: client.clientId,
      channelIntegrationId: channelId,
      body: "Ещё",
    }),
  );
  const silent = await createClient(request, "Без телефона");
  await call(request, "channels/set-enabled", { id: channelId, enabled: true });
  snap(
    "отправка клиенту без номера",
    await callError(request, "messaging/send", {
      clientId: silent,
      channelIntegrationId: channelId,
      body: "Ещё",
    }),
  );
});

scenario(
  "N04-N06 входящее в Telegram: триаж, привязка к клиенту, переписка, прочтение",
  async ({ request }) => {
    scenario.setTimeout(90_000);
    const token = telegramToken();
    // у каждого теста свой бот, поэтому номер чата может быть постоянным и попадать в снимок
    const chatId = 5550001;
    await stubTelegramInbound(request, token, {
      chatId,
      firstName: "Мария",
      text: "Здравствуйте, можно записаться?",
    });
    const integrationId = uuidv7();
    await call(request, "channels/create", {
      id: integrationId,
      name: "Бот",
      config: { type: "telegram_bot", botToken: token },
    });

    await expect
      .poll(async () => (await call(request, "messaging/inbox/counter", undefined)).count, {
        timeout: 60_000,
      })
      .toBeGreaterThan(0);
    snap("входящие с незнакомым чатом", await call(request, "messaging/inbox/list", {}));
    snap("счётчик", await call(request, "messaging/inbox/counter", undefined));
    const address = String(chatId);
    snap(
      "переписка незнакомого чата",
      await call(request, "messaging/triage/chat", { integrationId, address }),
    );

    const clientId = await createClient(request, "Мария");
    const stranger = await otherOrganization();
    const foreignClient = await createClient(stranger.api, "Чужая");
    snap(
      "привязка к клиенту другой организации",
      await callError(request, "messaging/triage/assign", {
        integrationId,
        address,
        clientId: foreignClient,
      }),
    );
    await call(request, "messaging/triage/assign", { integrationId, address, clientId });
    snap("входящие после привязки", await call(request, "messaging/inbox/list", {}));
    const conversation = await call(request, "messaging/conversation", { clientId });
    snap("переписка клиента", conversation);
    snap("каналы клиента", await call(request, "messaging/channels", { clientId }));
    snap(
      "каналы клиента другой организации — пусто",
      await call(stranger.api, "messaging/channels", { clientId }),
    );
    snap(
      "переписка клиента другой организации — пусто",
      await call(stranger.api, "messaging/conversation", { clientId }),
    );

    await call(request, "messaging/send", {
      clientId,
      channelIntegrationId: integrationId,
      body: "Да, ждём вас в среду",
    });
    await drain(request);
    expect(
      (await telegramSent(request, token)).filter((it) => it.text === "Да, ждём вас в среду"),
    ).toEqual([{ chat_id: String(chatId), text: "Да, ждём вас в среду" }]);

    const last = conversation.messages.at(-1)?.createdAt ?? "";
    await call(request, "messaging/conversation/read", { clientId, upTo: last });
    snap("счётчик после прочтения", await call(request, "messaging/inbox/counter", undefined));
    snap(
      "прочтение с неверной меткой",
      await callError(request, "messaging/conversation/read", { clientId, upTo: "вчера" }),
    );
  },
);

scenario("N08 канал с кавычкой в имени и журнал аудита", async ({ request }) => {
  // SMSC не проверяется у провайдера; кавычка в имени раньше ломала JSON записи журнала (INVALID_VALUE)
  const name = 'SMS "Динамо", "kind":"x';
  const id = uuidv7();
  await call(request, "channels/create", {
    id,
    name,
    config: { type: "smsc_sms", login: "club", password: "smsc-secret-password" },
  });
  await call(request, "channels/update", {
    id,
    name: `${name} 2`,
    config: { type: "smsc_sms", login: "club", password: null },
  });

  const log = await call(request, "audit/log", { entityType: "channel_integration" });
  const records = log.items.filter((it) => it.entityId === id);
  expect(records.map((it) => z.unknown().parse(JSON.parse(it.data ?? "null")))).toEqual([
    { name: `${name} 2`, kind: "SmscSms" },
    { name, kind: "SmscSms", enabled: true },
  ]);
  expect(JSON.stringify(records)).not.toContain("smsc-secret-password");
  snap(
    "журнал канала",
    records.map(({ username, actionType, description, entityType, subject }) => ({
      username,
      actionType,
      description,
      entityType,
      subject,
    })),
  );
});

scenario("N07 уведомления сотрудника", async ({ request, owner }) => {
  const coach = await employee(owner, "Тренер");
  const groupId = await createGroup(request, "Взрослые");
  await call(request, "groups/set-schedule", {
    groupId,
    effectiveFrom: "2030-01-07",
    slots: [],
  });
  await call(request, "groups/set-schedule", {
    groupId,
    effectiveFrom: "2030-02-04",
    slots: [],
  });
  const { notifications } = await call(coach.api, "notifications", {});
  snap("уведомления тренера", notifications);
  snap("уведомления автора", await call(request, "notifications", {}));
  const [selected] = notifications;
  expect(selected).toBeDefined();
  const id = selected?.id ?? "";
  expect((await call(coach.api, "notifications", { id })).notifications).toEqual([selected]);
  expect((await call(owner.api, "notifications", { id })).notifications).toEqual([]);

  await call(owner.api, "notifications/mark-as-read", {
    ids: notifications.map((it) => it.id),
  });
  snap(
    "непрочитанные после чужой отметки",
    await call(coach.api, "notifications", { isRead: false }),
  );
  await call(coach.api, "notifications/mark-as-read", { ids: [id] });
  snap("непрочитанные", await call(coach.api, "notifications", { isRead: false }));
  await call(coach.api, "notifications/mark-all-read", undefined);
  snap(
    "непрочитанные после «прочитать все»",
    await call(coach.api, "notifications", { isRead: false }),
  );
});
