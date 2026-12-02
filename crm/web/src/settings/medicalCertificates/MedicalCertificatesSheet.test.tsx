import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { UpdateMedicalCertificateSettingsRequestSchema } from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp } from "@/test/app";

/** Сервер настройки «Медицинские справки», изначально [enabled]; [openTasks] — отклонять выключение. */
function settingsServer(enabled: boolean, openTasks = 0) {
  let current = enabled;
  return appServer({
    "org/medical-certificates": () => json({ enabled: current }),
    "org/medical-certificates/update": ({ body }) => {
      const request = UpdateMedicalCertificateSettingsRequestSchema.parse(body);
      if (!request.enabled && openTasks > 0) {
        return json(
          {
            code: "MEDICAL_CERTIFICATES_HAS_OPEN_TASKS",
            message: `Нельзя выключить: открытых задач на подтверждение справок — ${String(openTasks)}. Завершите их.`,
            fields: null,
          },
          400,
        );
      }
      current = request.enabled;
      return json({ enabled: current });
    },
  });
}

/** Открывает панель настройки и возвращает её диалог. */
async function openSheet(fetch: Parameters<typeof openApp>[1]) {
  openApp("/settings?panel=medical-certificates", fetch);
  return within(await screen.findByRole("dialog", { name: ru["medicalCertificates.title"] }));
}

describe("настройка «Медицинские справки»", () => {
  it("пункт раздела «Клиенты» открывает панель", async () => {
    const user = userEvent.setup();
    const { history } = openApp("/settings", settingsServer(false).fetch);

    await user.click(
      await screen.findByRole("link", { name: new RegExp(ru["settings.itemMedicalCertificates"]) }),
    );

    expect(history.location.search).toContain("panel=medical-certificates");
  });

  it("включение сохраняется сразу", async () => {
    const user = userEvent.setup();
    const dialog = await openSheet(settingsServer(false).fetch);

    const toggle = await dialog.findByRole("switch", { name: ru["medicalCertificates.enabled"] });
    expect(toggle).not.toBeChecked();
    await user.click(toggle);

    await waitFor(() => {
      expect(toggle).toBeChecked();
    });
    expect(dialog.getByText(ru["medicalCertificates.enabledHint"])).toBeVisible();
  });

  it("выключение при открытых задачах — переключатель остаётся включённым, показано число задач", async () => {
    const user = userEvent.setup();
    const dialog = await openSheet(settingsServer(true, 2).fetch);

    const toggle = await dialog.findByRole("switch", { name: ru["medicalCertificates.enabled"] });
    await user.click(toggle);

    expect(await dialog.findByText(/открытых задач на подтверждение справок — 2/)).toBeVisible();
    expect(toggle).toBeChecked();
  });
});
