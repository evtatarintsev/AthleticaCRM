import { fireEvent, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { BASE_PATH } from "@/config";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp } from "@/test/app";

it("показывает сообщение БП текстом, а отказ связывает с нужным запуском", async () => {
  const runId = "0199a0b2-7c3e-7d2a-9f10-000000000701";
  const message = "<Анна> & семья\n\nСвяжитесь с клиентом.";
  const server = appServer({
    notifications: () =>
      json({
        unreadCount: 0,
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
            id: "0199a0b2-7c3e-7d2a-9f10-000000000703",
            title: "Бизнес-процесс завершился с ошибкой",
            body: "Получатель недоступен.",
            subject: { type: "business_process_run", id: runId },
            isRead: true,
            createdAt: "2026-10-12T12:00:00Z",
          },
        ],
      }),
  });
  openApp("/", server.fetch);

  fireEvent.click(await screen.findByRole("button", { name: ru["notifications.title"] }));
  expect(await screen.findByText("Проверьте абонемент")).toBeVisible();
  const body = screen.getByText(message, { normalizer: (text) => text });
  expect(body).toBeVisible();
  expect(body).toHaveClass("whitespace-pre-wrap");
  expect(screen.queryByRole("link", { name: "Проверьте абонемент" })).not.toBeInTheDocument();
  expect(screen.getByRole("link", { name: "Бизнес-процесс завершился с ошибкой" })).toHaveAttribute(
    "href",
    `${BASE_PATH}/business-processes/runs/${runId}`,
  );
});
