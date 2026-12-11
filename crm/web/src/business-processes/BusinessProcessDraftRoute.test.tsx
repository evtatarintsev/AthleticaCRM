import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { toast } from "sonner";
import {
  BusinessProcessDetailResponseSchema,
  BusinessProcessDraftSchema,
  BusinessProcessSaveDraftRequestSchema,
  ClientListRequestSchema,
  BusinessProcessPreviewRequestSchema,
  BusinessProcessPreviewResponseSchema,
  BusinessProcessValidateRequestSchema,
} from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp, session, type FakeHandler } from "@/test/app";
import { activeState, testMembership } from "@/test/memberships";

import { mockProcessEditorCanvas } from "./processEditorTestCanvas";

const id = "0199a0b2-7c3e-7000-8000-000000000003";
const start = "0199a0b2-7c3e-7000-8000-000000000004";
const end = "0199a0b2-7c3e-7000-8000-000000000005";
const version = "0199a0b2-7c3e-7000-8000-000000000006";
const oldProcess = "0199a0b2-7c3e-7000-8000-000000000007";
const newProcess = "0199a0b2-7c3e-7000-8000-000000000008";
const route = `/business-processes/${id}`;
const draft = BusinessProcessDraftSchema.parse({
  id,
  name: "Проверка срока",
  draftRevision: 7,
  definition: {
    schemaVersion: 1,
    eventType: "MembershipExpired",
    startNodeId: start,
    nodes: [{ id: start, type: "start", next: null }],
  },
  layout: {
    positions: { [start]: { x: 21, y: 42 } },
    viewport: { x: 10, y: 15, zoom: 1 },
  },
});

const activeVersion = {
  id: version,
  versionNumber: 2,
  publishedAt: "2026-12-10T12:00:00Z",
  processId: oldProcess,
  processName: "Действующая схема",
};
const detail = BusinessProcessDetailResponseSchema.parse({
  draft,
  latestVersion: null,
  hasUnpublishedChanges: true,
  bindingRevision: 12,
  activeVersion,
});
const publish = ru["businessProcesses.publish"];
const publishAndReplace = ru["businessProcesses.publishAndReplace"];
const save = ru["businessProcesses.saveDraft"];
const disable = ru["businessProcesses.disable"];
const endName = ru["businessProcesses.block.end"];
const paletteName = ru["businessProcesses.palette"];
const checkLabel = ru["businessProcesses.check"];

function block(name: string) {
  return within(screen.getByRole("application")).getByRole("button", { name });
}

async function addEnd(user: ReturnType<typeof userEvent.setup>) {
  const palette = await screen.findByRole("complementary", { name: paletteName });
  await user.click(within(palette).getByRole("button", { name: endName }));
}

const missingNext = {
  code: "BUSINESS_PROCESS_INCOMPLETE",
  scope: "node",
  target: { kind: "output", nodeId: start, output: "next" },
};
const processName = ru["businessProcesses.name"];

function workspace(
  handlers: Readonly<Record<string, FakeHandler>>,
  path = route,
  holdSecondCheck?: Promise<Response>,
  locale: "ru" | "en" = "ru",
) {
  const server = appServer({
    "auth/me": () =>
      json(session(undefined, undefined, undefined, ["CAN_MANAGE_BUSINESS_PROCESSES"])),
    "business-processes/list": () => json({ items: [], total: 0 }),
    "business-processes/detail": () => json(detail),
    "business-processes/editor-capabilities": ({ query }) =>
      json({
        events: ["MembershipExpired"],
        selectedEvent:
          query.get("eventType") === null
            ? null
            : {
                eventType: "MembershipExpired",
                nodeTypes: ["start", "end"],
                comparisonFields: [],
                textFields: [],
                taskAssignees: [],
                notificationRecipients: [],
                emailRecipients: [],
              },
      }),
    ...handlers,
  });
  const { history } = openApp(
    path,
    (url, init) => {
      const response = server.fetch(url, init);
      return url === "/api/business-processes/validate" &&
        server.to("business-processes/validate").length === 2 &&
        holdSecondCheck !== undefined
        ? holdSecondCheck
        : response;
    },
    undefined,
    locale,
  );
  return { server, history, user: userEvent.setup() };
}

function button(name: string) {
  return screen.getByRole("button", { name });
}

function businessError(code: string, message: string) {
  return json({ code, message, fields: null }, 400);
}

async function confirm(user: ReturnType<typeof userEvent.setup>, label: string, action = label) {
  await user.click(button(label));
  const dialog = await screen.findByRole("dialog");
  await user.click(within(dialog).getByRole("button", { name: action }));
}

beforeEach(mockProcessEditorCanvas);

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  Reflect.deleteProperty(SVGElement.prototype, "getBBox");
});

