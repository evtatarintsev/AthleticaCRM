import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  BusinessProcessRunDetailResponseSchema,
  BusinessProcessRunListResponseSchema,
  BusinessProcessRetryRequestSchema,
  ErrorResponseSchema,
  type BusinessProcessEmailStatus,
} from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, empty, json, openApp, session } from "@/test/app";

const id = (number: number) => `0199a0b2-7c3e-7000-8000-${String(number).padStart(12, "0")}`;
const createdAt = "2026-12-10T12:00:00Z";
const startedAt = "2026-12-10T12:01:00Z";
const endedAt = "2026-12-10T12:02:00Z";
const published = { id: id(1), versionNumber: 1, publishedAt: createdAt };
const run = {
  id: id(2),
  processId: id(3),
  processName: "Проверка подписки",
  eventType: "MembershipExpired",
  version: published,
  source: {
    clientId: id(4),
    clientName: "Анна",
    membershipId: id(5),
    membershipName: "Абонемент на 8 занятий",
  },
  state: "READY",
  waitingEmailStatus: null,
  createdAt,
  startedAt: null,
  finishedAt: null,
};
const start = id(6);
const condition = id(7);
const email = id(8);
const task = id(9);
const end = id(10);

const version = {
  ...published,
  definition: {
    schemaVersion: 1,
    eventType: run.eventType,
    startNodeId: start,
    nodes: [
      { id: start, type: "start", next: condition },
      {
        id: condition,
        type: "condition",
        condition: { type: "all", conditions: [] },
        onTrue: email,
        onFalse: end,
      },
      {
        id: email,
        type: "email_send",
        recipient: { type: "client_primary_email" },
        subject: [],
        text: [],
        next: task,
      },
      {
        id: task,
        type: "task_create",
        assignee: { type: "unassigned" },
        title: [],
        description: [],
        dueInDays: null,
        next: end,
      },
      { id: end, type: "end" },
    ],
  },
  layout: {
    positions: { [email]: { x: 250, y: 170 } },
    viewport: { x: 12, y: 34, zoom: 0.75 },
  },
};

const canManage = () =>
  json(session(undefined, undefined, undefined, ["CAN_MANAGE_BUSINESS_PROCESSES"]));

const blankResult = {
  matched: null,
  nextNodeId: null,
  membershipId: null,
  endDate: null,
  taskId: null,
  notificationId: null,
};

