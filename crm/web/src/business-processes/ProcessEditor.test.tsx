import { QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createApiClient } from "@/api/client";
import {
  BranchIdSchema,
  BusinessProcessDraftSchema,
  BusinessProcessSaveDraftRequestSchema,
  EmployeeIdSchema,
  EmployeeListItemSchema,
  type EmployeeListItem,
} from "@/api/generated/contracts";
import { I18nProvider } from "@/i18n/I18nProvider";
import { ru } from "@/i18n/ru";
import { createQueryClient } from "@/query/queries";
import { center, fakeServer, json } from "@/test/app";
import { ProcessEditor } from "./ProcessEditor";
import { blockLabels } from "./processEditorLabels";
import { toProcessCanvas } from "./processCanvas";
import {
  MAX_COMPARISONS,
  MAX_NODES,
  MAX_TEXT_CHARS,
  saveProcessCanvas,
} from "./processEditorGraph";

import { mockProcessEditorCanvas } from "./processEditorTestCanvas";

const startId = "0199a0b2-7c3e-7000-8000-000000000001";
const closeId = "0199a0b2-7c3e-7000-8000-000000000004";
const endId = "0199a0b2-7c3e-7000-8000-000000000005";
const anna = EmployeeListItemSchema.parse({
  id: "0199a0b2-7c3e-7000-8000-000000000002",
  name: "Анна",
  avatarId: null,
  status: "ACTIVE",
  isOwner: false,
  lastSeenAt: null,
  online: false,
  joinedAt: "2026-12-10T12:00:00Z",
  roles: [],
  phoneNo: null,
  email: null,
});
const draft = BusinessProcessDraftSchema.parse({
  id: "0199a0b2-7c3e-7000-8000-000000000003",
  name: "Проверка остатка",
  draftRevision: 7,
  definition: {
    schemaVersion: 1,
    eventType: "MembershipExpired",
    startNodeId: startId,
    nodes: [{ id: startId, type: "start", next: null }],
  },
  layout: { positions: { [startId]: { x: 10, y: 30 } }, viewport: null },
});
const chain = BusinessProcessDraftSchema.parse({
  ...draft,
  definition: {
    ...draft.definition,
    nodes: [
      { id: startId, type: "start", next: closeId },
      { id: closeId, type: "membership_close", next: endId },
      { id: endId, type: "end" },
    ],
  },
});
const capabilities = {
  events: ["MembershipExpired"],
  selectedEvent: {
    eventType: "MembershipExpired",
    nodeTypes: [
      "start",
      "condition",
      "membership_close",
      "membership_extend",
      "task_create",
      "notification_send",
      "email_send",
      "end",
    ],
    comparisonFields: [
      { field: "remaining_sessions", valueType: "number", operators: ["eq", "gt"] },
      { field: "unlimited", valueType: "boolean", operators: ["eq"] },
      { field: "membership_state", valueType: "membership_state", operators: ["eq"] },
    ],
    textFields: ["client_name", "membership_end_date"],
    taskAssignees: ["unassigned", "employee", "issuer"],
    notificationRecipients: ["employee", "issuer"],
    emailRecipients: ["client_primary_email", "issuer"],
  },
};
const branchId = BranchIdSchema.parse(center.id);
const saveLabel = ru["businessProcesses.saveDraft"];
const startName = ru["businessProcesses.event.membershipExpired"];
const endName = ru["businessProcesses.block.end"];
const conditionName = ru["businessProcesses.block.condition"];
const closeName = ru["businessProcesses.block.membershipClose"];
const next = ru["businessProcesses.nextBlock"];
const yes = ru["businessProcesses.condition.yes"];
const no = ru["businessProcesses.condition.no"];

function palette() {
  return within(screen.getByRole("complementary", { name: ru["businessProcesses.palette"] }));
}

function portCommand(
  command: "addAtOutput" | "chooseTarget" | "edge" | "removeEdgeNamed" | "resetOutput",
  name: string,
  branch: string,
) {
  return button(
    ru[`businessProcesses.${command}`].replace("{name}", name).replace("{branch}", branch),
  );
}

function arrow(name: string, branch: string) {
  return screen.getByRole("group", {
    name: ru["businessProcesses.edge"].replace("{name}", name).replace("{branch}", branch),
  });
}

function target(name: string) {
  return button(ru["businessProcesses.target"].replace("{name}", name));
}

