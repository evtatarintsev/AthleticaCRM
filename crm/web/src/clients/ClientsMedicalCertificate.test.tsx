import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import {
  ClientListItemSchema,
  ClientListRequestSchema,
  DisplaySettingsSchema,
  type ClientListRequest,
} from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp } from "@/test/app";

const anna = ClientListItemSchema.parse({
  id: "0199a0b2-7c3e-7d2a-9f10-000000000201",
  name: "Анна",
  avatarId: null,
  birthday: null,
  gender: "FEMALE",
  groups: [],
  balance: { minorUnits: 0, currency: "RUB" },
  customFields: [],
  contacts: [],
  state: "ACTIVE",
  memberships: [],
  unpaidSessions: 0,
  medicalCertificate: { type: "valid", until: "2026-12-12", expiringSoon: true },
  medicalCertificatePending: true,
});

/** Сервер списка с колонкой справки; запросы списка запоминаются в [requests]. */
function listServer(enabled: boolean, requests: ClientListRequest[] = []) {
  return appServer({
    "org/medical-certificates": () => json({ enabled }),
    "clients/list": ({ body }) => {
      requests.push(ClientListRequestSchema.parse(body));
      return json({ clients: [anna], total: 1 });
    },
    "custom-fields/list": () => json([]),
    "display-settings": () =>
      json(
        DisplaySettingsSchema.parse({
          clients: { columns: ["medicalCertificate"], sort: null, savedViews: [] },
          groups: { columns: [], sort: null, savedViews: [] },
          employees: { columns: [], sort: null, savedViews: [] },
          tasks: { columns: [], sort: null, savedViews: [] },
          dashboard: { widgets: [], layout: [] },
        }),
      ),
  });
}

describe("справка в списке клиентов", () => {
  it("колонка «Справка» — жёлтая метка «до» и пометка «на проверке»", async () => {
    openApp("/clients", listServer(true).fetch);

    const table = within(await screen.findByRole("table"));
    expect(
      await table.findByRole("button", {
        name: new RegExp(ru["clients.column.medicalCertificate"]),
      }),
    ).toBeVisible();
    const label = table.getByText("до 12.12.2026");
    expect(label.className).toContain("bg-amber-100");
    expect(table.getByText(ru["clients.medicalCertificate.pending"])).toBeVisible();
  });

  it("фильтр «Справка: Просрочена» — запрос, чип и бейдж", async () => {
    const user = userEvent.setup();
    const requests: ClientListRequest[] = [];
    openApp("/clients", listServer(true, requests).fetch);

    await user.click(await screen.findByRole("button", { name: ru["clients.filters"] }));
    const sheet = within(await screen.findByRole("dialog", { name: ru["clients.filters"] }));
    await user.click(
      sheet.getByRole("button", { name: ru["clients.filter.medicalCertificateExpired"] }),
    );
    await user.click(sheet.getByRole("button", { name: ru["clients.filter.apply"] }));

    await waitFor(() => {
      expect(requests.at(-1)?.medicalCertificate).toBe("EXPIRED");
    });
    expect(await screen.findByText("Справка: Просрочена")).toBeVisible();
    expect(
      screen.getByRole("button", { name: new RegExp(`^${ru["clients.filters"]}\\s*1$`) }),
    ).toBeVisible();
  });

  it("при выключенной настройке нет ни фильтра, ни колонки", async () => {
    const user = userEvent.setup();
    openApp("/clients", listServer(false).fetch);

    const table = within(await screen.findByRole("table"));
    expect(table.queryByText(ru["clients.column.medicalCertificate"])).toBeNull();
    await user.click(screen.getByRole("button", { name: ru["clients.filters"] }));
    const sheet = within(await screen.findByRole("dialog", { name: ru["clients.filters"] }));
    expect(sheet.queryByText(ru["clients.filter.medicalCertificate"])).toBeNull();
  });
});
