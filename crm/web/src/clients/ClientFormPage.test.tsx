import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import {
  ClientContactIdSchema,
  ClientDetailResponseSchema,
  CreateClientRequestSchema,
  CustomFieldDefinitionSchema,
  EditClientRequestSchema,
  type ClientDetailResponse,
  type CustomFieldDefinition,
} from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp } from "@/test/app";

const leadSource = {
  id: "0199a0b2-7c3e-7d2a-9f10-000000000401",
  name: "Инстаграм",
  description: "Публикации и страница в Instagram",
};
const otherSource = { id: "0199a0b2-7c3e-7d2a-9f10-000000000402", name: "Другое", description: "" };

/** По одному определению на каждый тип дополнительного поля. */
const customFieldDefs: readonly CustomFieldDefinition[] = [
  {
    fieldType: "text",
    fieldKey: "notes",
    label: "Заметка",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
    minLength: null,
    maxLength: null,
  },
  {
    fieldType: "number",
    fieldKey: "weight",
    label: "Вес",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
    minValue: null,
    maxValue: null,
  },
  {
    fieldType: "boolean",
    fieldKey: "vip",
    label: "VIP",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
  },
  {
    fieldType: "date",
    fieldKey: "joined",
    label: "Дата вступления",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
  },
  {
    fieldType: "select",
    fieldKey: "level",
    label: "Уровень",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
    options: ["Новичок", "Профи"],
  },
  {
    fieldType: "phone",
    fieldKey: "extra_phone",
    label: "Доп. телефон",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
  },
  {
    fieldType: "email",
    fieldKey: "extra_email",
    label: "Доп. email",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
  },
  {
    fieldType: "url",
    fieldKey: "site",
    label: "Сайт",
    isRequired: false,
    isSearchable: false,
    isSortable: false,
  },
].map((def) => CustomFieldDefinitionSchema.parse(def));

const alice = ClientDetailResponseSchema.parse({
  createdAt: "2024-01-01T10:00:00Z",
  id: "0199a0b2-7c3e-7d2a-9f10-000000000501",
  name: "Алиса Иванова",
  avatarId: null,
  birthday: null,
  gender: "FEMALE",
  groups: [],
  balance: { minorUnits: 0, currency: "RUB" },
  docs: [],
  medicalCertificate: null,
  leadSourceId: null,
  customFields: [],
  contacts: [
    {
      id: "0199a0b2-7c3e-7d2a-9f10-000000000601",
      type: "PHONE",
      value: "+70000000001",
      label: "мама",
      isPrimary: true,
    },
  ],
  state: "ACTIVE",
});
const aliceContact = alice.contacts[0];
if (aliceContact === undefined) {
  throw new Error("alice must have a contact");
}

/** Поддельный сервер: источники, дополнительные поля и клиенты в памяти. */
function clientFormServer(initial: readonly ClientDetailResponse[] = []) {
  let clients = initial;
  return appServer({
    "lead-sources/list": () => json({ leadSources: [leadSource, otherSource] }),
    "custom-fields/list": () => json(customFieldDefs),
    "clients/list": () =>
      json({
        clients: clients.map((client) => ({
          ...client,
          memberships: [],
          unpaidSessions: 0,
          medicalCertificatePending: false,
        })),
        total: clients.length,
      }),
    "display-settings": () =>
      json({
        clients: { columns: [], sort: null, savedViews: [] },
        groups: { columns: [], sort: null, savedViews: [] },
        employees: { columns: [], sort: null, savedViews: [] },
        tasks: { columns: [], sort: null, savedViews: [] },
        dashboard: { widgets: [], layout: [] },
      }),
    "clients/create": ({ body }) => {
      const request = CreateClientRequestSchema.parse(body);
      const client: ClientDetailResponse = {
        createdAt: alice.createdAt,
        id: request.id,
        name: request.name,
        avatarId: request.avatarId ?? null,
        birthday: request.birthday ?? null,
        gender: request.gender,
        groups: [],
        balance: { minorUnits: 0, currency: "RUB" },
        docs: [],
        leadSourceId: request.leadSourceId ?? null,
        customFields: request.customFields ?? [],
        contacts: (request.contacts ?? []).map((contact, index) => ({
          id: ClientContactIdSchema.parse(`0199a0b2-7c3e-7d2a-9f10-00000000070${index.toString()}`),
          type: contact.type,
          value: contact.value,
          label: contact.label ?? null,
          isPrimary: contact.isPrimary ?? false,
        })),
        state: "ACTIVE",
        medicalCertificate: null,
      };
      clients = [...clients, client];
      return json(client);
    },
    "clients/detail": ({ query }) => {
      const client = clients.find((c) => c.id === query.get("id"));
      return client === undefined ? json({ code: "NOT_FOUND", message: "" }, 404) : json(client);
    },
    "clients/edit": ({ body }) => {
      const request = EditClientRequestSchema.parse(body);
      const existing = clients.find((c) => c.id === request.id);
      const updated: ClientDetailResponse = {
        createdAt: alice.createdAt,
        id: request.id,
        name: request.name,
        avatarId: request.avatarId ?? null,
        birthday: request.birthday ?? null,
        gender: request.gender,
        groups: existing?.groups ?? [],
        balance: existing?.balance ?? { minorUnits: 0, currency: "RUB" },
        docs: existing?.docs ?? [],
        leadSourceId: request.leadSourceId ?? null,
        customFields: request.customFields ?? existing?.customFields ?? [],
        contacts: (request.contacts ?? []).map((contact, index) => ({
          id: ClientContactIdSchema.parse(`0199a0b2-7c3e-7d2a-9f10-00000000080${index.toString()}`),
          type: contact.type,
          value: contact.value,
          label: contact.label ?? null,
          isPrimary: contact.isPrimary ?? false,
        })),
        state: existing?.state ?? "ACTIVE",
        medicalCertificate: null,
      };
      clients = clients.map((c) => (c.id === request.id ? updated : c));
      return json(updated);
    },
  });
}