function card(name: string) {
  return within(
    screen.getByLabelText(new RegExp(`^${name}($|\\.)`), { selector: ".react-flow__node" }),
  );
}

function select(name: string) {
  return screen.getByRole("combobox", { name });
}

async function choose(user: ReturnType<typeof userEvent.setup>, select: HTMLElement, name: string) {
  await user.selectOptions(select, within(select).getByRole("option", { name }));
}

function button(name: string) {
  return screen.getByRole("button", { name });
}

function removeBlockName(name: string) {
  return ru["businessProcesses.removeBlockNamed"].replace("{name}", name);
}

function textbox(name: string) {
  return screen.getByRole("textbox", { name });
}

function openEditor(
  initial = draft,
  offered = capabilities,
  employees: readonly EmployeeListItem[] = [anna],
  disabled = false,
) {
  const server = fakeServer({
    "business-processes/editor-capabilities": () => json(offered),
    "employees/list": () => json({ employees, total: employees.length }),
    "business-processes/save-draft": ({ body }) => {
      const request = BusinessProcessSaveDraftRequestSchema.parse(body);
      return json({
        id: request.id,
        name: request.name,
        definition: request.definition,
        layout: request.layout,
        draftRevision: request.expectedDraftRevision + 1,
      });
    },
  });
  const api = createApiClient({
    fetch: server.fetch,
    language: () => "ru",
    onSessionExpired: () => undefined,
    reportContractViolation: () => undefined,
  });

  const savedRevisions: number[] = [];

  function Harness() {
    const [canvas, setCanvas] = useState(() => toProcessCanvas(initial.definition, initial.layout));
    return (
      <>
        <ProcessEditor
          api={api}
          branchId={branchId}
          canvas={canvas}
          onChange={setCanvas}
          disabled={disabled}
        />
        <button
          type="button"
          onClick={() => {
            void saveProcessCanvas(api, initial, canvas).then((result) => {
              if (result.ok) {
                savedRevisions.push(result.value.draftRevision);
              }
            });
          }}
        >
          {saveLabel}
        </button>
      </>
    );
  }
  const view = render(
    <I18nProvider initialLocale="ru">
      <QueryClientProvider client={createQueryClient()}>
        <Harness />
      </QueryClientProvider>
    </I18nProvider>,
  );
  const user = userEvent.setup();
  return {
    user,
    close: view.unmount,
    async add(type: keyof typeof blockLabels) {
      await screen.findByRole("complementary", { name: ru["businessProcesses.palette"] });
      await user.click(palette().getByRole("button", { name: ru[blockLabels[type]] }));
    },
    async save() {
      const before = server.to("business-processes/save-draft").length;
      await user.click(button(saveLabel));
      await waitFor(() => {
        expect(savedRevisions).toHaveLength(before + 1);
        expect(savedRevisions.at(-1)).toBe(initial.draftRevision + 1);
      });
      return BusinessProcessSaveDraftRequestSchema.parse(
        server.to("business-processes/save-draft").at(-1)?.body,
      );
    },
    server,
  };
}

beforeEach(mockProcessEditorCanvas);

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  Reflect.deleteProperty(SVGElement.prototype, "getBBox");
});