function runWithEmail(status: BusinessProcessEmailStatus, processingResult = false) {
  const state = processingResult
    ? "WAITING_EMAIL"
    : { PENDING: "WAITING_EMAIL", SENT: "SUCCEEDED", FAILED: "FAILED" }[status];
  const finishedAt = state === "WAITING_EMAIL" ? null : endedAt;
  const error =
    state === "FAILED"
      ? {
          code: "BUSINESS_PROCESS_EMAIL_SEND_FAILED",
          message: "Почтовый сервер не подтвердил приём письма.",
        }
      : null;
  const step = {
    state: "SUCCEEDED",
    startedAt,
    finishedAt: startedAt,
    lastFailureId: null,
    result: null,
    email: null,
    attempts: [],
  };
  return BusinessProcessRunDetailResponseSchema.parse({
    run: {
      ...run,
      state,
      startedAt,
      finishedAt,
      waitingEmailStatus: state === "WAITING_EMAIL" ? status : null,
    },
    version,
    currentNodeId: state === "SUCCEEDED" ? null : email,
    nextAttemptAt: null,
    steps: [
      { ...step, id: id(11), nodeId: start },
      {
        ...step,
        id: id(12),
        nodeId: condition,
        result: { ...blankResult, matched: true, nextNodeId: email },
      },
      {
        ...step,
        id: id(13),
        nodeId: email,
        state,
        finishedAt,
        email: { id: id(14), status },
        lastFailureId: error === null ? null : id(15),
        attempts: [
          {
            attemptNumber: 1,
            startedAt,
            finishedAt,
            outcome: state === "WAITING_EMAIL" ? null : state,
            inputValues: { internal: "smtp fixture secret" },
            error,
          },
        ],
      },
      ...(state === "SUCCEEDED"
        ? [
            { ...step, id: id(16), nodeId: task, result: { ...blankResult, taskId: id(17) } },
            { ...step, id: id(18), nodeId: end },
          ]
        : []),
    ],
  });
}

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe = vi.fn<() => void>();
      unobserve = vi.fn<() => void>();
      disconnect = vi.fn<() => void>();
    },
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("история запусков бизнес-процессов", () => {
  it("выбирает и фокусирует указанный в ссылке шаг после загрузки запуска", async () => {
    const server = appServer({
      "auth/me": canManage,
      "business-processes/runs/detail": () => json(runWithEmail("SENT")),
    });
    openApp(`/business-processes/runs/${run.id}?stepId=${id(12)}`, server.fetch);

    await screen.findByRole("heading", { name: run.processName });
    const selected = screen.getByRole("listitem", { current: "step" });
    expect(selected).toHaveAttribute("id", id(12));
    expect(selected).toHaveFocus();
  });

  it.each(["/business-processes/runs", `/business-processes/runs/${run.id}`])(
    "проверяет право перед загрузкой %s",
    async (path) => {
      const server = appServer({});
      openApp(path, server.fetch);
      expect(await screen.findByText(ru["businessProcesses.noAccess"])).toBeInTheDocument();
      expect(server.to("business-processes/runs/list")).toHaveLength(0);
      expect(server.to("business-processes/runs/detail")).toHaveLength(0);
    },
  );

  it("листает историю и открывает запуск ещё до первого шага по каноническому адресу", async () => {
    const second = { ...run, id: id(19), processName: "Второй запуск" };
    const server = appServer({
      "auth/me": canManage,
      "business-processes/runs/list": ({ query }) =>
        json(
          BusinessProcessRunListResponseSchema.parse({
            items: [query.get("page") === "1" ? second : run],
            total: 51,
          }),
        ),
      "business-processes/runs/detail": () =>
        json(
          BusinessProcessRunDetailResponseSchema.parse({
            run,
            version,
            currentNodeId: start,
            nextAttemptAt: createdAt,
            steps: [],
          }),
        ),
    });
    const user = userEvent.setup();
    const { history } = openApp("/business-processes/runs", server.fetch);

    const row = await screen.findByRole("link", { name: run.processName });
    expect(row).toHaveAttribute("href", `/business-processes/runs/${run.id}`);
    expect(screen.getByText(ru["businessProcesses.runStatus.ready"])).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: ru["audit.nextPage"] }));
    expect(await screen.findByRole("link", { name: second.processName })).toBeInTheDocument();
    expect(history.location.href).toBe("/business-processes/runs?page=1");
    expect(screen.getByRole("button", { name: ru["audit.nextPage"] })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: ru["audit.prevPage"] }));
    await user.click(await screen.findByRole("link", { name: run.processName }));

    expect(await screen.findByText(ru["businessProcesses.nextAttemptAt"])).toBeInTheDocument();
    expect(await screen.findByText(ru["businessProcesses.runNoSteps"])).toBeInTheDocument();
    expect(server.to("business-processes/runs/detail")[0]?.query.get("id")).toBe(run.id);
    expect(
      server.to("business-processes/runs/list").map(({ query }) => Object.fromEntries(query)),
    ).toEqual([
      { page: "0", pageSize: "50" },
      { page: "1", pageSize: "50" },
      { page: "0", pageSize: "50" },
    ]);
  });

  it.each([
    { status: "PENDING", label: ru["businessProcesses.runStatus.waitingEmail"] },
    { status: "SENT", label: ru["businessProcesses.emailAccepted"] },
    { status: "FAILED", label: ru["businessProcesses.emailFailed"] },
  ] as const)(
    "сохраняет старую схему и показывает статус письма $status",
    async ({ status, label }) => {
      const user = userEvent.setup();
      const detail = runWithEmail(status);
      const server = appServer({
        "auth/me": canManage,
        "business-processes/list": () =>
          json({
            items: [
              {
                id: run.processId,
                name: run.processName,
                eventType: run.eventType,
                latestVersion: { ...published, id: id(20), versionNumber: 2 },
                isActive: true,
                hasUnpublishedChanges: false,
              },
            ],
            total: 1,
          }),
        "business-processes/runs/list": () => json({ items: [detail.run], total: 1 }),
        "business-processes/runs/detail": () => json(detail),
      });
      openApp("/business-processes", server.fetch);
      expect(await screen.findByText("Активная версия 2")).toBeInTheDocument();

      await user.click(screen.getByRole("link", { name: ru["businessProcesses.runHistory"] }));
      await user.click(await screen.findByRole("link", { name: run.processName }));
      expect(await screen.findByText(/Карточка запуска.*Версия 1/)).toBeInTheDocument();
      expect(server.to("business-processes/detail")).toHaveLength(0);

      const mailNode = screen.getByTestId(`rf__node-${email}`);
      expect(mailNode).toHaveAttribute(
        "aria-label",
        `${ru["businessProcesses.block.emailSend"]} · ${label}`,
      );
      expect(mailNode).toHaveStyle({ transform: "translate(250px,170px)" });
      expect(screen.getByText("Выбрана ветка «Да»")).toBeInTheDocument();
      expect(screen.getByRole("link", { name: run.source.membershipName })).toHaveAttribute(
        "href",
        `/clients/${run.source.clientId}?membership=${run.source.membershipId}`,
      );
      expect(screen.getByText(/Попытка 1/)).toBeInTheDocument();
      expect(screen.queryByText("smtp fixture secret")).not.toBeInTheDocument();
      if (status === "SENT") {
        expect(screen.getByText(ru["businessProcesses.emailAcceptedHint"])).toBeInTheDocument();
        expect(
          screen.getByRole("link", { name: ru["businessProcesses.openTask"] }),
        ).toHaveAttribute("href", `/tasks?task=${id(17)}`);
      } else {
        const taskNode = screen.getByTestId(`rf__node-${task}`);
        expect(
          within(taskNode).getByText(ru["businessProcesses.stepNotVisited"]),
        ).toBeInTheDocument();
        expect(taskNode).toHaveClass("opacity-60");
        expect(
          screen.queryByRole("link", { name: ru["businessProcesses.openTask"] }),
        ).not.toBeInTheDocument();
      }
      if (status === "FAILED") {
        expect(screen.getByText(/Почтовый сервер не подтвердил приём письма/)).toBeInTheDocument();
        expect(screen.getByText("(BUSINESS_PROCESS_EMAIL_SEND_FAILED)")).toBeInTheDocument();
      }
    },
  );

  it("показывает версию и попытку отказа, когда схема запуска недоступна", async () => {
    const failed = runWithEmail("FAILED");
    const detail = BusinessProcessRunDetailResponseSchema.parse({
      ...failed,
      version: { ...published, definition: null, layout: null },
      steps: failed.steps.map((step) =>
        step.nodeId === email
          ? {
              ...step,
              email: null,
              attempts: step.attempts.map((attempt) => ({
                ...attempt,
                error: {
                  code: "BUSINESS_PROCESS_DEFINITION",
                  message: "Не удалось прочитать опубликованную схему.",
                },
              })),
            }
          : step,
      ),
    });
    const server = appServer({
      "auth/me": canManage,
      "business-processes/runs/detail": () => json(detail),
    });
    openApp(`/business-processes/runs/${run.id}`, server.fetch);

    expect(
      await screen.findByText(ru["businessProcesses.runGraphUnavailable"]),
    ).toBeInTheDocument();
    expect(screen.getByText(/Карточка запуска.*Версия 1/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: email })).toBeInTheDocument();
    expect(screen.getByText(/Попытка 1/)).toBeInTheDocument();
    expect(screen.getByText("(BUSINESS_PROCESS_DEFINITION)")).toBeInTheDocument();
    expect(screen.queryByTestId(`rf__node-${email}`)).not.toBeInTheDocument();
  });
});