describe("создание клиента", () => {
  it("создаёт клиента с полями каждого типа", async () => {
    const api = clientFormServer();
    const { history } = openApp("/clients/new", api.fetch);
    const user = userEvent.setup();

    await user.type(await screen.findByLabelText(ru["clients.name"]), "Новый клиент");
    await user.type(screen.getByLabelText(ru["contactType.PHONE"]), "+79990000000");
    await user.selectOptions(screen.getByLabelText(ru["clients.leadSource"]), leadSource.name);
    fireEvent.change(screen.getByLabelText(ru["clients.birthday"]), {
      target: { value: "1990-05-01" },
    });

    await user.type(screen.getByLabelText("Заметка"), "текст заметки");
    await user.type(screen.getByLabelText("Вес"), "70");
    await user.click(screen.getByLabelText("VIP"));
    fireEvent.change(screen.getByLabelText("Дата вступления"), {
      target: { value: "2020-01-01" },
    });
    await user.selectOptions(screen.getByLabelText("Уровень"), "Профи");
    await user.type(screen.getByLabelText("Доп. телефон"), "+79990000001");
    await user.type(screen.getByLabelText("Доп. email"), "a@example.com");
    await user.type(screen.getByLabelText("Сайт"), "https://example.com");

    await user.click(screen.getByRole("button", { name: ru["action.create"] }));

    await screen.findByRole("table");
    expect(history.location.pathname).toBe("/clients");

    const request = CreateClientRequestSchema.parse(api.to("clients/create").at(-1)?.body);
    expect(request.name).toBe("Новый клиент");
    expect(request.leadSourceId).toBe(leadSource.id);
    expect(request.birthday).toBe("1990-05-01");
    expect(request.contacts).toEqual([
      { type: "PHONE", value: "+79990000000", label: null, isPrimary: true },
    ]);
    expect(request.customFields).toEqual(
      expect.arrayContaining([
        { type: "text", fieldKey: "notes", value: "текст заметки" },
        { type: "number", fieldKey: "weight", value: 70 },
        { type: "bool", fieldKey: "vip", value: true },
        { type: "date", fieldKey: "joined", value: "2020-01-01" },
        { type: "select", fieldKey: "level", value: "Профи" },
        { type: "text", fieldKey: "extra_phone", value: "+79990000001" },
        { type: "text", fieldKey: "extra_email", value: "a@example.com" },
        { type: "text", fieldKey: "site", value: "https://example.com" },
      ]),
    );
  });
});