describe("редактор блоков бизнес-процесса", () => {
  it("показывает ошибку вложенного сравнения на соединённом шлюзе до её исправления", async () => {
    const gatewayId = "0199a0b2-7c3e-7000-8000-000000000033";
    const endId = "0199a0b2-7c3e-7000-8000-000000000034";
    const initial = BusinessProcessDraftSchema.parse({
      ...draft,
      definition: {
        ...draft.definition,
        nodes: [
          { type: "start", id: startId, next: gatewayId },
          {
            type: "condition",
            id: gatewayId,
            onTrue: endId,
            onFalse: endId,
            condition: {
              type: "all",
              conditions: [
                {
                  type: "any",
                  conditions: [
                    {
                      type: "compare",
                      comparison: {
                        field: "remaining_sessions",
                        operator: "eq",
                        value: { type: "boolean", value: false },
                      },
                    },
                  ],
                },
              ],
            },
          },
          { type: "end", id: endId },
        ],
      },
    });
    const { user } = openEditor(initial);
    const invalidLabel = "Условие. " + ru["businessProcesses.condition.invalidComparison"];
    const invalidCard = await screen.findByLabelText(invalidLabel);
    expect(invalidCard.querySelector("[data-process-node]")).toHaveClass("outline-destructive");

    await user.click(card(conditionName).getByRole("button", { name: conditionName }));
    expect(screen.getByRole("alert")).toHaveTextContent(
      ru["businessProcesses.condition.invalidComparison"],
    );
    await user.click(card(startName).getByRole("button", { name: startName }));
    expect(invalidCard.querySelector("[data-process-node]")).toHaveClass("outline-destructive");

    await user.click(card(conditionName).getByRole("button", { name: conditionName }));
    fireEvent.change(
      screen.getByRole("spinbutton", { name: ru["businessProcesses.condition.value"] }),
      { target: { value: "0" } },
    );
    expect(screen.queryByLabelText(invalidLabel)).not.toBeInTheDocument();
    expect(invalidCard.querySelector("[data-process-node]")).not.toHaveClass("outline-destructive");
  });

  it("различает одноимённых сотрудников и сохраняет ID выбранного исполнителя", async () => {
    const first = { ...anna, email: "anna@example.com" };
    const second = {
      ...anna,
      id: EmployeeIdSchema.parse("0199a0b2-7c3e-7000-8000-000000000043"),
      email: "anna2@example.com",
    };
    const editor = openEditor(draft, capabilities, [first, second]);
    await editor.add("task_create");
    await editor.user.selectOptions(select(ru["businessProcesses.taskAssignee"]), "employee");
    await screen.findByRole("option", { name: "Анна · anna@example.com" });
    await choose(
      editor.user,
      select(ru["businessProcesses.recipient.employee"]),
      "Анна · anna2@example.com",
    );

    expect((await editor.save()).definition.nodes[1]).toMatchObject({
      assignee: { type: "employee", employeeId: second.id },
    });
  });

  it("показывает группы, выбор блока и защищённый старт нового черновика", async () => {
    const { user, server } = openEditor();
    await screen.findByRole("button", { name: startName });
    expect(palette().getByRole("group", { name: "События" })).toHaveTextContent(endName);
    expect(palette().getByRole("group", { name: "Условия" })).toHaveTextContent(conditionName);
    expect(
      within(palette().getByRole("group", { name: "Действия" })).getAllByRole("button"),
    ).toHaveLength(5);
    expect(screen.getAllByRole("button", { name: startName })).toHaveLength(1);
    expect(server.to("business-processes/editor-capabilities")[0]?.query.get("eventType")).toBe(
      "MembershipExpired",
    );
    await user.click(button(startName));
    expect(
      screen.queryByRole("button", { name: ru["businessProcesses.removeBlock"] }),
    ).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: removeBlockName(startName) })).toBeNull();
    await user.click(palette().getByRole("button", { name: endName }));
    expect(screen.getByText(ru["businessProcesses.endHint"])).toBeInTheDocument();
  });

  it("удаляет блок и его переходы с канвы и возвращает фокус на схему", async () => {
    const editor = openEditor(chain);
    const { user } = editor;
    await screen.findByRole("button", { name: closeName });
    const wrapper = card(closeName);
    await user.click(wrapper.getByRole("button", { name: closeName }));
    const remove = wrapper.getByRole("button", { name: removeBlockName(closeName) });
    expect(remove).toHaveAttribute("title", ru["businessProcesses.removeBlock"]);
    await user.tab();
    expect(remove).toHaveFocus();
    await user.keyboard(" ");

    expect(screen.getByRole("group", { name: ru["businessProcesses.editorCanvas"] })).toHaveFocus();
    expect(screen.queryByRole("group", { name: /Переход из блока/ })).toBeNull();
    expect((await editor.save()).definition.nodes).toEqual([
      { id: startId, type: "start", next: null },
      { id: endId, type: "end" },
    ]);
  });

  it("защищает старт и разрешает удаление лишнего старта после назначения основного", async () => {
    const extraId = "0199a0b2-7c3e-7000-8000-000000000006";
    const editor = openEditor(
      BusinessProcessDraftSchema.parse({
        ...chain,
        definition: {
          ...chain.definition,
          startNodeId: null,
          nodes: [...chain.definition.nodes, { id: extraId, type: "start", next: endId }],
        },
      }),
    );
    const { user } = editor;
    const [main, extra] = await screen.findAllByRole("button", { name: startName });
    if (main === undefined || extra === undefined) {
      throw new Error("Не найдены оба старта");
    }
    const mainCard = within(screen.getByTestId(`rf__node-${startId}`));
    await user.click(main);
    expect(screen.queryByRole("button", { name: removeBlockName(startName) })).toBeNull();
    await user.click(mainCard.getByRole("button", { name: ru["businessProcesses.assignStart"] }));
    expect(screen.queryByRole("button", { name: removeBlockName(startName) })).toBeNull();
    await user.click(extra);
    await user.click(button(removeBlockName(startName)));
    const { definition } = await editor.save();
    expect(definition.startNodeId).toBe(startId);
    expect(definition.nodes).toEqual(chain.definition.nodes);
  });

  it("отменяет добавление к удалённому выходу и добавляет отдельный блок из палитры", async () => {
    const editor = openEditor(chain);
    const { user } = editor;
    const close = within(await screen.findByTestId(`rf__node-${closeId}`)).getByRole("button", {
      name: closeName,
    });
    await user.click(portCommand("edge", closeName, next));
    await user.click(button(ru["businessProcesses.removeEdge"]));
    await user.click(close);
    await user.click(portCommand("addAtOutput", closeName, next));
    expect(palette().getByRole("button", { name: endName })).toHaveFocus();
    await user.click(button(removeBlockName(closeName)));
    await editor.add("end");
    expect((await editor.save()).definition.nodes).toMatchObject([
      { id: startId, type: "start", next: null },
      { id: endId, type: "end" },
      { type: "end" },
    ]);
  });

  it("удаляет обычный переход с клавиатуры и завершает выбор новой цели", async () => {
    const editor = openEditor(chain);
    const { user } = editor;
    await screen.findByRole("button", { name: closeName });
    arrow(closeName, next).focus();
    await user.keyboard("{Enter}");
    const remove = portCommand("removeEdgeNamed", closeName, next);
    expect(remove).toHaveAttribute("title", ru["businessProcesses.removeEdge"]);
    await user.tab();
    expect(remove).toHaveFocus();
    await user.click(button(ru["businessProcesses.redirect"]));
    expect(target(endName)).toBeInTheDocument();
    remove.focus();
    await user.keyboard("{Enter}");

    await waitFor(() => {
      expect(portCommand("chooseTarget", closeName, next)).toHaveFocus();
    });
    expect(portCommand("addAtOutput", closeName, next)).toBeEnabled();
    await user.click(card(endName).getByRole("button", { name: endName }));
    expect(screen.getByText(ru["businessProcesses.endHint"])).toBeInTheDocument();
    expect((await editor.save()).definition.nodes[1]).toMatchObject({ id: closeId, next: null });
  });

  it("не показывает иконки удаления на схеме только для чтения", async () => {
    const { user } = openEditor(chain, capabilities, [anna], true);
    const close = within(await screen.findByTestId(`rf__node-${closeId}`));
    await user.click(close.getByRole("button", { name: closeName }));
    expect(screen.queryByRole("button", { name: removeBlockName(closeName) })).toBeNull();
    const label = ru["businessProcesses.edge"]
      .replace("{name}", closeName)
      .replace("{branch}", next);
    fireEvent.click(screen.getByLabelText(label, { selector: ".react-flow__edge" }));
    expect(screen.queryByRole("button", { name: /Удалить переход/ })).toBeNull();
  });

  it("добавляет блок к выбранной ветке и редактирует две связи к одному концу", async () => {
    const editor = openEditor();
    const { user } = editor;
    await screen.findByRole("button", { name: startName });
    portCommand("addAtOutput", startName, next).focus();
    await user.keyboard("{Enter}");
    expect(palette().getByRole("button", { name: endName })).toHaveFocus();
    palette().getByRole("button", { name: conditionName }).focus();
    await user.keyboard("{Enter}");

    await user.click(portCommand("addAtOutput", conditionName, no));
    await editor.add("end");
    await user.click(portCommand("addAtOutput", conditionName, yes));
    await editor.add("membership_close");
    await user.click(portCommand("chooseTarget", closeName, next));
    await user.click(target(endName));

    const saved = await editor.save();
    const [start, gateway, end, close] = saved.definition.nodes;
    expect(start).toMatchObject({ id: startId, next: gateway?.id });
    expect(gateway).toMatchObject({ onTrue: close?.id, onFalse: end?.id });
    expect(close).toMatchObject({ next: end?.id });
    expect(saved.layout.positions[startId]).toEqual({ x: 10, y: 30 });

    arrow(closeName, next).focus();
    await user.keyboard("{Enter}");
    const redirect = button(ru["businessProcesses.redirect"]);
    await user.click(redirect);
    await user.click(target(conditionName));
    expect(screen.getByRole("alert")).toHaveTextContent(ru["businessProcesses.invalidTarget"]);
    await user.keyboard("{Escape}");
    expect(redirect).toHaveFocus();
    expect((await editor.save()).definition).toEqual(saved.definition);

    arrow(conditionName, yes).focus();
    await user.keyboard("{Enter}");
    await user.click(redirect);
    target(endName).focus();
    await user.keyboard("{Enter}");
    for (const branch of [yes, no]) {
      expect(arrow(conditionName, branch)).toHaveTextContent(branch);
      expect(arrow(conditionName, branch).querySelector("path[marker-end]")).toBeInTheDocument();
    }
    expect((await editor.save()).definition.nodes[1]).toMatchObject({
      onTrue: end?.id,
      onFalse: end?.id,
    });
    arrow(conditionName, yes).focus();
    await user.keyboard("{Enter}{Escape}{Delete}");
    expect(arrow(conditionName, yes)).not.toHaveClass("selected");
    expect((await editor.save()).definition.nodes[1]).toMatchObject({
      onTrue: end?.id,
      onFalse: end?.id,
    });

    arrow(conditionName, yes).focus();
    await user.keyboard("{Enter}{Delete}");
    await waitFor(() => {
      expect(portCommand("addAtOutput", conditionName, yes)).toBeEnabled();
    });
    expect((await editor.save()).definition.nodes[1]).toMatchObject({
      onTrue: null,
      onFalse: end?.id,
    });
    await user.click(portCommand("chooseTarget", conditionName, yes));
    await user.click(target(endName));
    await user.click(portCommand("edge", conditionName, no));
    await user.click(portCommand("removeEdgeNamed", conditionName, no));
    expect(arrow(conditionName, yes)).toHaveTextContent(yes);
    expect((await editor.save()).definition.nodes[1]).toMatchObject({
      onTrue: end?.id,
      onFalse: null,
    });
  });

  it.each(["all", "any"])(
    "обновляет карточки после изменения условия %s и задачи",
    async (mode) => {
      const editor = openEditor();
      const { user } = editor;
      await editor.add("condition");
      await user.selectOptions(select(ru["businessProcesses.condition.groupMode"]), mode);
      await user.click(button(ru["businessProcesses.condition.addComparison"]));
      await user.selectOptions(
        select(ru["businessProcesses.condition.field"]),
        "remaining_sessions",
      );
      await user.selectOptions(select(ru["businessProcesses.condition.operator"]), "eq");
      const value = screen.getByRole("spinbutton", {
        name: ru["businessProcesses.condition.value"],
      });
      await user.type(value, "0");
      expect(card(conditionName).getByText("Остаток занятий Равно 0")).toBeInTheDocument();
      await user.clear(value);
      await user.type(value, "2");
      expect(card(conditionName).getByText("Остаток занятий Равно 2")).toBeInTheDocument();
      await editor.add("task_create");
      await user.selectOptions(select(ru["businessProcesses.taskAssignee"]), "unassigned");
      const due = screen.getByRole("spinbutton", { name: ru["businessProcesses.taskDueDays"] });
      await user.type(due, "2");
      expect(
        card(ru["businessProcesses.block.taskCreate"]).getByText(/Без исполнителя.*2/),
      ).toBeInTheDocument();
      await user.clear(due);
      await user.type(due, "3");
      expect(
        card(ru["businessProcesses.block.taskCreate"]).getByText(/Без исполнителя.*3/),
      ).toBeInTheDocument();
    },
  );

  it("настраивает условие типизированными полями и операторами из реестра", async () => {
    const editor = openEditor();
    const { user } = editor;
    await editor.add("condition");
    await user.selectOptions(select(ru["businessProcesses.condition.groupMode"]), "any");
    await user.click(button(ru["businessProcesses.condition.addComparison"]));
    await user.selectOptions(select(ru["businessProcesses.condition.field"]), "remaining_sessions");
    const operator = select(ru["businessProcesses.condition.operator"]);
    expect(
      within(operator).queryByRole("option", {
        name: ru["businessProcesses.condition.operator.lt"],
      }),
    ).not.toBeInTheDocument();
    expect(
      within(select(ru["businessProcesses.condition.field"])).queryByRole("option", {
        name: ru["businessProcesses.condition.field.freezeState"],
      }),
    ).not.toBeInTheDocument();
    await user.selectOptions(operator, "eq");
    const value = screen.getByRole("spinbutton", { name: ru["businessProcesses.condition.value"] });
    await user.type(value, "-1");
    expect(value).toHaveAttribute("aria-invalid", "true");
    await user.clear(value);
    await user.type(value, "0");
    await user.click(button(ru["businessProcesses.condition.addGroup"]));
    const nested = within(screen.getByRole("group", { name: "Группа 2" }));
    await user.click(
      nested.getByRole("button", { name: ru["businessProcesses.condition.addComparison"] }),
    );
    await user.selectOptions(
      nested.getByRole("combobox", { name: ru["businessProcesses.condition.field"] }),
      "unlimited",
    );
    await user.selectOptions(
      nested.getByRole("combobox", { name: ru["businessProcesses.condition.operator"] }),
      "eq",
    );
    await user.selectOptions(
      nested.getByRole("combobox", { name: ru["businessProcesses.condition.value"] }),
      "false",
    );

    const saved = await editor.save();
    expect(saved.definition.nodes[1]).toMatchObject({
      type: "condition",
      condition: {
        type: "any",
        conditions: [
          {
            type: "compare",
            comparison: {
              field: "remaining_sessions",
              operator: "eq",
              value: { type: "number", value: 0 },
            },
          },
          {
            type: "all",
            conditions: [
              {
                type: "compare",
                comparison: {
                  field: "unlimited",
                  operator: "eq",
                  value: { type: "boolean", value: false },
                },
              },
            ],
          },
        ],
      },
    });
  });

  it("сохраняет отдельные настройки продления, задачи, уведомления и email", async () => {
    const editor = openEditor();
    const { user } = editor;
    await editor.add("membership_extend");
    await user.type(
      screen.getByRole("spinbutton", { name: ru["businessProcesses.extendDays"] }),
      "5",
    );
    expect(screen.getByText(ru["businessProcesses.extendDaysHint"])).toBeInTheDocument();
    fireEvent.change(textbox(ru["businessProcesses.extendReason"]), {
      target: { value: "Каникулы" },
    });
    await editor.add("task_create");
    fireEvent.change(textbox(ru["businessProcesses.taskTitle"]), {
      target: { value: "Проверить" },
    });
    fireEvent.change(textbox(ru["businessProcesses.taskDescription"]), {
      target: { value: "Клиент: " },
    });
    const insert = select("Вставить подстановку в поле «Описание задачи»");
    expect(
      within(insert).queryByRole("option", {
        name: ru["businessProcesses.placeholder.membershipName"],
      }),
    ).not.toBeInTheDocument();
    await user.selectOptions(insert, "client_name");
    expect(
      screen.getByRole("button", { name: "Удалить подстановку «Имя клиента»" }),
    ).toBeInTheDocument();
    await user.type(
      screen.getByRole("spinbutton", { name: ru["businessProcesses.taskDueDays"] }),
      "3",
    );
    const assignee = select(ru["businessProcesses.taskAssignee"]);
    expect(
      within(assignee).queryByRole("option", { name: /ответственн.*за клиента/i }),
    ).not.toBeInTheDocument();
    await user.selectOptions(assignee, "unassigned");
    expect(
      screen.queryByRole("combobox", { name: ru["businessProcesses.recipient.employee"] }),
    ).not.toBeInTheDocument();
    await editor.add("notification_send");
    await user.selectOptions(select(ru["businessProcesses.recipient"]), "employee");
    await screen.findByRole("option", { name: anna.name });
    await user.selectOptions(select(ru["businessProcesses.recipient.employee"]), anna.id);
    fireEvent.change(textbox(ru["businessProcesses.notificationTitle"]), {
      target: { value: "Срок" },
    });
    fireEvent.change(textbox(ru["businessProcesses.messageText"]), {
      target: { value: "Продлено" },
    });
    await editor.add("email_send");
    const email = select(ru["businessProcesses.recipient"]);
    expect(
      within(email).queryByRole("option", { name: ru["businessProcesses.recipient.employee"] }),
    ).not.toBeInTheDocument();
    await user.selectOptions(email, "client_primary_email");
    fireEvent.change(textbox(ru["businessProcesses.emailSubject"]), {
      target: { value: "Абонемент" },
    });
    fireEvent.change(textbox(ru["businessProcesses.messageText"]), {
      target: { value: "<b>Продлено</b>" },
    });

    const {
      definition: { nodes },
    } = await editor.save();
    expect(nodes[1]).toMatchObject({
      type: "membership_extend",
      days: 5,
      reason: [{ type: "text", text: "Каникулы" }],
    });
    expect(nodes[2]).toMatchObject({
      type: "task_create",
      title: [{ type: "text", text: "Проверить" }],
      description: [
        { type: "text", text: "Клиент: " },
        { type: "field", field: "client_name" },
      ],
      assignee: { type: "unassigned" },
      dueInDays: 3,
    });
    expect(nodes[3]).toMatchObject({
      type: "notification_send",
      recipient: { type: "employee", employeeId: anna.id },
      title: [{ type: "text", text: "Срок" }],
      text: [{ type: "text", text: "Продлено" }],
    });
    expect(nodes[4]).toMatchObject({
      type: "email_send",
      recipient: { type: "client_primary_email" },
      subject: [{ type: "text", text: "Абонемент" }],
      text: [{ type: "text", text: "<b>Продлено</b>" }],
    });
  });

  it("показывает только типы блоков события и применяет пределы формы", async () => {
    const editor = openEditor(draft, {
      ...capabilities,
      selectedEvent: { ...capabilities.selectedEvent, nodeTypes: ["membership_extend"] },
    });
    await editor.add("membership_extend");
    expect(
      palette().queryByRole("button", { name: ru["businessProcesses.block.emailSend"] }),
    ).not.toBeInTheDocument();
    const reason = textbox(ru["businessProcesses.extendReason"]);
    const atLimit = "🏋".repeat(MAX_TEXT_CHARS);
    fireEvent.change(reason, { target: { value: atLimit } });
    expect(reason).toHaveValue(atLimit);
    fireEvent.change(reason, { target: { value: `${atLimit}я` } });
    expect(reason).toHaveValue(atLimit);
    expect(reason).toHaveAttribute("aria-invalid", "true");
    const days = screen.getByRole("spinbutton", { name: ru["businessProcesses.extendDays"] });
    await editor.user.type(days, "0");
    expect(days).toHaveAttribute("aria-invalid", "true");
    expect((await editor.save()).definition.nodes[1]).toMatchObject({ days: null });
  });

  it("не даёт превысить число узлов или сравнений", async () => {
    const conditionId = "0199a0b2-7c3e-7000-8000-000000000099";
    const limited = BusinessProcessDraftSchema.parse({
      ...draft,
      definition: {
        ...draft.definition,
        nodes: [
          ...draft.definition.nodes,
          {
            type: "condition",
            id: conditionId,
            onTrue: null,
            onFalse: null,
            condition: {
              type: "all",
              conditions: Array.from({ length: MAX_COMPARISONS }, () => ({
                type: "compare",
                comparison: { field: null, operator: null, value: null },
              })),
            },
          },
          ...Array.from({ length: MAX_NODES - 2 }, (_, index) => ({
            type: "end",
            id: `0199a0b2-7c3e-7000-8000-${String(index + 100).padStart(12, "0")}`,
          })),
        ],
      },
    });
    const editor = openEditor(limited);
    const { user } = editor;
    expect(await screen.findByText("Достигнут предел в 100 блоков.")).toBeInTheDocument();
    expect(portCommand("addAtOutput", startName, next)).toBeDisabled();
    await user.click(portCommand("addAtOutput", startName, next));
    expect((await editor.save()).definition).toEqual(limited.definition);
    await user.click(card(conditionName).getByRole("button", { name: conditionName }));
    expect(button(ru["businessProcesses.condition.addComparison"])).toBeDisabled();
  });
});

