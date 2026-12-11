import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { BusinessProcessListResponseSchema } from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp, session } from "@/test/app";

const version = {
  id: "0199a0b2-7c3e-7d2a-9f10-000000000010",
  versionNumber: 3,
  publishedAt: "2026-12-10T12:00:00Z",
};

const processes = BusinessProcessListResponseSchema.parse({
  items: [
    {
      id: "0199a0b2-7c3e-7d2a-9f10-000000000011",
      name: "Проверка остатка",
      eventType: "MembershipExpired",
      latestVersion: version,
      isActive: true,
      hasUnpublishedChanges: true,
    },
    {
      id: "0199a0b2-7c3e-7d2a-9f10-000000000012",
      name: "Автоматическое продление",
      eventType: "MembershipExpired",
      latestVersion: { ...version, id: "0199a0b2-7c3e-7d2a-9f10-000000000013" },
      isActive: false,
      hasUnpublishedChanges: false,
    },
    {
      id: "0199a0b2-7c3e-7d2a-9f10-000000000014",
      name: "Уведомление об истечении",
      eventType: "MembershipExpired",
      latestVersion: null,
      isActive: false,
      hasUnpublishedChanges: true,
    },
  ],
  total: 3,
});

describe("маршрут бизнес-процессов", () => {
  it("скрывает пункт меню и отклоняет прямой вход без права до запроса списка", async () => {
    const server = appServer({
      "business-processes/list": () => json(processes),
    });
    openApp("/business-processes", server.fetch);

    expect(await screen.findByText(ru["businessProcesses.noAccess"])).toBeInTheDocument();
    expect(
      screen.queryByRole("link", { name: ru["nav.businessProcesses"] }),
    ).not.toBeInTheDocument();
    expect(server.to("business-processes/list")).toHaveLength(0);
  });

  it("показывает пункт меню и различает статусы ответа списка", async () => {
    const server = appServer({
      "auth/me": () =>
        json(session(undefined, undefined, undefined, ["CAN_MANAGE_BUSINESS_PROCESSES"])),
      "business-processes/list": () => json(processes),
    });
    openApp("/business-processes", server.fetch);

    expect(await screen.findByText("Активная версия 3")).toBeInTheDocument();
    const [active, disabled, unpublished] = screen
      .getAllByRole("listitem")
      .filter(
        (row) => within(row).queryByText(ru["businessProcesses.event.membershipExpired"]) !== null,
      );
    expect(active).toHaveTextContent("Проверка остатка");
    expect(active).toHaveTextContent(ru["businessProcesses.draft"]);
    expect(disabled).toHaveTextContent("Автоматическое продление");
    expect(disabled).toHaveTextContent(ru["businessProcesses.disabled"]);
    expect(unpublished).toHaveTextContent("Уведомление об истечении");
    expect(unpublished).toHaveTextContent(ru["businessProcesses.unpublished"]);
    expect(unpublished).not.toHaveTextContent(ru["businessProcesses.disabled"]);
    expect(screen.getAllByRole("link", { name: ru["nav.businessProcesses"] })[0]).toHaveAttribute(
      "href",
      "/business-processes",
    );
    expect(
      server.to("business-processes/list").map(({ query }) => Object.fromEntries(query)),
    ).toEqual([{ page: "0", pageSize: "50" }]);
  });
});