describe("контакты клиента", () => {
  it("пустая форма — одна строка телефона без выбора типа и без флажка «основной»", async () => {
    openApp("/clients/new", clientFormServer().fetch);

    expect(await screen.findByLabelText(ru["contactType.PHONE"])).toHaveValue("");
    expect(screen.queryByRole("combobox", { name: /тип/i })).not.toBeInTheDocument();
    expect(screen.queryByLabelText(ru["clients.contactPrimary"])).not.toBeInTheDocument();
  });

  it("добавляет телефоны и Telegram, выбранный основной уходит в запрос", async () => {
    const api = clientFormServer();
    const { history } = openApp("/clients/new", api.fetch);
    const user = userEvent.setup();

    await user.type(await screen.findByLabelText(ru["clients.name"]), "Ребёнок");
    await user.type(screen.getByLabelText(ru["contactType.PHONE"]), "+79990000001");
    await user.type(screen.getByLabelText(ru["clients.contactLabel"]), "мама");

    await user.click(screen.getByRole("button", { name: ru["clients.addPhone"] }));
    const phones = screen.getAllByLabelText(ru["contactType.PHONE"]);
    expect(phones[1]).toHaveFocus();
    await user.keyboard("+79990000002");
    const labels = screen.getAllByLabelText(ru["clients.contactLabel"]);
    const papaLabel = labels[1];
    if (papaLabel === undefined) {
      throw new Error("нет поля комментария второго телефона");
    }
    await user.type(papaLabel, "папа");
    const primaries = screen.getAllByLabelText(ru["clients.contactPrimary"]);
    expect(primaries).toHaveLength(2);
    expect(primaries[0]).toBeChecked();
    const papaPrimary = primaries[1];
    if (papaPrimary === undefined) {
      throw new Error("нет флажка второго телефона");
    }
    await user.click(papaPrimary);

    await user.click(screen.getByRole("button", { name: ru["clients.addMoreContacts"] }));
    await user.click(await screen.findByRole("menuitem", { name: ru["contactType.TELEGRAM"] }));
    await waitFor(() => {
      expect(screen.getByLabelText(ru["contactType.TELEGRAM"])).toHaveFocus();
    });
    await user.keyboard("@child");

    await user.click(screen.getByRole("button", { name: ru["action.create"] }));
    await screen.findByRole("table");
    expect(history.location.pathname).toBe("/clients");

    const request = CreateClientRequestSchema.parse(api.to("clients/create").at(-1)?.body);
    expect(request.contacts).toEqual([
      { type: "PHONE", value: "+79990000001", label: "мама", isPrimary: false },
      { type: "PHONE", value: "+79990000002", label: "папа", isPrimary: true },
      { type: "TELEGRAM", value: "@child", label: null, isPrimary: true },
    ]);
  });

  it("при удалении основного телефона основным становится оставшийся", async () => {
    const api = clientFormServer();
    openApp("/clients/new", api.fetch);
    const user = userEvent.setup();

    await user.type(await screen.findByLabelText(ru["clients.name"]), "Ребёнок");
    await user.type(screen.getByLabelText(ru["contactType.PHONE"]), "+79990000001");
    await user.click(screen.getByRole("button", { name: ru["clients.addPhone"] }));
    await user.keyboard("+79990000002");
    const removeFirst = screen.getAllByRole("button", { name: ru["clients.removeContact"] })[0];
    if (removeFirst === undefined) {
      throw new Error("нет кнопки удаления");
    }
    await user.click(removeFirst);

    expect(screen.getByLabelText(ru["contactType.PHONE"])).toHaveValue("+79990000002");
    expect(screen.queryByLabelText(ru["clients.contactPrimary"])).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: ru["action.create"] }));
    await screen.findByRole("table");

    const request = CreateClientRequestSchema.parse(api.to("clients/create").at(-1)?.body);
    expect(request.contacts).toEqual([
      { type: "PHONE", value: "+79990000002", label: null, isPrimary: true },
    ]);
  });
});

describe("источник клиента", () => {
  it("под полем показывает пояснение выбранного источника", async () => {
    openApp("/clients/new", clientFormServer().fetch);
    const user = userEvent.setup();
    const field = await screen.findByLabelText(ru["clients.leadSource"]);
    await screen.findByRole("option", { name: leadSource.name });
    expect(screen.queryByText(leadSource.description)).not.toBeInTheDocument();

    await user.selectOptions(field, leadSource.name);
    expect(await screen.findByText(leadSource.description)).toBeVisible();
    expect(field).toHaveAccessibleDescription(leadSource.description);

    await user.selectOptions(field, otherSource.name);
    expect(screen.queryByText(leadSource.description)).not.toBeInTheDocument();
    expect(field).not.toHaveAccessibleDescription();

    await user.selectOptions(field, ru["clients.leadSourceNone"]);
    expect(field).not.toHaveAccessibleDescription();
  });
});

describe("редактирование клиента", () => {
  it("подставляет исходные значения и сохраняет изменения", async () => {
    const api = clientFormServer([alice]);
    const { history } = openApp(`/clients/${alice.id}/edit`, api.fetch);
    const user = userEvent.setup();

    const nameField = await screen.findByLabelText(ru["clients.name"]);
    expect(nameField).toHaveValue(alice.name);
    expect(screen.getByLabelText(ru["contactType.PHONE"])).toHaveValue(aliceContact.value);
    expect(screen.getByLabelText(ru["clients.contactLabel"])).toHaveValue("мама");

    await user.clear(nameField);
    await user.type(nameField, "Алиса Смирнова");
    await user.click(screen.getByRole("button", { name: ru["action.save"] }));

    await screen.findByRole("table");
    expect(history.location.pathname).toBe("/clients");

    const request = EditClientRequestSchema.parse(api.to("clients/edit").at(-1)?.body);
    expect(request.id).toBe(alice.id);
    expect(request.name).toBe("Алиса Смирнова");
    expect(request.contacts).toEqual([
      { type: "PHONE", value: aliceContact.value, label: "мама", isPrimary: true },
    ]);
  });
});