describe("жизненный цикл черновика бизнес-процесса", () => {
  it("отклоняет прямой вход без права до запроса черновика", async () => {
    const server = appServer({ "business-processes/detail": () => json(detail) });
    openApp(route, server.fetch);

    expect(await screen.findByText(ru["businessProcesses.noAccess"])).toBeInTheDocument();
    expect(server.to("business-processes/detail")).toHaveLength(0);
  });

  it("создаёт черновик, сохраняет незаполненный переход и показывает отказ публикации у узла", async () => {
    let saved = draft;
    const { user, history, server } = workspace(
      {
        "business-processes/create": () => json(draft),
        "business-processes/detail": () => json({ ...detail, draft: saved }),
        "business-processes/save-draft": ({ body }) => {
          const request = BusinessProcessSaveDraftRequestSchema.parse(body);
          saved = BusinessProcessDraftSchema.parse({ ...request, draftRevision: 8 });
          return json(saved);
        },
        "business-processes/publish": () =>
          json(
            {
              code: missingNext.code,
              message: `Узел ${start}. Заполните поле next`,
              fields: null,
              issues: [missingNext],
            },
            400,
          ),
        "business-processes/validate": () => json({ issues: [missingNext] }),
      },
      "/business-processes",
    );
    const create = ru["businessProcesses.createDraft"];
    await user.click(await screen.findByRole("button", { name: create }));
    const form = screen.getByRole("textbox", { name: processName }).closest("form");
    expect(form).not.toBeNull();
    if (form === null) {
      return;
    }
    await user.type(within(form).getByRole("textbox", { name: processName }), draft.name);
    await user.selectOptions(
      await screen.findByRole("combobox", { name: "Событие" }),
      "MembershipExpired",
    );
    await user.click(within(form).getByRole("button", { name: create }));

    await screen.findByRole("complementary", { name: paletteName });
    expect(history.location.pathname).toBe(route);
    expect(server.to("business-processes/create").map(({ body }) => body)).toEqual([
      { name: draft.name, eventType: "MembershipExpired" },
    ]);
    expect(
      await screen.findByText(/отключит действующий процесс «Действующая схема»/),
    ).toBeInTheDocument();
    expect(server.to("business-processes/publish")).toHaveLength(0);

    await addEnd(user);
    expect(button(publish)).toBeDisabled();
    await user.click(button(save));
    await waitFor(() => {
      expect(button(publish)).toBeEnabled();
    });
    expect(server.to("business-processes/publish")).toHaveLength(0);
    expect(saved.definition.nodes.map(({ type }) => type)).toEqual(["start", "end"]);
    expect(saved.definition.nodes[0]).toEqual({ id: start, type: "start", next: null });
    expect(saved.layout.positions[start]).toEqual({ x: 21, y: 42 });
    expect(server.to("business-processes/save-draft")[0]?.body).toMatchObject({
      expectedDraftRevision: 7,
    });

    await confirm(user, publish, publishAndReplace);
    const issue = await screen.findByRole("button", {
      name: /Перейти к исправлению:.*Переход не задан/,
    });
    await user.click(issue);
    await waitFor(() => {
      expect(screen.getByRole("button", { name: /Выбрать цель выхода/ })).toHaveFocus();
    });
    expect(
      screen.getByText(/отключит действующий процесс «Действующая схема»/),
    ).toBeInTheDocument();
    expect(server.to("business-processes/publish").map(({ body }) => body)).toEqual([
      { id, expectedDraftRevision: 8, expectedBindingRevision: 12 },
    ]);
  });

  it("устанавливает копию и требует нового подтверждения после конфликта замены", async () => {
    const installed = BusinessProcessDraftSchema.parse({
      ...draft,
      definition: {
        ...draft.definition,
        nodes: [
          { type: "start", id: start, next: end },
          { type: "end", id: end },
        ],
      },
    });
    let current = { ...detail, draft: installed };
    const { server, user, history } = workspace(
      {
        "business-processes/catalog": () =>
          json({
            templates: [
              {
                key: "expiry",
                revision: 1,
                name: "Пример из каталога",
                description: "Заканчивает обработку события",
                eventType: "MembershipExpired",
              },
            ],
          }),
        "business-processes/install-template": () => json(installed),
        "business-processes/detail": () => json(current),
        "business-processes/publish": () => {
          if (current.bindingRevision === 12) {
            current = BusinessProcessDetailResponseSchema.parse({
              ...current,
              bindingRevision: 13,
              activeVersion: {
                ...activeVersion,
                processId: newProcess,
                processName: "Новая схема",
              },
            });
            return businessError(
              "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT",
              "Назначение изменилось",
            );
          }
          return json({
            versionId: version,
            versionNumber: 1,
            draftRevision: 8,
            bindingRevision: 14,
          });
        },
        "business-processes/disable": () => json({ bindingRevision: 15 }),
      },
      "/business-processes",
    );
    await user.click(await screen.findByRole("button", { name: ru["businessProcesses.catalog"] }));
    expect(
      await screen.findByText("Заканчивает обработку события", { exact: false }),
    ).toBeVisible();
    await user.click(
      button(ru["businessProcesses.installNamedTemplate"].replace("{name}", "Пример из каталога")),
    );
    expect(await screen.findByRole("heading", { name: draft.name })).toBeInTheDocument();
    expect(history.location.pathname).toBe(route);
    expect(server.to("business-processes/install-template").map(({ body }) => body)).toEqual([
      { templateKey: "expiry" },
    ]);
    expect(server.to("business-processes/publish")).toHaveLength(0);

    await user.click(button(publish));
    const first = await screen.findByRole("dialog");
    expect(first).toHaveAccessibleDescription(
      /Текущий черновик «Проверка срока».*Абонемент истёк.*Действующая схема.*будет отключён.*Уже созданные запуски продолжатся/,
    );
    expect(within(first).getByRole("link", { name: activeVersion.processName })).toHaveAttribute(
      "href",
      `/business-processes/${oldProcess}`,
    );
    await user.click(within(first).getByRole("button", { name: ru["action.cancel"] }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(server.to("business-processes/publish")).toHaveLength(0);

    await confirm(user, publish, publishAndReplace);
    expect(await screen.findByText(ru["businessProcesses.publishConflict"])).toBeInTheDocument();
    expect(server.to("business-processes/publish")).toHaveLength(1);
    expect(screen.getByRole("textbox", { name: processName })).toHaveValue(draft.name);

    await user.click(button(publish));
    const second = await screen.findByRole("dialog");
    expect(second).toHaveAccessibleDescription(/Действующий процесс.*Новая схема.*будет отключён/);
    expect(within(second).getByRole("link", { name: "Новая схема" })).toHaveAttribute(
      "href",
      `/business-processes/${newProcess}`,
    );
    await user.click(within(second).getByRole("button", { name: publishAndReplace }));

    expect(await screen.findByText("Черновик · Активная версия 1")).toBeInTheDocument();
    expect(server.to("business-processes/publish").map(({ body }) => body)).toEqual([
      { id, expectedDraftRevision: 7, expectedBindingRevision: 12 },
      { id, expectedDraftRevision: 7, expectedBindingRevision: 13 },
    ]);
    await confirm(user, disable);
    expect(await screen.findByText("Черновик · Отключён")).toBeInTheDocument();
    expect(server.to("business-processes/disable").map(({ body }) => body)).toEqual([
      { id, expectedBindingRevision: 14 },
    ]);
  });

  it("различает одноимённые копии в диалоге, уведомлении и списке", async () => {
    const previous = {
      ...activeVersion,
      processName: draft.name,
      definition: {
        ...draft.definition,
        nodes: [
          { type: "start", id: start, next: end },
          { type: "end", id: end },
        ],
      },
      layout: draft.layout,
    };
    const publishedVersion = { ...previous, id: newProcess, versionNumber: 1, processId: id };
    let active = previous;
    let published = false;
    const notice = vi.spyOn(toast, "success");
    const { user, history, server } = workspace(
      {
        "business-processes/detail": ({ query }) => {
          const currentId = query.get("id");
          return json({
            ...detail,
            draft: { ...draft, id: currentId },
            latestVersion:
              currentId === oldProcess ? previous : published ? publishedVersion : null,
            hasUnpublishedChanges: currentId === id && !published,
            bindingRevision: published ? 13 : 12,
            activeVersion: active,
          });
        },
        "business-processes/list": () =>
          json({
            items: [
              {
                ...draft,
                id: oldProcess,
                eventType: "MembershipExpired",
                latestVersion: previous,
                isActive: !published,
                hasUnpublishedChanges: false,
              },
              {
                ...draft,
                eventType: "MembershipExpired",
                latestVersion: published ? publishedVersion : null,
                isActive: published,
                hasUnpublishedChanges: !published,
              },
            ],
            total: 2,
          }),
        "business-processes/publish": () => {
          active = publishedVersion;
          published = true;
          return json({
            versionId: newProcess,
            versionNumber: 1,
            draftRevision: 8,
            bindingRevision: 13,
          });
        },
      },
      "/business-processes",
    );
    const copies = () => screen.findAllByRole("link", { name: draft.name });
    const openDraft = async () => {
      const link = (await copies()).find((copy) => copy.getAttribute("href") === route);
      if (link === undefined) {
        throw new Error("Черновик не найден в списке");
      }
      await user.click(link);
      await user.click(await screen.findByRole("button", { name: publish }));
      return screen.findByRole("dialog");
    };
    const dialog = await openDraft();
    expect(dialog).toHaveAccessibleDescription(
      /Текущий черновик «Проверка срока».*Абонемент истёк.*Действующий процесс.*Проверка срока.*будет отключён/,
    );
    await user.click(within(dialog).getByRole("link", { name: draft.name }));
    expect(history.location.pathname).toBe(`/business-processes/${oldProcess}`);
    expect(await screen.findByText("Черновик · Активная версия 2")).toBeVisible();
    expect(server.to("business-processes/publish")).toHaveLength(0);
    const back = () =>
      within(screen.getByRole("main")).getByRole("link", {
        name: ru["businessProcesses.title"],
      });
    await user.click(back());

    const replacement = await openDraft();
    await user.click(within(replacement).getByRole("button", { name: publishAndReplace }));
    await waitFor(() => {
      expect(notice).toHaveBeenCalledWith(
        "Текущий процесс «Проверка срока» активирован. Ранее действовавший процесс «Проверка срока» отключён.",
      );
    });
    expect(server.to("business-processes/publish").map(({ body }) => body)).toEqual([
      { id, expectedDraftRevision: 7, expectedBindingRevision: 12 },
    ]);

    await user.click(button(publish));
    const ownVersion = await screen.findByRole("dialog");
    expect(ownVersion).toHaveAccessibleDescription(ru["businessProcesses.publishConfirm"]);
    expect(within(ownVersion).getByRole("button", { name: publish })).toBeVisible();
    expect(within(ownVersion).queryByRole("link")).toBeNull();
    await user.click(within(ownVersion).getByRole("button", { name: ru["action.cancel"] }));
    await user.click(back());
    const [oldCopy, newCopy] = await copies();
    expect(oldCopy).toHaveAttribute("href", `/business-processes/${oldProcess}`);
    expect(oldCopy?.closest("li")).toHaveTextContent("Отключён");
    expect(newCopy).toHaveAttribute("href", route);
    expect(newCopy?.closest("li")).toHaveTextContent("Активная версия 1");
  });

  it("объясняет замену и судьбу прежних запусков на английском", async () => {
    const { user } = workspace({}, route, undefined, "en");
    await user.click(await screen.findByRole("button", { name: "Publish" }));
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveAccessibleDescription(
      /The current draft “Проверка срока”.*Subscription expired.*The active process.*Действующая схема.*will be disabled.*Existing runs will continue using their original versions/,
    );
    expect(within(dialog).getByRole("button", { name: "Publish and replace" })).toBeVisible();
  });

  it("после конфликта сохраняет правки и позволяет повторить загрузку после 503", async () => {
    let current = detail;
    let reloadUnavailable = false;
    const { user, server } = workspace({
      "business-processes/detail": () => {
        if (reloadUnavailable) {
          reloadUnavailable = false;
          return json({}, 503);
        }
        return json(current);
      },
      "business-processes/save-draft": () => {
        reloadUnavailable = true;
        current = BusinessProcessDetailResponseSchema.parse({
          ...detail,
          draft: { ...draft, name: "Параллельная правка", draftRevision: 8 },
        });
        return businessError("BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT", "Черновик изменился");
      },
    });
    await screen.findByRole("complementary", { name: paletteName });
    const name = screen.getByRole("textbox", { name: processName });
    await user.clear(name);
    await user.type(name, "Моя схема");
    await addEnd(user);
    await user.click(button(save));

    expect(await screen.findByText(ru["businessProcesses.draftConflict"])).toBeInTheDocument();
    expect(name).toHaveValue("Моя схема");
    expect(block(endName)).toBeInTheDocument();
    expect(server.to("business-processes/publish")).toHaveLength(0);

    const reload = ru["businessProcesses.reloadDraft"];
    await confirm(user, reload);
    expect(await screen.findByText(ru["error.serviceUnavailable"])).toBeInTheDocument();
    expect(screen.getByText(ru["businessProcesses.draftConflict"])).toBeInTheDocument();
    expect(name).toHaveValue("Моя схема");
    expect(block(endName)).toBeInTheDocument();
    await waitFor(() => {
      expect(button(reload)).toBeEnabled();
    });

    await confirm(user, reload);
    await waitFor(() => {
      expect(name).toHaveValue("Параллельная правка");
    });
    expect(
      within(screen.getByRole("application")).queryByRole("button", { name: endName }),
    ).not.toBeInTheDocument();
    expect(screen.queryByText(ru["businessProcesses.draftConflict"])).not.toBeInTheDocument();
    expect(server.to("business-processes/save-draft")).toHaveLength(1);
  });

  it("сохраняет свои правки поверх подтверждённой серверной ревизии", async () => {
    let current = detail;
    const { user, server } = workspace({
      "business-processes/detail": () => json(current),
      "business-processes/save-draft": ({ body }) => {
        const request = BusinessProcessSaveDraftRequestSchema.parse(body);
        if (request.expectedDraftRevision !== 8) {
          current = { ...detail, draft: { ...draft, name: "Правки коллеги", draftRevision: 8 } };
          return businessError("BUSINESS_PROCESS_DRAFT_REVISION_CONFLICT", "Черновик изменился");
        }
        return json(BusinessProcessDraftSchema.parse({ ...request, draftRevision: 9 }));
      },
    });
    const name = await screen.findByRole("textbox", { name: processName });
    await user.clear(name);
    await user.type(name, "Мои правки");
    await user.click(button(save));
    const overwrite = ru["businessProcesses.overwriteDraft"];
    await screen.findByText(ru["businessProcesses.draftConflict"]);
    expect(button(save)).toBeDisabled();

    await confirm(user, overwrite);
    await waitFor(() => {
      expect(button(publish)).toBeEnabled();
    });
    expect(name).toHaveValue("Мои правки");
    expect(server.to("business-processes/save-draft")[1]?.body).toMatchObject({
      name: "Мои правки",
      expectedDraftRevision: 8,
    });
  });

  it("защищает несохранённые правки при уходе из редактора", async () => {
    const { user, history } = workspace({});
    const name = await screen.findByRole("textbox", { name: processName });
    await user.type(name, " 2");
    const back = screen.getAllByRole("link", { name: ru["businessProcesses.title"] }).at(-1);
    expect(back).toBeDefined();
    if (back === undefined) {
      return;
    }
    await user.click(back);
    const dialog = await screen.findByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: ru["action.cancel"] }));
    expect(history.location.pathname).toBe(route);
    expect(name).toHaveValue(`${draft.name} 2`);

    await user.click(back);
    await user.click(
      within(await screen.findByRole("dialog")).getByRole("button", {
        name: ru["businessProcesses.leaveDraft"],
      }),
    );
    await waitFor(() => {
      expect(history.location.pathname).toBe("/business-processes");
    });
  });

  it("блокирует изменение масштаба во время сохранения", async () => {
    const stream = new TransformStream<Uint8Array, Uint8Array>();
    let saved = draft;
    const { user, server } = workspace({
      "business-processes/save-draft": ({ body }) => {
        const request = BusinessProcessSaveDraftRequestSchema.parse(body);
        saved = BusinessProcessDraftSchema.parse({
          ...request,
          draftRevision: request.expectedDraftRevision + 1,
        });
        return request.expectedDraftRevision === draft.draftRevision
          ? new Response(stream.readable, { headers: { "Content-Type": "application/json" } })
          : json(saved);
      },
    });
    const name = await screen.findByRole("textbox", { name: processName });
    await user.type(name, " 2");
    await user.click(button(save));
    expect(button(save)).toBeDisabled();
    expect(server.to("business-processes/save-draft")[0]?.body).toMatchObject({
      expectedDraftRevision: 7,
      layout: { viewport: { zoom: 1 } },
    });

    expect(
      screen.queryByRole("button", { name: ru["businessProcesses.canvasZoomIn"] }),
    ).not.toBeInTheDocument();
    const writer = stream.writable.getWriter();
    await writer.write(new TextEncoder().encode(JSON.stringify(saved)));
    await writer.close();

    await waitFor(() => {
      expect(button(publish)).toBeEnabled();
    });
    expect(button(save)).toBeDisabled();
    await user.click(
      await screen.findByRole("button", { name: ru["businessProcesses.canvasZoomIn"] }),
    );
    await waitFor(() => {
      expect(button(save)).toBeEnabled();
    });
    await user.click(button(save));
    expect(server.to("business-processes/save-draft")[1]?.body).toMatchObject({
      expectedDraftRevision: 8,
      layout: { viewport: { zoom: 1.2 } },
    });
  });
});