describe("восстановление сохранённой схемы", () => {
  const gateway = "0199a0b2-7c3e-7000-8000-000000000075";
  const finish = "0199a0b2-7c3e-7000-8000-000000000076";
  const missing = "0199a0b2-7c3e-7000-8000-000000000077";
  const spare = "0199a0b2-7c3e-7000-8000-000000000078";
  const positions = {
    [startId]: { x: 10, y: 30 },
    [gateway]: { x: 35, y: 155 },
    [finish]: { x: 60, y: 360 },
  };
  const gatewayNode = {
    type: "condition",
    id: gateway,
    condition: null,
    onTrue: finish,
    onFalse: finish,
  };
  const endNode = { type: "end", id: finish };

  function stored(saved: Awaited<ReturnType<ReturnType<typeof openEditor>["save"]>>) {
    return BusinessProcessDraftSchema.parse({
      ...saved,
      draftRevision: saved.expectedDraftRevision + 1,
    });
  }

  it.each(["absent", "null", "wrong", "multiple"])(
    "ремонтирует старт %s с сохранением остальных блоков",
    async (kind) => {
      const old = BusinessProcessDraftSchema.parse({
        ...draft,
        layout: { ...draft.layout, positions },
        definition: {
          ...draft.definition,
          startNodeId: kind === "null" ? null : kind === "multiple" ? spare : missing,
          nodes: [
            ...(kind === "absent" ? [] : [{ type: "start", id: startId, next: gateway }]),
            ...(kind === "multiple" ? [{ type: "start", id: spare, next: finish }] : []),
            gatewayNode,
            endNode,
          ],
        },
      });
      const editor = openEditor(old);
      if (kind === "absent") {
        await editor.user.click(
          await screen.findByRole("button", { name: ru["businessProcesses.restoreStart"] }),
        );
      } else {
        await editor.user.click(
          await screen.findByRole("button", { name: ru["businessProcesses.assignStart"] }),
        );
        if (kind === "multiple") {
          await editor.user.click(button(ru["businessProcesses.removeExtraStart"]));
        }
      }
      const saved = await editor.save();
      const id = saved.definition.startNodeId;
      expect(id).toBeTruthy();
      if (kind !== "absent") {
        expect(id).toBe(startId);
        expect(saved.layout.positions[startId]).toEqual(positions[startId]);
        expect(saved.definition.nodes[0]).toMatchObject({ id, next: gateway });
      }
      expect(saved.definition.nodes.filter(({ type }) => type === "start")).toHaveLength(1);
      expect(saved.definition.nodes.filter(({ type }) => type !== "start")).toEqual([
        gatewayNode,
        endNode,
      ]);
      expect(saved.layout.positions[gateway]).toEqual(positions[gateway]);
      expect(saved.layout.positions[finish]).toEqual(positions[finish]);
      editor.close();
      const reopened = openEditor(stored(saved));
      await screen.findByRole("button", { name: startName });
      expect(
        screen.queryByRole("button", { name: ru["businessProcesses.assignStart"] }),
      ).not.toBeInTheDocument();
      expect((await reopened.save()).definition).toEqual(saved.definition);
    },
  );

  it.each(["reset", "redirect"])(
    "исправляет потерянную цель %s только в ветке «Нет»",
    async (repair) => {
      const old = BusinessProcessDraftSchema.parse({
        ...draft,
        layout: { ...draft.layout, positions },
        definition: {
          ...draft.definition,
          nodes: [
            { type: "start", id: startId, next: gateway },
            { ...gatewayNode, onFalse: missing },
            endNode,
          ],
        },
      });
      const editor = openEditor(old);
      await screen.findByText(ru["businessProcesses.missingTarget"]);
      const choice = portCommand("chooseTarget", conditionName, no);
      choice.focus();
      await editor.user.keyboard("{Enter}");
      await editor.user.click(target(startName));
      await editor.user.keyboard("{Escape}");
      expect(choice).toHaveFocus();
      expect((await editor.save()).definition.nodes[1]).toMatchObject({
        onTrue: finish,
        onFalse: missing,
      });
      if (repair === "reset") {
        await editor.user.click(portCommand("resetOutput", conditionName, no));
        expect(portCommand("addAtOutput", conditionName, no)).toBeEnabled();
      } else {
        choice.focus();
        await editor.user.keyboard("{Enter}");
        target(endName).focus();
        await editor.user.keyboard("{Enter}");
      }
      const saved = await editor.save();
      editor.close();
      const reopened = openEditor(stored(saved));
      await screen.findByRole("button", { name: startName });
      expect(screen.queryByText(ru["businessProcesses.missingTarget"])).not.toBeInTheDocument();
      expect((await reopened.save()).definition.nodes[1]).toMatchObject({
        onTrue: finish,
        onFalse: repair === "redirect" ? finish : null,
      });
    },
  );
});