describe("результаты шагов бизнес-процесса", () => {
  it.each([
    ["SENT", ru["businessProcesses.emailAccepted"]],
    ["FAILED", ru["businessProcesses.emailFailed"]],
  ] as const)("показывает %s до обработки ответа исполнителем", async (status, label) => {
    const detail = runWithEmail(status, true);
    const server = appServer({
      "auth/me": canManage,
      "business-processes/runs/list": () => json({ items: [detail.run], total: 1 }),
      "business-processes/runs/detail": () => json(detail),
    });
    openApp("/business-processes/runs", server.fetch);

    const link = await screen.findByRole("link", { name: run.processName });
    expect(
      screen.queryByText(ru["businessProcesses.runStatus.waitingEmail"]),
    ).not.toBeInTheDocument();
    expect(screen.getByText(ru["businessProcesses.runStatus.emailInProgress"])).toBeInTheDocument();
    await userEvent.setup().click(link);

    await screen.findByRole("heading", { name: run.processName });
    expect(screen.getAllByText(ru["businessProcesses.emailResultPending"])).toHaveLength(2);
    expect(screen.getAllByText(label)).toHaveLength(2);
    expect(
      screen.queryByText(ru["businessProcesses.runStatus.waitingEmail"]),
    ).not.toBeInTheDocument();
    expect(screen.getByTestId(`rf__node-${task}`)).toHaveClass("opacity-60");
    expect(
      screen.queryByRole("button", { name: ru["businessProcesses.retryStep"] }),
    ).not.toBeInTheDocument();
  });

  it.each([true, false])(
    "открывает только уведомление получателя (доступ: %s)",
    async (visible) => {
      const notification = {
        id: id(21),
        title: "Проверьте абонемент",
        body: "<Анна> и семья",
        subject: { type: "none" },
        isRead: false,
        createdAt,
      };
      const detail = runWithEmail("SENT");
      const withNotification = BusinessProcessRunDetailResponseSchema.parse({
        ...detail,
        version: {
          ...detail.version,
          definition: {
            ...version.definition,
            nodes: version.definition.nodes.map((node) =>
              node.id === task
                ? {
                    id: task,
                    type: "notification_send",
                    recipient: { type: "issuer" },
                    title: [],
                    text: [],
                    next: end,
                  }
                : node,
            ),
          },
        },
        steps: detail.steps.map((step) =>
          step.nodeId === task
            ? { ...step, result: { ...blankResult, notificationId: notification.id } }
            : step,
        ),
      });
      const server = appServer({
        "auth/me": canManage,
        "notifications/mark-as-read": () => {
          notification.isRead = true;
          return empty();
        },
        "business-processes/runs/detail": () => json(withNotification),
        notifications: ({ query }) =>
          json({
            notifications: visible && query.get("id") === notification.id ? [notification] : [],
            unreadCount: visible ? 1 : 0,
          }),
      });
      openApp(`/business-processes/runs/${run.id}`, server.fetch);
      const link = await screen.findByRole("link", {
        name: ru["businessProcesses.openNotification"],
      });
      expect(link).toHaveAttribute("href", `/notifications/${notification.id}`);
      await userEvent.setup().click(link);

      if (visible) {
        expect(
          await screen.findByRole("heading", { name: notification.title }),
        ).toBeInTheDocument();
        expect(screen.getByText(notification.body)).toBeInTheDocument();
        await userEvent
          .setup()
          .click(screen.getByRole("button", { name: ru["notifications.markRead"] }));
        expect(server.to("notifications/mark-as-read")[0]?.body).toEqual({
          ids: [notification.id],
        });
        await waitFor(() => {
          expect(
            screen.queryByRole("button", { name: ru["notifications.markRead"] }),
          ).not.toBeInTheDocument();
        });
      } else {
        expect(await screen.findByText(ru["notifications.unavailable"])).toBeInTheDocument();
        expect(screen.queryByText(notification.body)).not.toBeInTheDocument();
      }
      expect(
        server.to("notifications").some(({ query }) => query.get("id") === notification.id),
      ).toBe(true);
    },
  );
});