it("показывает путь и параметры предпросмотра, а при смене примера показывает серверную ошибку", async () => {
  const client = {
    id: "0199a0b2-7c3e-7000-8000-000000000101",
    name: "Иван Смирнов",
    avatarId: null,
    birthday: null,
    gender: "MALE",
    groups: [],
    balance: { minorUnits: 0, currency: "RUB" },
    customFields: [],
    contacts: [],
    state: "ARCHIVED",
    memberships: [],
    unpaidSessions: 0,
    medicalCertificate: null,
    medicalCertificatePending: false,
  };
  const employee = {
    id: "0199a0b2-7c3e-7000-8000-000000000102",
    name: "Анна Петрова",
    avatarId: null,
    status: "ACTIVE",
    isOwner: false,
    lastSeenAt: null,
    online: false,
    joinedAt: "2026-12-10T12:00:00Z",
    roles: [],
    phoneNo: null,
    email: null,
  };
  const membership = testMembership({ state: activeState("2026-09-01", "2026-10-01") });
  const invalid = testMembership({
    id: "0199a0b2-7c3e-7000-8000-000000000103",
    name: membership.name,
    sessionsRemaining: 1,
    state: membership.state,
  });
  const duplicate = { ...membership, id: "0199a0b2-7c3e-7000-8000-000000000104" };
  const node = (index: number) => `0199a0b2-7c3e-7000-8000-00000000020${index.toString()}`;
  const text = (value: string) => [{ type: "text", text: value }];
  const recipient = { type: "issuer" };
  const definition = BusinessProcessDraftSchema.parse({
    ...draft,
    definition: {
      ...draft.definition,
      startNodeId: node(0),
      nodes: [
        { type: "start", id: node(0), next: node(1) },
        {
          type: "membership_extend",
          id: node(1),
          next: node(2),
          days: 7,
          reason: text("Пробное продление"),
        },
        {
          type: "condition",
          id: node(2),
          onTrue: node(3),
          onFalse: node(8),
          condition: {
            type: "compare",
            comparison: {
              field: "unlimited",
              operator: "eq",
              value: { type: "boolean", value: true },
            },
          },
        },
        {
          type: "task_create",
          id: node(3),
          next: node(4),
          title: text("Связаться с клиентом"),
          description: text("Уточнить расписание"),
          dueInDays: 2,
          assignee: recipient,
        },
        {
          type: "notification_send",
          id: node(4),
          next: node(5),
          title: text("Напоминание"),
          text: text("Проверьте расписание клиента"),
          recipient,
        },
        {
          type: "email_send",
          id: node(5),
          next: node(6),
          subject: text("Новый срок"),
          text: [{ type: "field", field: "membership_end_date" }],
          recipient: { type: "client_primary_email" },
        },
        { type: "membership_close", id: node(6), next: node(7) },
        { type: "end", id: node(7) },
        { type: "end", id: node(8) },
      ],
    },
  }).definition;
  const endDate = "2026-10-08";
  const dueDate = "2026-10-05T20:59:59Z";
  const closedOn = "2026-10-03";
  const result = BusinessProcessPreviewResponseSchema.parse({
    steps: [
      { nodeId: node(0), outcome: { type: "start" } },
      {
        nodeId: node(1),
        outcome: { type: "membership_extend", endDate, reason: "Пробное продление" },
      },
      {
        nodeId: node(2),
        outcome: {
          type: "condition",
          matched: true,
          comparisons: [
            {
              path: "condition.comparison",
              actual: { type: "boolean", value: true },
              matched: true,
            },
          ],
        },
      },
      {
        nodeId: node(3),
        outcome: {
          type: "task_create",
          clientId: client.id,
          title: "Связаться с клиентом",
          description: "Уточнить расписание",
          dueDate,
          assigneeId: employee.id,
        },
      },
      {
        nodeId: node(4),
        outcome: {
          type: "notification_send",
          employeeId: employee.id,
          title: "Напоминание",
          text: "Проверьте расписание клиента",
        },
      },
      {
        nodeId: node(5),
        outcome: {
          type: "email_send",
          to: ["ivan@example.test"],
          subject: "Новый срок",
          text: "8 октября 2026 г.",
        },
      },
      { nodeId: node(6), outcome: { type: "membership_close", closedOn } },
      { nodeId: node(7), outcome: { type: "end" } },
    ],
  });
  const error = "У клиента нет основного email";
  const { user, server } = workspace({
    "business-processes/detail": () => json({ ...detail, draft: { ...draft, definition } }),
    "clients/list": ({ body }) =>
      ClientListRequestSchema.parse(body).archived === true
        ? json({ clients: [client], total: 1 })
        : json({ clients: [], total: 0 }),
    "memberships/list": () => json({ memberships: [membership, invalid, duplicate] }),
    "employees/list": () => json({ employees: [employee], total: 1 }),
    "business-processes/validate": () => json({ issues: [] }),
    "business-processes/preview": ({ body }) =>
      BusinessProcessPreviewRequestSchema.parse(body).membershipId === membership.id
        ? json(result)
        : businessError("BUSINESS_PROCESS_RECIPIENT_UNAVAILABLE", error),
  });

  await waitFor(() => {
    expect(block(ru["businessProcesses.block.membershipExtend"])).toBeVisible();
  });
  await user.click(block(ru["businessProcesses.block.membershipExtend"]));
  const days = screen.getByRole("spinbutton", { name: ru["businessProcesses.extendDays"] });
  await user.clear(days);
  await user.type(days, "8");
  expect(button(save)).toBeEnabled();

  await user.click(button(checkLabel));
  await screen.findByText(ru["businessProcesses.valid"]);
  await user.click(button(ru["businessProcesses.preview"]));
  const dialog = screen.getByRole("dialog", { name: ru["businessProcesses.preview"] });
  expect(dialog).toHaveTextContent(ru["businessProcesses.previewHint"]);
  await user.click(
    within(dialog).getByRole("button", { name: ru["businessProcesses.previewClient"] }),
  );
  await user.click(screen.getByRole("checkbox", { name: ru["clients.view.archived"] }));
  await user.click(await screen.findByRole("button", { name: client.name }));
  const subscriptions = await within(dialog).findByRole("combobox", {
    name: ru["businessProcesses.previewSubscription"],
  });
  expect(server.to("memberships/list").map(({ body }) => body)).toEqual([{ clientId: client.id }]);
  const run = within(dialog).getByRole("button", { name: ru["businessProcesses.previewRun"] });
  expect(run).toBeDisabled();
  const choices = within(subscriptions);
  const remainingEight = choices.getAllByRole("option", { name: /Осталось 8 из 8/ });
  expect(remainingEight).toHaveLength(2);
  expect(remainingEight[0]).toHaveTextContent(membership.id);
  expect(remainingEight[1]).toHaveTextContent(duplicate.id);
  await user.selectOptions(
    subscriptions,
    choices.getByRole("option", { name: new RegExp(membership.id) }),
  );
  await user.click(run);
  const heading = await within(dialog).findByRole("heading", {
    name: ru["businessProcesses.previewPath"],
  });
  const path = heading.nextElementSibling;
  if (!(path instanceof HTMLElement)) {
    throw new Error("Путь не найден");
  }
  const steps = within(path)
    .getAllByRole("listitem")
    .filter((step) => within(step).queryByRole("heading") !== null);
  expect(steps.map((step) => within(step).getByRole("heading").textContent)).toEqual([
    "Абонемент истёк",
    "Продлить абонемент",
    "Условие",
    "Создать задачу",
    "Отправить внутреннее уведомление",
    "Отправить email",
    "Закрыть абонемент",
    "Завершение",
  ]);
  expect(path).toHaveTextContent("Выбрана ветка «Да»");
  expect(Array.from(path.querySelectorAll("time"), (date) => date.dateTime)).toEqual([
    endDate,
    dueDate,
    closedOn,
  ]);
  await waitFor(() => {
    expect(within(path).getAllByText(employee.name)).toHaveLength(2);
  });
  for (const value of [
    "Пробное продление",
    "Связаться с клиентом",
    "Уточнить расписание",
    "Напоминание",
    "Проверьте расписание клиента",
    "ivan@example.test",
    "Новый срок",
    "8 октября 2026 г.",
  ]) {
    expect(path).toHaveTextContent(value);
  }

  expect(path).toHaveTextContent("Безлимитный абонемент: фактически Да");
  await user.click(within(dialog).getByRole("button", { name: ru["action.close"] }));
  await user.clear(days);
  await user.type(days, "9");
  const again = button(ru["businessProcesses.previewAgain"]);
  await waitFor(() => {
    expect(again).toBeEnabled();
  });
  await user.click(again);
  const reopened = screen.getByRole("dialog", { name: ru["businessProcesses.preview"] });
  const retained = await within(reopened).findByRole("combobox", {
    name: ru["businessProcesses.previewSubscription"],
  });
  expect(retained).toHaveValue(membership.id);
  await within(reopened).findByRole("heading", { name: ru["businessProcesses.previewSummary"] });

  const remainingOne = within(retained).getByRole("option", { name: /Осталось 1 из 8/ });
  expect(remainingOne).not.toHaveTextContent(invalid.id);
  await user.selectOptions(retained, remainingOne);
  expect(within(reopened).queryByRole("list")).not.toBeInTheDocument();
  await user.click(
    within(reopened).getByRole("button", { name: ru["businessProcesses.previewRun"] }),
  );
  expect(await within(reopened).findByRole("alert")).toHaveTextContent(error);
  expect(within(reopened).queryByRole("list")).not.toBeInTheDocument();
  const editedDefinition = {
    ...definition,
    nodes: definition.nodes.map((block) =>
      block.type === "membership_extend" ? { ...block, days: 8 } : block,
    ),
  };
  const recheckedDefinition = {
    ...editedDefinition,
    nodes: editedDefinition.nodes.map((block) =>
      block.type === "membership_extend" ? { ...block, days: 9 } : block,
    ),
  };
  expect(server.to("business-processes/preview").map(({ body }) => body)).toEqual([
    { definition: editedDefinition, membershipId: membership.id },
    { definition: recheckedDefinition, membershipId: membership.id },
    { definition: recheckedDefinition, membershipId: invalid.id },
  ]);
  expect(server.to("business-processes/save-draft")).toHaveLength(0);
  expect(server.to("business-processes/publish")).toHaveLength(0);
});

