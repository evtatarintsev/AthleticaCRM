import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, it } from "vitest";
import { BASE_PATH } from "@/config";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp } from "@/test/app";

it("показывает сообщение БП текстом, а отказ связывает с нужным запуском", async () => {
  const runId = "0199a0b2-7c3e-7d2a-9f10-000000000701";
  const failureId = "0199a0b2-7c3e-7d2a-9f10-000000000703";
  const message = "<Анна> & семья\n\nСвяжитесь с клиентом.";
  const server = appServer({
    "notifications/mark-as-read": () => new Response(null, { status: 204 }),
    notifications: () =>
      json({
        unreadCount: 1,
        notifications: [
          {
            id: "0199a0b2-7c3e-7d2a-9f10-000000000702",
            title: "Проверьте абонемент",
            body: message,
            subject: { type: "none" },
            isRead: true,
            createdAt: "2026-10-12T12:00:00Z",
          },
          {
            id: failureId,
            title: "Бизнес-процесс завершился с ошибкой",
            body: "Получатель недоступен.",
            subject: { type: "business_process_run", id: runId },
            isRead: false,
            createdAt: "2026-10-12T12:00:00Z",
          },
        ],
      }),
  });
  const { history } = openApp("/", server.fetch);

  fireEvent.click(
    await screen.findByRole("button", {
      name: ru["notifications.open"].one.replace("{count}", "1"),
    }),
  );
  expect(await screen.findByText("Проверьте абонемент")).toBeVisible();
  const body = screen.getByText(message, { normalizer: (text) => text });
  expect(body).toBeVisible();
  expect(body).toHaveClass("whitespace-pre-wrap");
  expect(screen.queryByRole("link", { name: "Проверьте абонемент" })).not.toBeInTheDocument();
  const link = screen.getByRole("link", { name: "Бизнес-процесс завершился с ошибкой" });
  expect(link).toHaveAttribute("href", `${BASE_PATH}/business-processes/runs/${runId}`);
  fireEvent.click(link);
  await waitFor(() => {
    expect(history.location.pathname).toBe(`/business-processes/runs/${runId}`);
    expect(server.to("notifications/mark-as-read")[0]?.body).toEqual({ ids: [failureId] });
  });
});