describe("повтор отказавшего шага", () => {
  const path = `/business-processes/runs/${run.id}`;
  const retryLabel = ru["businessProcesses.retryStep"];

  it("отправляет один запрос и оставляет обе попытки в том же запуске", async () => {
    const failed = runWithEmail("FAILED");
    const pending = runWithEmail("PENDING");
    const restarted = BusinessProcessRunDetailResponseSchema.parse({
      ...pending,
      steps: pending.steps.map((step) =>
        step.nodeId === email
          ? {
              ...step,
              attempts: [
                ...failed.steps.flatMap((old) => old.attempts),
                ...step.attempts.map((attempt) => ({ ...attempt, attemptNumber: 2 })),
              ],
            }
          : step,
      ),
    });
    let release: (() => void) | undefined;
    const pendingResponse = new Promise<void>((resolve) => {
      release = resolve;
    });
    let detail = failed;
    const server = appServer({
      "auth/me": canManage,
      "business-processes/runs/detail": () => json(detail),
      "business-processes/runs/retry": () => empty(),
    });
    const { history } = openApp(path, async (input, init) => {
      const response = await server.fetch(input, init);
      if (new URL(input, "http://localhost").pathname === "/api/business-processes/runs/retry") {
        await pendingResponse;
      }
      return response;
    });
    const retry = await screen.findByRole("button", { name: retryLabel });

    fireEvent.click(retry);
    fireEvent.click(retry);
    await waitFor(() => {
      expect(retry).toBeDisabled();
    });
    expect(server.to("business-processes/runs/retry").map(({ body }) => body)).toEqual([
      BusinessProcessRetryRequestSchema.parse({ runId: run.id, lastFailureId: id(15) }),
    ]);

    detail = restarted;
    release?.();
    expect(await screen.findByText(/Попытка 2/)).toBeInTheDocument();
    expect(screen.getByText(/Попытка 1/)).toBeInTheDocument();
    expect(screen.getByText("(BUSINESS_PROCESS_EMAIL_SEND_FAILED)")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: retryLabel })).not.toBeInTheDocument();
    expect(history.location.href).toBe(path);
  });

  it("обновляет отказ после конфликта и передаёт новый идентификатор только после нажатия", async () => {
    let detail = runWithEmail("FAILED");
    const newFailureId = id(21);
    const user = userEvent.setup();
    const server = appServer({
      "auth/me": canManage,
      "business-processes/runs/detail": () => json(detail),
      "business-processes/runs/retry": ({ body }) => {
        const request = BusinessProcessRetryRequestSchema.parse(body);
        if (request.lastFailureId === newFailureId) {
          return empty();
        }
        detail = BusinessProcessRunDetailResponseSchema.parse({
          ...detail,
          steps: detail.steps.map((step) =>
            step.nodeId === email ? { ...step, lastFailureId: newFailureId } : step,
          ),
        });
        return json(
          ErrorResponseSchema.parse({
            code: "BUSINESS_PROCESS_FAILURE_CHANGED",
            message: "Отказ изменился",
            fields: null,
          }),
          400,
        );
      },
    });
    openApp(path, server.fetch);
    await user.click(await screen.findByRole("button", { name: retryLabel }));
    await waitFor(() => {
      expect(server.to("business-processes/runs/retry").map(({ body }) => body)).toEqual([
        { runId: run.id, lastFailureId: id(15) },
      ]);
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      ru["businessProcesses.retryConflict"],
    );
    expect(server.to("business-processes/runs/detail")).toHaveLength(2);
    expect(server.to("business-processes/runs/retry")).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: retryLabel }));
    expect(server.to("business-processes/runs/retry").map(({ body }) => body)).toEqual([
      { runId: run.id, lastFailureId: id(15) },
      { runId: run.id, lastFailureId: newFailureId },
    ]);
  });

  it("скрывает карточку после отзыва права у сотрудника с открытым запуском", async () => {
    let revoked = false;
    const denied = () =>
      json(
        ErrorResponseSchema.parse({
          code: "PERMISSION_DENIED",
          message: "Доступ запрещён",
          fields: null,
        }),
        400,
      );
    const server = appServer({
      "auth/me": () => (revoked ? json(session()) : canManage()),
      "business-processes/runs/detail": () => (revoked ? denied() : json(runWithEmail("FAILED"))),
      "business-processes/runs/retry": denied,
    });
    const user = userEvent.setup();
    openApp(path, server.fetch);
    const retry = await screen.findByRole("button", { name: retryLabel });
    revoked = true;
    await user.click(retry);
    await waitFor(() => {
      expect(server.to("business-processes/runs/retry")).toHaveLength(1);
    });

    expect(await screen.findByText(ru["businessProcesses.noAccess"])).toBeInTheDocument();
    await waitFor(() => {
      expect(
        screen.queryByRole("link", { name: ru["businessProcesses.title"] }),
      ).not.toBeInTheDocument();
    });
    expect(screen.queryByRole("heading", { name: run.processName })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: retryLabel })).not.toBeInTheDocument();
  });
});
