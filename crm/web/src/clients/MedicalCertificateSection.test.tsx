import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import {
  ClientDetailResponseSchema,
  ConfirmMedicalCertificateRequestSchema,
  type ClientDetailResponse,
  type ConfirmMedicalCertificateRequest,
} from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, empty, json, openApp } from "@/test/app";

const file = (name: string) => ({
  id: "0199a0b2-7c3e-7d2a-9f10-000000000801",
  url: `https://files.example.com/${name}`,
  originalName: name,
  contentType: "image/jpeg",
  sizeBytes: 1234,
});

/** Клиент со справкой [certificate] в форме ответа сервера; `null` — настройка выключена. */
function clientWith(certificate: unknown): ClientDetailResponse {
  return ClientDetailResponseSchema.parse({
    createdAt: "2024-01-01T10:00:00Z",
    id: "0199a0b2-7c3e-7d2a-9f10-000000000501",
    name: "Алиса Иванова",
    avatarId: null,
    birthday: null,
    gender: "FEMALE",
    groups: [],
    balance: { minorUnits: 0, currency: "RUB" },
    docs: [],
    medicalCertificate: certificate,
    leadSourceId: null,
    customFields: [],
    contacts: [],
    state: "ACTIVE",
  });
}

/** Сервер карточки с клиентом [client]; подтверждения запоминаются в [confirmed]. */
function cardServer(
  client: ClientDetailResponse,
  confirmed: ConfirmMedicalCertificateRequest[] = [],
  documents = false,
) {
  return appServer({
    "org/client-card": () => json({ tasks: false, notes: false, chat: false, documents }),
    "clients/unpaid-sessions": () => json({ sessions: [] }),
    "custom-fields/list": () => json([]),
    "clients/detail": () => json(client),
    "clients/medical-certificate/confirm": ({ body }) => {
      confirmed.push(ConfirmMedicalCertificateRequestSchema.parse(body));
      return empty();
    },
  });
}

/** Открывает карточку клиента [client] и ждёт её загрузки. */
async function openCard(fetch: Parameters<typeof openApp>[1], client: ClientDetailResponse) {
  openApp(`/clients/${client.id}`, fetch);
  return screen.findByRole("heading", { name: client.name });
}

/** Блок «Медицинская справка» карточки. */
async function block() {
  const heading = await screen.findByRole("heading", { name: ru["medicalCertificate.title"] });
  const section = heading.closest("section");
  expect(section).not.toBeNull();
  return within(section ?? document.body);
}

describe("медицинская справка в карточке клиента", () => {
  it("справка без документа — дата без ссылки", async () => {
    const client = clientWith({
      state: { type: "valid", until: "2027-06-01", expiringSoon: false },
      document: null,
      pendingDocument: null,
    });
    await openCard(cardServer(client).fetch, client);

    const section = await block();
    expect(section.getByText("Действительна до 01.06.2027")).toBeVisible();
    expect(section.queryByRole("link")).toBeNull();
  });

  it("настройка выключена — блока и строки о справке нет", async () => {
    const client = clientWith(null);
    await openCard(cardServer(client).fetch, client);

    expect(screen.queryByRole("heading", { name: ru["medicalCertificate.title"] })).toBeNull();
    expect(screen.queryByText(ru["clientCard.alert.certificateMissing"])).toBeNull();
  });

  it("при выключенных «Документах» блок показывает ссылку на документ справки", async () => {
    const client = clientWith({
      state: { type: "valid", until: "2027-06-01", expiringSoon: false },
      document: file("spravka.jpg"),
      pendingDocument: null,
    });
    await openCard(cardServer(client).fetch, client);

    expect((await block()).getByRole("link", { name: "spravka.jpg" })).toHaveAttribute(
      "href",
      "https://files.example.com/spravka.jpg",
    );
  });

  it("просроченная справка — строка в «Требует внимания» открывает «Указать срок»", async () => {
    const user = userEvent.setup();
    const client = clientWith({
      state: { type: "expired", until: "2026-11-20" },
      document: null,
      pendingDocument: null,
    });
    await openCard(cardServer(client).fetch, client);

    const row = (await screen.findByText("Справка просрочена с 20.11.2026")).closest("li");
    expect(row).not.toBeNull();
    await user.click(
      within(row ?? document.body).getByRole("button", { name: ru["medicalCertificate.setTerm"] }),
    );

    expect(
      await screen.findByRole("dialog", { name: ru["medicalCertificate.setTerm"] }),
    ).toBeVisible();
  });

  it("новый файл предупреждает об удалении прежнего документа справки", async () => {
    const user = userEvent.setup();
    const client = clientWith({
      state: { type: "valid", until: "2027-06-01", expiringSoon: false },
      document: file("old.jpg"),
      pendingDocument: null,
    });
    await openCard(cardServer(client).fetch, client);
    await user.click(
      (await block()).getByRole("button", { name: ru["medicalCertificate.setTerm"] }),
    );
    const dialog = within(
      await screen.findByRole("dialog", { name: ru["medicalCertificate.setTerm"] }),
    );

    expect(dialog.queryByText(ru["medicalCertificate.replaceWarning"])).toBeNull();
    await user.upload(
      dialog.getByLabelText(ru["medicalCertificate.file"]),
      new File(["x"], "new.jpg", { type: "image/jpeg" }),
    );

    expect(dialog.getByText(ru["medicalCertificate.replaceWarning"])).toBeVisible();
    expect(dialog.getByRole("button", { name: ru["medicalCertificate.clear"] })).toBeVisible();
  });

  it("справка на проверке — подтверждение требует дату и уходит на сервер", async () => {
    const user = userEvent.setup();
    const confirmed: ConfirmMedicalCertificateRequest[] = [];
    const client = clientWith({
      state: { type: "valid", until: "2026-12-10", expiringSoon: true },
      document: file("a.jpg"),
      pendingDocument: file("b.jpg"),
    });
    await openCard(cardServer(client, confirmed).fetch, client);

    expect(await screen.findByText(ru["clientCard.alert.certificatePending"])).toBeVisible();
    const section = await block();
    expect(section.getByText(ru["medicalCertificate.pending"])).toBeVisible();
    expect(section.getByRole("button", { name: ru["medicalCertificate.reject"] })).toBeVisible();
    await user.click(section.getByRole("button", { name: ru["medicalCertificate.confirm"] }));
    const dialog = within(
      await screen.findByRole("dialog", { name: ru["medicalCertificate.confirmTitle"] }),
    );
    expect(dialog.getByText(ru["medicalCertificate.replaceWarning"])).toBeVisible();

    await user.click(dialog.getByRole("button", { name: ru["action.save"] }));
    expect(dialog.getByText(ru["medicalCertificate.dateRequired"])).toBeVisible();
    expect(dialog.getByLabelText(ru["medicalCertificate.validUntilField"])).toHaveAttribute(
      "aria-invalid",
      "true",
    );
    expect(confirmed).toEqual([]);

    await user.type(dialog.getByLabelText(ru["medicalCertificate.validUntilField"]), "2027-12-10");
    await user.click(dialog.getByRole("button", { name: ru["action.save"] }));

    await waitFor(() => {
      expect(confirmed).toEqual([{ clientId: client.id, validUntil: "2027-12-10" }]);
    });
  });
});
