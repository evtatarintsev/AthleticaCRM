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
import { toProcessCanvas } from "./processCanvas";
import {
  MAX_COMPARISONS,
  MAX_NODES,
  MAX_TEXT_CHARS,
  saveProcessCanvas,
} from "./processEditorGraph";

const startId = "0199a0b2-7c3e-7000-8000-000000000001";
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
const addBlock = ru["businessProcesses.addBlock"];
const saveLabel = ru["businessProcesses.saveDraft"];
const selectedBlock = ru["businessProcesses.selectedBlock"];

function select(name: string) {
  return screen.getByRole("combobox", { name });
}

async function choose(user: ReturnType<typeof userEvent.setup>, select: HTMLElement, name: string) {
  await user.selectOptions(select, within(select).getByRole("option", { name }));
}

function button(name: string) {
  return screen.getByRole("button", { name });
}

function textbox(name: string) {
  return screen.getByRole("textbox", { name });
}

function openEditor(
  initial = draft,
  offered = capabilities,
  employees: readonly EmployeeListItem[] = [anna],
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
        <ProcessEditor api={api} branchId={branchId} canvas={canvas} onChange={setCanvas} />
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
  render(
    <I18nProvider initialLocale="ru">
      <QueryClientProvider client={createQueryClient()}>
        <Harness />
      </QueryClientProvider>
    </I18nProvider>,
  );
  const user = userEvent.setup();
  return {
    user,
    async add(type: string) {
      await user.selectOptions(
        await screen.findByRole("combobox", { name: ru["businessProcesses.blockType"] }),
        type,
      );
      await user.click(button(addBlock));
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
    const invalidLabel = "2. Условие. " + ru["businessProcesses.condition.invalidComparison"];
    expect(await screen.findByLabelText(invalidLabel)).toHaveClass("ring-destructive");

    await user.selectOptions(select(selectedBlock), gatewayId);
    expect(screen.getByRole("alert")).toHaveTextContent(
      ru["businessProcesses.condition.invalidComparison"],
    );
    await user.selectOptions(select(selectedBlock), startId);
    expect(screen.getByLabelText(invalidLabel)).toHaveClass("ring-destructive");

    await user.selectOptions(select(selectedBlock), gatewayId);
    fireEvent.change(
      screen.getByRole("spinbutton", { name: ru["businessProcesses.condition.value"] }),
      { target: { value: "0" } },
    );
    expect(screen.queryByLabelText(invalidLabel)).not.toBeInTheDocument();
    expect(screen.getByLabelText("2. Условие")).not.toHaveClass("ring-destructive");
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

  it(
    "добавляет блок и применяет обе подписанные ветки с клавиатуры, сохраняя канонические переходы",
    { timeout: 10_000 },
    async () => {
      const editor = openEditor();
      const { user, server } = editor;
      const type = await screen.findByRole("combobox", { name: ru["businessProcesses.blockType"] });
      expect(within(type).queryByRole("option", { name: "Действие" })).not.toBeInTheDocument();
      expect(
        within(type).queryByRole("option", { name: ru["businessProcesses.block.start"] }),
      ).not.toBeInTheDocument();
      expect(server.to("business-processes/editor-capabilities")[0]?.query.get("eventType")).toBe(
        "MembershipExpired",
      );

      await user.selectOptions(type, "condition");
      type.focus();
      await user.tab();
      expect(button(addBlock)).toHaveFocus();
      await user.keyboard("{Enter}");
      const condition = select(selectedBlock);
      expect(condition).toHaveDisplayValue("2. Условие");
      await editor.add("membership_close");
      await editor.add("end");
      await choose(user, select(selectedBlock), "2. Условие");

      const yes = select(ru["businessProcesses.condition.yes"]);
      const no = select(ru["businessProcesses.condition.no"]);
      expect(yes).toHaveAccessibleName("Да");
      expect(no).toHaveAccessibleName("Нет");
      expect(yes).toHaveAttribute("aria-invalid", "true");
      expect(no).toHaveAttribute("aria-invalid", "true");
      expect(
        within(yes).queryByRole("option", { name: "1. Начало по событию" }),
      ).not.toBeInTheDocument();
      expect(within(yes).queryByRole("option", { name: "2. Условие" })).not.toBeInTheDocument();

      await choose(user, yes, "3. Закрыть абонемент");
      yes.focus();
      await user.tab();
      expect(button("Применить переход «Да»")).toHaveFocus();
      await user.keyboard("{Enter}");
      await choose(user, no, "4. Завершение");
      no.focus();
      await user.tab();
      expect(button("Применить переход «Нет»")).toHaveFocus();
      await user.keyboard(" ");

      await user.selectOptions(select(selectedBlock), startId);
      expect(screen.getByText(ru["businessProcesses.event.membershipExpired"])).toBeInTheDocument();
      await choose(user, select(ru["businessProcesses.nextBlock"]), "2. Условие");
      await user.click(button("Применить переход «Следующий блок»"));

      await choose(user, select(selectedBlock), "3. Закрыть абонемент");
      expect(screen.getByText(ru["businessProcesses.closeHint"])).toBeInTheDocument();
      const next = select(ru["businessProcesses.nextBlock"]);
      expect(within(next).queryByRole("option", { name: "2. Условие" })).not.toBeInTheDocument();
      await choose(user, next, "4. Завершение");
      await user.click(button("Применить переход «Следующий блок»"));

      await choose(user, select(selectedBlock), "4. Завершение");
      expect(screen.getByText(ru["businessProcesses.endHint"])).toBeInTheDocument();
      expect(
        screen.queryByRole("combobox", { name: ru["businessProcesses.nextBlock"] }),
      ).not.toBeInTheDocument();

      const saved = await editor.save();
      const [start, gateway, close, end] = saved.definition.nodes;
      expect(saved).toMatchObject({ id: draft.id, name: draft.name, expectedDraftRevision: 7 });
      expect(saved.definition.startNodeId).toBe(startId);
      expect(start).toMatchObject({ id: startId, type: "start", next: gateway?.id });
      expect(gateway).toMatchObject({ type: "condition", onTrue: close?.id, onFalse: end?.id });
      expect(close).toMatchObject({ type: "membership_close", next: end?.id });
      expect(end).toMatchObject({ type: "end" });
      expect(Object.keys(saved.layout.positions)).toEqual(
        saved.definition.nodes.map(({ id }) => id),
      );
      expect(saved.layout.positions[startId]).toEqual({ x: 10, y: 30 });

      await choose(user, select(selectedBlock), "3. Закрыть абонемент");
      await user.click(button(ru["businessProcesses.removeBlock"]));
      const updated = await editor.save();
      expect(updated.definition.nodes.map(({ id }) => id)).toEqual([startId, gateway?.id, end?.id]);
      expect(updated.definition.nodes[1]).toMatchObject({ onTrue: null, onFalse: end?.id });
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
    const type = select(ru["businessProcesses.blockType"]);
    expect(
      within(type).queryByRole("option", { name: ru["businessProcesses.block.emailSend"] }),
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
    const { user } = openEditor(limited);
    expect(await screen.findByText("Достигнут предел в 100 блоков.")).toBeInTheDocument();
    await user.selectOptions(select(selectedBlock), conditionId);
    expect(button(ru["businessProcesses.condition.addComparison"])).toBeDisabled();
  });
});