it("автоматически центрирует проблемный блок, а ручное масштабирование меняет раскладку", async () => {
  const { user, server } = workspace({
    "business-processes/validate": () => json({ issues: [missingNext] }),
    "business-processes/save-draft": ({ body }) => {
      const { name, definition, layout } = BusinessProcessSaveDraftRequestSchema.parse(body);
      return json({ ...draft, name, definition, layout, draftRevision: 8 });
    },
  });
  await user.click(await screen.findByRole("button", { name: checkLabel }));
  expect(button(save)).toBeDisabled();
  await user.click(await screen.findByRole("button", { name: /Перейти к исправлению/ }));
  const outlet = screen.getByRole("button", { name: /Выбрать цель выхода/ });
  await waitFor(() => {
    expect(outlet).toHaveFocus();
  });
  expect(button(save)).toBeDisabled();
  expect(button(publish)).toBeEnabled();

  await user.click(button(ru["businessProcesses.canvasZoomIn"]));
  await waitFor(() => {
    expect(button(save)).toBeEnabled();
  });
  await user.click(button(save));
  await waitFor(() => {
    expect(button(save)).toBeDisabled();
  });
  const request = BusinessProcessSaveDraftRequestSchema.parse(
    server.to("business-processes/save-draft")[0]?.body,
  );
  expect(request.layout.viewport?.zoom).toBeCloseTo(1.2);
  expect(request.definition).toEqual(draft.definition);
});

