import { z } from "zod";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { anonymous, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { rub } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("R01 дисциплины и каталог видов спорта", async ({ request }) => {
  const id = uuidv7();
  await call(request, "disciplines/create", { id, name: "Плавание" });
  await call(request, "disciplines/create", { id: uuidv7(), name: "Бокс" });
  await call(request, "disciplines/update", { id, name: "Синхронное плавание" });
  snap("после правки", await call(request, "disciplines/list", undefined));

  snap(
    "дубль названия",
    await callError(request, "disciplines/create", { id: uuidv7(), name: "Бокс" }),
  );
  const stranger = await otherOrganization();
  snap(
    "правка дисциплины другой организации",
    await callError(stranger.api, "disciplines/update", { id, name: "Чужая" }),
  );

  await call(request, "disciplines/delete", { ids: [id] });
  snap("после удаления", await call(request, "disciplines/list", undefined));

  const { sports } = await call(request, "sport-catalog/list", undefined);
  expect(sports.length).toBeGreaterThan(10);
  snap("каталог видов спорта, начало", sports.slice(0, 3));
});

scenario("R02 филиалы: создание, правка, удаление", async ({ request }) => {
  const id = uuidv7();
  await call(request, "branches/create", { id, name: "Север" });
  await call(request, "branches/update", { id, name: "Северный" });
  snap("после правки", await call(request, "branches/list", undefined));

  snap(
    "дубль названия",
    await callError(request, "branches/create", { id: uuidv7(), name: "Северный" }),
  );
  const stranger = await otherOrganization();
  snap(
    "правка филиала другой организации",
    await callError(stranger.api, "branches/update", { id, name: "Чужой" }),
  );
  snap(
    "удаление филиала другой организации",
    await callError(stranger.api, "branches/delete", { ids: [id] }),
  );
  expect((await call(request, "branches/list", undefined)).branches).toContainEqual({
    id,
    name: "Северный",
  });

  await call(request, "branches/delete", { ids: [id] });
  snap("после удаления", await call(request, "branches/list", undefined));
});

scenario("R03 источники клиентов", async ({ request }) => {
  const id = uuidv7();
  await call(request, "lead-sources/create", { id, name: "Instagram", description: " реклама " });
  await call(request, "lead-sources/create", { id: uuidv7(), name: "Сарафан" });
  await call(request, "lead-sources/update", { id, name: "Instagram Ads", description: "" });
  snap("после правки", await call(request, "lead-sources/list", undefined));

  snap(
    "дубль названия",
    await callError(request, "lead-sources/create", { id: uuidv7(), name: "Сарафан" }),
  );
  snap(
    "длинное пояснение",
    await callError(request, "lead-sources/create", {
      id: uuidv7(),
      name: "Флаеры",
      description: "x".repeat(501),
    }),
  );

  await call(request, "lead-sources/delete", { ids: [id] });
  snap("после удаления", await call(request, "lead-sources/list", undefined));
});

scenario("R04 тарифы: создание, правка, архив", async ({ request }) => {
  const id = uuidv7();
  await call(request, "tariffs/create", {
    id,
    name: "8 занятий",
    sessions: 8,
    durationValue: 1,
    durationUnit: "MONTHS",
    price: rub(4000),
  });
  await call(request, "tariffs/create", {
    id: uuidv7(),
    name: "Безлимит",
    sessions: null,
    durationValue: 30,
    durationUnit: "DAYS",
    price: rub(6500),
  });
  await call(request, "tariffs/update", {
    id,
    name: "8 занятий",
    sessions: 8,
    durationValue: 1,
    durationUnit: "MONTHS",
    price: rub(4500),
  });
  await call(request, "tariffs/archive", { id, archived: true });
  snap("действующие", await call(request, "tariffs/list", {}));
  snap("вместе с архивом", await call(request, "tariffs/list", { includeArchived: true }));

  snap(
    "ноль занятий",
    await callError(request, "tariffs/create", {
      id: uuidv7(),
      name: "Пустой",
      sessions: 0,
      durationValue: 1,
      durationUnit: "MONTHS",
      price: rub(100),
    }),
  );
  snap(
    "нулевой срок",
    await callError(request, "tariffs/create", {
      id: uuidv7(),
      name: "Мгновенный",
      sessions: 1,
      durationValue: 0,
      durationUnit: "DAYS",
      price: rub(100),
    }),
  );
  const tariff = (price: { minorUnits: number; currency: "RUB" | "USD" }) => ({
    id: uuidv7(),
    name: "Цена",
    sessions: 1,
    durationValue: 1,
    durationUnit: "MONTHS" as const,
    price,
  });
  snap("отрицательная цена", await callError(request, "tariffs/create", tariff(rub(-100))));
  snap(
    "цена в чужой валюте",
    await callError(request, "tariffs/create", tariff({ minorUnits: 10_000, currency: "USD" })),
  );
  const stranger = await otherOrganization();
  snap(
    "создание с id тарифа другой организации",
    await callError(stranger.api, "tariffs/create", { ...tariff(rub(100)), id }),
  );
});

scenario("R05 кастомные поля и их значения в карточке клиента", async ({ request }) => {
  snap(
    "поля",
    await call(request, "custom-fields/save", {
      entityType: "CLIENT",
      fields: [
        { fieldType: "text", fieldKey: "school", label: "Школа", isSearchable: true },
        { fieldType: "select", fieldKey: "level", label: "Уровень", options: ["Новичок", "Профи"] },
      ],
    }),
  );
  const clientId = uuidv7();
  await call(request, "clients/create", {
    id: clientId,
    name: "Ольга",
    gender: "FEMALE",
    customFields: [
      { type: "text", fieldKey: "school", value: "Лицей 2" },
      { type: "select", fieldKey: "level", value: "Профи" },
    ],
  });
  const detail = await call(request, "clients/detail", { id: clientId });
  expect(detail.customFields).toHaveLength(2);
  snap("значения в карточке", detail.customFields);

  snap(
    "неверный ключ поля",
    await callError(request, "custom-fields/save", {
      entityType: "CLIENT",
      fields: [{ fieldType: "text", fieldKey: "Bad Key", label: "Плохо" }],
    }),
  );
  snap(
    "дубль ключа",
    await callError(request, "custom-fields/save", {
      entityType: "CLIENT",
      fields: [
        { fieldType: "text", fieldKey: "school", label: "Школа" },
        { fieldType: "text", fieldKey: "school", label: "Школа 2" },
      ],
    }),
  );
  snap("поля после отказов", await call(request, "custom-fields/list", { entityType: "CLIENT" }));
});

scenario("R13 настройки организации и разделы карточки клиента", async ({ request }) => {
  snap("настройки", await call(request, "org/settings", undefined));
  snap(
    "после правки",
    await call(request, "org/settings/update", {
      name: "Клуб у моря",
      timezone: "Asia/Yekaterinburg",
    }),
  );
  expect((await call(request, "org/settings", undefined)).timezone).toBe("Asia/Yekaterinburg");
  snap(
    "неизвестный часовой пояс",
    await callError(request, "org/settings/update", { name: "Клуб", timezone: "Mars/Olympus" }),
  );

  snap("разделы карточки", await call(request, "org/client-card", undefined));
  snap(
    "разделы после правки",
    await call(request, "org/client-card/update", {
      tasks: false,
      notes: true,
      chat: false,
      documents: true,
    }),
  );
});

scenario("R14 настройки отображения сотрудника", async ({ request }) => {
  snap("по умолчанию", await call(request, "display-settings", undefined));
  await call(request, "display-settings/update", {
    clients: { columns: ["balance", "groups"], sort: { columnId: "name", direction: "Desc" } },
  });
  snap("после правки", await call(request, "display-settings", undefined));
  const guest = await anonymous();
  snap("без сессии", await callError(guest, "display-settings/update", {}));
  await guest.dispose();
});

scenario("R18 справка: оглавление и статья", async ({ request }) => {
  snap("оглавление", await call(request, "help/list", undefined));
  const article = await call(request, "help/article", { id: "client-create" });
  expect(article.markdown.length).toBeGreaterThan(100);
  snap("статья без текста", { ...article, markdown: undefined });
  snap("неизвестная статья", await callError(request, "help/article", { id: "nope" }));

  const english = await request.get("/api/help/article", {
    params: { id: "client-create" },
    headers: { "Accept-Language": "en" },
  });
  expect(english.status()).toBe(200);
  const { title } = z.parse(z.object({ title: z.string() }), await english.json());
  expect(title).not.toBe(article.title);
  snap("заголовок статьи на английском", title);
});