it("переходит к нужному письму и выходу, а запоздалый ответ проверки не возвращает исправленные проблемы", async () => {
  const [first, second, gateway, unused] = [11, 12, 13, 14].map(
    (n) => `0199a0b2-7c3e-7000-8000-${String(n).padStart(12, "0")}`,
  );
  const recipient = { type: "client_primary_email" };
  const literal = [{ type: "text", text: "Готово" }];
  const definition = BusinessProcessDraftSchema.parse({
    ...draft,
    definition: {
      ...draft.definition,
      nodes: [
        { type: "start", id: start, next: gateway },
        {
          type: "condition",
          id: gateway,
          onTrue: first,
          onFalse: null,
          condition: {
            type: "compare",
            comparison: {
              field: "remaining_sessions",
              operator: "eq",
              value: { type: "number", value: 0 },
            },
          },
        },
        { type: "email_send", id: first, next: second, recipient, subject: literal, text: literal },
        {
          type: "email_send",
          id: second,
          next: end,
          recipient: null,
          subject: null,
          text: literal,
        },
        { type: "end", id: end },
        { type: "end", id: unused },
      ],
    },
  }).definition;
  const recipientIssue = {
    code: "BUSINESS_PROCESS_INCOMPLETE",
    scope: "node",
    target: { kind: "field", nodeId: second, path: "recipient" },
  };
  const subjectIssue = { ...recipientIssue, target: { ...recipientIssue.target, path: "subject" } };
  const branchIssue = {
    ...missingNext,
    target: { kind: "output", nodeId: gateway, output: "onFalse" },
  };
  const unreachable = {
    code: "BUSINESS_PROCESS_UNREACHABLE",
    scope: "node",
    target: { kind: "node", nodeId: unused },
  };
  let resolveDelayed: ((response: Response) => void) | undefined;
  const delayed = new Promise<Response>((resolve) => {
    resolveDelayed = resolve;
  });
  const { user, server } = workspace(
    {
      "business-processes/detail": () => json({ ...detail, draft: { ...draft, definition } }),
      "business-processes/editor-capabilities": () =>
        json({
          events: ["MembershipExpired"],
          selectedEvent: {
            eventType: "MembershipExpired",
            nodeTypes: ["start", "end", "condition", "email_send"],
            comparisonFields: [
              { field: "remaining_sessions", valueType: "number", operators: ["eq"] },
            ],
            textFields: [],
            taskAssignees: [],
            notificationRecipients: [],
            emailRecipients: ["client_primary_email"],
          },
        }),
      "business-processes/validate": ({ body }) => {
        const current = BusinessProcessValidateRequestSchema.parse(body).definition;
        const email = current.nodes.find(
          (node) => node.id === second && node.type === "email_send",
        );
        if (email?.type !== "email_send") {
          throw new Error("Письмо отсутствует");
        }
        return json({
          issues: [
            ...(email.recipient == null ? [recipientIssue] : []),
            ...(email.subject == null ? [subjectIssue] : []),
            branchIssue,
            unreachable,
          ],
        });
      },
    },
    route,
    delayed,
  );
  await user.click(await screen.findByRole("button", { name: checkLabel }));
  expect(await screen.findByText("Найдено проблем: 4")).toBeInTheDocument();
  await user.click(
    screen.getByRole("button", { name: /Перейти к исправлению:.*Переход не задан/ }),
  );
  await waitFor(() => {
    expect(screen.getByRole("button", { name: /Выбрать цель выхода «Нет»/ })).toHaveFocus();
  });
  const endings = screen.getAllByLabelText(/^Завершение$/, { selector: ".react-flow__node" });
  expect(endings[1]?.querySelector(".rounded-full")).toHaveClass("outline-destructive");
  await user.click(
    screen.getByRole("button", { name: /Перейти к исправлению:.*Выберите, кому отправить письмо/ }),
  );
  const to = await screen.findByRole("combobox", { name: ru["businessProcesses.recipient"] });
  await waitFor(() => {
    expect(to).toHaveFocus();
  });
  expect(to).toHaveValue("");
  await user.selectOptions(to, "client_primary_email");
  await waitFor(() => {
    expect(server.to("business-processes/validate")).toHaveLength(2);
  });
  expect(screen.getByRole("button", { name: ru["businessProcesses.preview"] })).toBeDisabled();
  await user.type(
    screen.getByRole("textbox", { name: ru["businessProcesses.emailSubject"] }),
    "Тема",
  );
  expect(await screen.findByText("Найдено проблем: 2")).toBeInTheDocument();
  resolveDelayed?.(json({ issues: [subjectIssue, branchIssue, unreachable] }));
  await waitFor(() => {
    expect(screen.queryByText(/Укажите тему письма/)).not.toBeInTheDocument();
    expect(screen.getByText("Найдено проблем: 2")).toBeInTheDocument();
  });
});
