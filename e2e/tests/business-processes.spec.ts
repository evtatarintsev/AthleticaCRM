import type { APIRequestContext, Page } from "@playwright/test";
import { uuidv7 } from "../../crm/web/src/lib/uuid";
import { clientInGroup, issue, membership } from "../scenarios/time/helpers";
import { employee } from "../support/actors";
import { call, callError } from "../support/api";
import { expect, test } from "../support/fixtures";
import { drain, runJob } from "../support/hooks";
import { t } from "../support/i18n";

const publishLabel = t["businessProcesses.publish"];
const yes = t["businessProcesses.condition.yes"];
const no = t["businessProcesses.condition.no"];
const extend = t["businessProcesses.block.membershipExtend"];
const condition = t["businessProcesses.block.condition"];
const end = t["businessProcesses.block.end"];
const openProcesses = t["nav.businessProcesses"];

// Выдача «с даты» позволяет подготовить истечение без сдвига общих часов e2e.
const expiredTerms = {
  activationMode: "ON_DATE",
  activateOn: "2020-01-01",
  durationUnit: "DAYS",
  durationValue: 1,
} as const;

const startName = t["businessProcesses.event.membershipExpired"];
const next = t["businessProcesses.nextBlock"];

function block(page: Page, name: string) {
  return page.getByRole("application").getByRole("button", { name, exact: true });
}

function port(
  page: Page,
  command: "addAtOutput" | "chooseTarget" | "edge" | "removeEdgeNamed",
  source: string,
  branch: string,
) {
  return page.getByRole("button", {
    name: t[`businessProcesses.${command}`].replace("{name}", source).replace("{branch}", branch),
    exact: true,
  });
}

async function fit(page: Page) {
  await page.getByRole("button", { name: t["businessProcesses.canvasFit"], exact: true }).click();
}

function paragraph(page: Page, text: string) {
  return page.getByRole("paragraph").filter({ hasText: text });
}

async function select(page: Page, name: string, label: string) {
  await page.getByRole("combobox", { name, exact: true }).selectOption({ label });
}

async function addBlock(page: Page, name: string) {
  await expect(page.getByRole("application")).toBeAttached();
  const palette = page.getByRole("complementary", { name: t["businessProcesses.palette"] });
  if (!(await palette.isVisible())) {
    await page.getByRole("button", { name: t["businessProcesses.palette"], exact: true }).click();
  }
  await palette.getByRole("button", { name, exact: true }).click();
  await fit(page);
}

async function connect(page: Page, source: string, branch: string, target: string) {
  await port(page, "chooseTarget", source, branch).click();
  await page
    .getByRole("application")
    .getByRole("button", {
      name: t["businessProcesses.target"].replace("{name}", target),
      exact: true,
    })
    .click();
}

async function checkProcess(page: Page) {
  await page.getByRole("button", { name: t["businessProcesses.check"], exact: true }).click();
  await expect(
    page.getByRole("status").filter({ hasText: t["businessProcesses.valid"] }),
  ).toBeVisible();
}

async function publish(
  page: Page,
  version: string,
  replacement?: { draft: string; active: string },
) {
  await page.getByRole("button", { name: publishLabel, exact: true }).click();
  const confirm = page.getByRole("dialog", { name: publishLabel, exact: true });
  const description =
    replacement === undefined
      ? t["businessProcesses.publishConfirm"]
      : [
          t["businessProcesses.publishReplaceDraft"]
            .replace("{name}", replacement.draft)
            .replace("{event}", startName),
          t["businessProcesses.publishReplaceDisable"].replace("{name}", replacement.active),
          t["businessProcesses.publishReplaceRuns"],
        ].join(" ");
  await expect(confirm).toHaveAccessibleDescription(description);
  const label = replacement === undefined ? publishLabel : t["businessProcesses.publishAndReplace"];
  await confirm.getByRole("button", { name: label, exact: true }).click();
  await expect(
    paragraph(page, t["businessProcesses.activeVersion"].replace("{version}", version)),
  ).toBeVisible();
}

async function expire(request: APIRequestContext, clientId: string, groupId: string, name: string) {
  const id = await issue(request, clientId, groupId, { ...expiredTerms, name });
  await runJob(request, "memberships");
  await drain(request);
  return id;
}

test("владелец редактирует, проверяет и публикует процесс, а история сохраняет выполненную версию", async ({
  page,
  owner,
}) => {
  const process = "Продление для оставшихся занятий";
  const reason = "Дополнительная неделя";
  const example = "Пример для предпросмотра";
  const { api } = owner;
  const { clientId, groupId } = await clientInGroup(api);
  const exampleId = await issue(api, clientId, groupId, { name: example });
  const active = (await call(api, "business-processes/list", { page: 0, pageSize: 10 })).items.find(
    ({ isActive }) => isActive,
  );
  if (active === undefined) throw new Error("Нет стартового опубликованного процесса");

  await page.goto("/");
  await page
    .getByRole("navigation", { name: t["nav.label"] })
    .getByRole("link", { name: openProcesses, exact: true })
    .click();
  const createLabel = t["businessProcesses.createDraft"];
  await page.getByRole("button", { name: createLabel, exact: true }).click();
  const name = page.getByRole("textbox", { name: t["businessProcesses.name"], exact: true });
  await name.fill(process);
  await select(page, t["businessProcesses.event"], t["businessProcesses.event.membershipExpired"]);
  await page.getByRole("group").getByRole("button", { name: createLabel, exact: true }).click();
  await expect(page.getByRole("heading", { name: process })).toBeVisible();
  const draftUrl = page.url();

  await addBlock(page, condition);
  await page.getByRole("button", { name: t["businessProcesses.condition.addComparison"] }).click();
  await select(
    page,
    t["businessProcesses.condition.field"],
    t["businessProcesses.condition.field.remainingSessions"],
  );
  await select(
    page,
    t["businessProcesses.condition.operator"],
    t["businessProcesses.condition.operator.gt"],
  );
  await page.getByRole("spinbutton", { name: t["businessProcesses.condition.value"] }).fill("0");

  await addBlock(page, extend);
  const days = page.getByRole("spinbutton", { name: t["businessProcesses.extendDays"] });
  await days.fill("7");
  await page
    .getByRole("textbox", { name: t["businessProcesses.extendReason"], exact: true })
    .fill(reason);
  await addBlock(page, end);

  await connect(page, startName, next, condition);
  await connect(page, condition, yes, extend);
  await connect(page, condition, no, end);
  await connect(page, extend, next, end);

  const save = page.getByRole("button", { name: t["businessProcesses.saveDraft"] });
  const publishButton = page.getByRole("button", { name: publishLabel, exact: true });
  await expect(publishButton).toBeDisabled();
  await save.click();
  await expect(publishButton).toBeEnabled();
  await expect(paragraph(page, t["businessProcesses.unpublishedChanges"])).toBeVisible();
  await page.reload();
  await block(page, extend).click();
  await expect(days).toHaveValue("7");
  expect(
    (await call(api, "business-processes/list", { page: 0, pageSize: 10 })).items.find(
      ({ isActive }) => isActive,
    )?.id,
  ).toBe(active.id);

  const before = await membership(api, clientId, exampleId);
  if (before.state.type !== "active") throw new Error("Абонемент для предпросмотра не активен");
  const predictedEnd = new Date(`${before.state.endDate}T00:00:00Z`);
  predictedEnd.setUTCDate(predictedEnd.getUTCDate() + 7);
  const formatDate = new Intl.DateTimeFormat("ru", { dateStyle: "medium", timeZone: "UTC" });
  const chosen = t["businessProcesses.chosenBranch"].replace("{branch}", yes);

  await checkProcess(page);
  const previewLabel = t["businessProcesses.preview"];
  const clientLabel = t["businessProcesses.previewClient"];
  await page.getByRole("button", { name: previewLabel, exact: true }).click();
  const preview = page.getByRole("dialog", { name: previewLabel });
  await expect(preview).toHaveAccessibleDescription(t["businessProcesses.previewHint"]);
  await preview.getByRole("button", { name: clientLabel }).click();
  await page
    .getByRole("dialog", { name: clientLabel })
    .getByRole("button", { name: "Вера", exact: true })
    .click();
  const subscription = preview.getByRole("combobox", {
    name: t["businessProcesses.previewSubscription"],
  });
  const option = subscription.getByRole("option", { name: new RegExp(`^${example} ·`) });
  await expect(option).toBeAttached();
  await subscription.selectOption(exampleId);
  await preview.getByRole("button", { name: t["businessProcesses.previewRun"] }).click();
  await expect(
    preview.getByRole("heading", { name: t["businessProcesses.previewPath"] }),
  ).toBeVisible();
  await expect(preview.getByRole("paragraph").filter({ hasText: chosen })).toBeVisible();
  await expect(
    preview.getByRole("definition").filter({ hasText: formatDate.format(predictedEnd) }),
  ).toBeVisible();
  await expect(preview.getByRole("definition").filter({ hasText: reason })).toBeVisible();
  expect((await membership(api, clientId, exampleId)).state).toEqual(before.state);
  expect(
    (await call(api, "business-processes/runs/list", { page: 0, pageSize: 10 })).items,
  ).toEqual([]);
  await preview.getByRole("button", { name: t["action.close"], exact: true }).click();

  await publish(page, "1", { draft: process, active: active.name });
  const expiredName = "Истёкший абонемент";
  const expiredId = await expire(api, clientId, groupId, expiredName);
  const runEnd = "2020-01-08";
  await expect
    .poll(async () => (await membership(api, clientId, expiredId)).state)
    .toMatchObject({ type: "active", endDate: runEnd });

  await page
    .getByRole("main")
    .getByRole("link", { name: t["businessProcesses.title"], exact: true })
    .click();
  await page.getByRole("link", { name: t["businessProcesses.runHistory"] }).click();
  await page.getByRole("link", { name: process, exact: true }).click();
  await expect(page.getByRole("heading", { name: process })).toBeVisible();
  const runUrl = page.url();
  const versionOne = t["businessProcesses.runVersion"].replace("{version}", "1");
  await expect(paragraph(page, versionOne)).toBeVisible();
  await expect(
    page.getByRole("definition").filter({ hasText: t["businessProcesses.runStatus.succeeded"] }),
  ).toBeVisible();
  await expect(paragraph(page, chosen)).toBeVisible();
  const step = page.getByRole("listitem").filter({
    has: page.getByRole("heading", { name: extend, exact: true }),
  });
  await expect(
    step.getByRole("definition").filter({ hasText: formatDate.format(new Date(runEnd)) }),
  ).toBeVisible();
  await expect(step.getByRole("link", { name: expiredName, exact: true })).toHaveAttribute(
    "href",
    `/clients/${clientId}?membership=${expiredId}`,
  );

  await page.goto(draftUrl);
  await block(page, extend).click();
  await days.fill("14");
  await save.click();
  await publish(page, "2");
  await page.goto(runUrl);
  await expect(paragraph(page, versionOne)).toBeVisible();
  await expect(
    step.getByRole("definition").filter({ hasText: formatDate.format(new Date(runEnd)) }),
  ).toBeVisible();
});

test("собирает развилку, исправляет ошибки по их адресам и пересчитывает пример на узком экране", async ({
  page,
  owner,
}) => {
  const { api } = owner;
  const { clientId, groupId } = await clientInGroup(api);
  const example = await issue(api, clientId, groupId, {
    name: "Проверка развилки",
    sessions: 10,
  });
  const draft = await call(api, "business-processes/create", {
    name: "Проверка остатка занятий",
    eventType: "MembershipExpired",
  });
  const active = (await call(api, "business-processes/list", {})).items.find(
    ({ isActive }) => isActive,
  );
  if (active === undefined) throw new Error("Нет действующего процесса");
  await page.goto(`/business-processes/${draft.id}`);

  const addCondition = port(page, "addAtOutput", startName, next);
  await addCondition.focus();
  await addCondition.press("Enter");
  const palette = page.getByRole("complementary", { name: t["businessProcesses.palette"] });
  await palette.getByRole("button", { name: condition, exact: true }).press("Enter");
  await fit(page);
  const closeName = t["businessProcesses.block.membershipClose"];
  const taskName = t["businessProcesses.block.taskCreate"];
  await port(page, "addAtOutput", condition, yes).click();
  await addBlock(page, closeName);
  await port(page, "addAtOutput", condition, no).click();
  await addBlock(page, taskName);
  await port(page, "addAtOutput", closeName, next).click();
  await addBlock(page, end);
  await connect(page, taskName, next, end);

  const save = page.getByRole("button", { name: t["businessProcesses.saveDraft"], exact: true });
  await save.click();
  await expect(save).toBeDisabled();
  await page.reload();
  await expect(block(page, startName)).toBeVisible();
  for (const [source, branch] of [
    [condition, yes],
    [condition, no],
    [taskName, next],
    [closeName, next],
  ]) {
    const arrow = page.getByRole("group", {
      name: t["businessProcesses.edge"]
        .replace("{branch}", branch ?? "")
        .replace("{name}", source ?? ""),
      exact: true,
    });
    await expect(arrow).toBeAttached();
    expect(
      await arrow.evaluate((element) => element.querySelector("path[marker-end]") !== null),
    ).toBe(true);
    if (source === condition) {
      await expect(arrow).toHaveText(branch ?? "");
    }
  }
  await page.setViewportSize({ width: 720, height: 900 });
  const paletteToggle = page.getByRole("button", {
    name: t["businessProcesses.palette"],
    exact: true,
  });
  await expect(palette).toBeHidden();
  await paletteToggle.click();
  await expect(palette).toBeVisible();
  await paletteToggle.click();
  const settings = page.getByRole("group", {
    name: t["businessProcesses.editorSettings"],
    exact: true,
  });
  await expect(settings).toBeHidden();

  const check = page.getByRole("button", { name: t["businessProcesses.check"], exact: true });
  await check.click();
  const issueCount = (count: number) =>
    page.getByRole("status").filter({
      hasText: t["businessProcesses.issueCount"].replace("{count}", String(count)),
    });
  const chooseIssue = (message: string) =>
    page.getByRole("button", {
      name: new RegExp(
        `^${t["businessProcesses.issue.choose"].replace("{detail}", ".*")}.*${message}`,
      ),
    });
  await expect(issueCount(3)).toBeVisible();
  await chooseIssue(t["businessProcesses.issue.condition"]).click();
  await expect(settings).toBeVisible();
  const addComparison = page.getByRole("button", {
    name: t["businessProcesses.condition.addComparison"],
    exact: true,
  });
  await expect(addComparison).toBeFocused();
  await addComparison.click();
  await select(
    page,
    t["businessProcesses.condition.field"],
    t["businessProcesses.condition.field.remainingSessions"],
  );
  await select(
    page,
    t["businessProcesses.condition.operator"],
    t["businessProcesses.condition.operator.eq"],
  );
  const value = page.getByRole("spinbutton", {
    name: t["businessProcesses.condition.value"],
    exact: true,
  });
  await value.fill("0");
  await expect(issueCount(2)).toBeVisible();
  await chooseIssue(t["businessProcesses.issue.assignee"]).click();
  await select(page, t["businessProcesses.taskAssignee"], t["businessProcesses.taskUnassigned"]);
  await expect(issueCount(1)).toBeVisible();
  await chooseIssue(t["businessProcesses.issue.title"]).click();
  const title = page.getByRole("textbox", { name: t["businessProcesses.taskTitle"], exact: true });
  await expect(title).toBeFocused();
  await title.fill("Проверить остаток");
  await expect(
    page.getByRole("status").filter({ hasText: t["businessProcesses.valid"] }),
  ).toBeVisible();

  const previewName = t["businessProcesses.preview"];
  const clientLabel = t["businessProcesses.previewClient"];
  await page.getByRole("button", { name: previewName, exact: true }).click();
  const preview = page.getByRole("dialog", { name: previewName });
  await preview.getByRole("button", { name: clientLabel }).click();
  await page
    .getByRole("dialog", { name: clientLabel })
    .getByRole("button", { name: "Вера", exact: true })
    .click();
  const subscription = preview.getByRole("combobox", {
    name: t["businessProcesses.previewSubscription"],
    exact: true,
  });
  await subscription.selectOption(example);
  await preview
    .getByRole("button", { name: t["businessProcesses.previewRun"], exact: true })
    .click();
  await expect(
    preview.getByRole("heading", { name: t["businessProcesses.previewSummary"] }),
  ).toBeVisible();
  await expect(preview.getByText(/Остаток занятий: фактически 10.*Равно 0/)).toBeVisible();
  await expect(
    preview
      .getByRole("paragraph")
      .filter({ hasText: t["businessProcesses.chosenBranch"].replace("{branch}", no) }),
  ).toBeVisible();
  await preview.getByRole("button", { name: t["action.close"], exact: true }).click();

  await fit(page);
  await block(page, condition).click();
  await value.fill("10");
  const again = page.getByRole("button", {
    name: t["businessProcesses.previewAgain"],
    exact: true,
  });
  await again.click();
  await expect(subscription).toHaveValue(example);
  await expect(
    preview
      .getByRole("paragraph")
      .filter({ hasText: t["businessProcesses.chosenBranch"].replace("{branch}", yes) }),
  ).toBeVisible();
  await preview.getByRole("button", { name: t["action.close"], exact: true }).click();
  await save.click();
  await publish(page, "1", { draft: draft.name, active: active.name });
});

test.describe("Удаление на схеме", () => {
  test.use({ hasTouch: true });

  test("удаляет блок касанием и сохраняет вторую ветку к общей цели", async ({ page, owner }) => {
    const closeName = t["businessProcesses.block.membershipClose"];
    const draft = await call(owner.api, "business-processes/create", {
      name: "Удаление со схемы",
      eventType: "MembershipExpired",
    });
    const start = draft.definition.startNodeId;
    if (start == null) {
      throw new Error("Черновик без стартового узла");
    }
    const [close, gateway, finish] = [uuidv7(), uuidv7(), uuidv7()] as const;
    await call(owner.api, "business-processes/save-draft", {
      id: draft.id,
      name: draft.name,
      expectedDraftRevision: draft.draftRevision,
      layout: {
        positions: {
          [start]: { x: 65, y: 30 },
          [close]: { x: 65, y: 120 },
          [gateway]: { x: 65, y: 220 },
          [finish]: { x: 260, y: 410 },
        },
        viewport: { x: 10, y: 10, zoom: 0.9 },
      },
      definition: {
        ...draft.definition,
        nodes: [
          { type: "start", id: start, next: close },
          { type: "membership_close", id: close, next: gateway },
          { type: "condition", id: gateway, condition: null, onTrue: finish, onFalse: finish },
          { type: "end", id: finish },
        ],
      },
    });

    await page.setViewportSize({ width: 1440, height: 980 });
    await page.goto(`/business-processes/${draft.id}`);
    const removeBlock = (name: string) =>
      page.getByRole("button", {
        name: t["businessProcesses.removeBlockNamed"].replace("{name}", name),
        exact: true,
      });
    const removeYes = port(page, "removeEdgeNamed", condition, yes);
    await port(page, "edge", condition, yes).click();
    await expect(removeYes).toBeVisible();
    const noLabel = page
      .getByTestId(`rf__edge-${gateway}:onFalse`)
      .locator(".react-flow__edge-textbg");
    await noLabel.click({ position: { x: 1, y: 5 } });
    await expect(port(page, "removeEdgeNamed", condition, no)).toBeVisible();
    await port(page, "edge", condition, yes).click();
    const beforeZoom = await removeYes.boundingBox();
    if (beforeZoom === null) {
      throw new Error("Иконка удаления перехода не видна");
    }
    await page
      .getByRole("button", { name: t["businessProcesses.canvasZoomOut"], exact: true })
      .click();
    await expect
      .poll(async () => (await removeYes.boundingBox())?.width)
      .toBeLessThan(beforeZoom.width);
    const beforePan = await removeYes.boundingBox();
    const pane = await page.locator(".react-flow__pane").boundingBox();
    if (beforePan === null || pane === null) {
      throw new Error("Иконка или схема не видна");
    }
    await page.mouse.move(pane.x + pane.width - 30, pane.y + 35);
    await page.mouse.down();
    await page.mouse.move(pane.x + pane.width - 65, pane.y + 62, { steps: 5 });
    await page.mouse.up();
    await expect
      .poll(async () => (await removeYes.boundingBox())?.x)
      .toBeLessThan(beforePan.x - 20);
    await removeYes.tap();
    await expect(port(page, "chooseTarget", condition, yes)).toBeFocused();
    await expect(port(page, "edge", condition, no)).toBeVisible();

    await block(page, closeName).tap();
    await removeBlock(closeName).tap();
    await expect(block(page, closeName)).toHaveCount(0);
    await expect(port(page, "addAtOutput", startName, next)).toBeVisible();
    const save = page.getByRole("button", { name: t["businessProcesses.saveDraft"], exact: true });
    const saved = page.waitForResponse((response) =>
      response.url().endsWith("/api/business-processes/save-draft"),
    );
    await save.click();
    expect((await saved).ok()).toBe(true);
    await expect(page.getByRole("button", { name: publishLabel, exact: true })).toBeEnabled();
    await page.reload();
    await expect(block(page, condition)).toBeVisible();
    await expect(block(page, end)).toBeVisible();
    await expect(block(page, closeName)).toHaveCount(0);
    await expect(port(page, "edge", condition, no)).toBeVisible();
    await expect(port(page, "addAtOutput", startName, next)).toBeEnabled();
    const reopened = await call(owner.api, "business-processes/detail", { id: draft.id });
    expect(reopened.draft.definition.nodes).toEqual([
      { type: "start", id: start, next: null },
      { type: "condition", id: gateway, condition: null, onTrue: null, onFalse: finish },
      { type: "end", id: finish },
    ]);
    await port(page, "addAtOutput", condition, yes).click();
    await page
      .getByRole("complementary", { name: t["businessProcesses.palette"] })
      .getByRole("button", { name: closeName, exact: true })
      .click();
    await expect(port(page, "edge", condition, yes)).toBeVisible();
    await expect(port(page, "edge", condition, no)).toBeVisible();
  });
});

test("менеджер открывает отказ из уведомления и повторяет шаг, персональный отзыв закрывает доступ", async ({
  page,
  context,
  owner,
  request,
}) => {
  const grant = "CAN_MANAGE_BUSINESS_PROCESSES";
  const name = "Письмо при истечении без адреса";
  const role = { id: uuidv7(), name: "Управление процессами" };
  await call(request, "employees/roles/create", { ...role, permissions: [grant] });
  const manager = await employee(owner, "Менеджер", { roleIds: [role.id] });
  try {
    await context.addCookies((await manager.api.storageState()).cookies);
    const draft = await call(request, "business-processes/create", {
      name,
      eventType: "MembershipExpired",
    });
    const details = await call(request, "business-processes/detail", { id: draft.id });
    const start = draft.definition.startNodeId;
    if (start == null) {
      throw new Error("Черновик без стартового узла");
    }
    const email = uuidv7();
    const end = uuidv7();
    const saved = await call(request, "business-processes/save-draft", {
      id: draft.id,
      name,
      expectedDraftRevision: draft.draftRevision,
      layout: draft.layout,
      definition: {
        schemaVersion: 1,
        eventType: "MembershipExpired",
        startNodeId: start,
        nodes: [
          { type: "start", id: start, next: email },
          {
            type: "email_send",
            id: email,
            recipient: { type: "client_primary_email" },
            subject: [{ type: "text", text: "Абонемент истёк" }],
            text: [{ type: "text", text: "Проверьте абонемент" }],
            next: end,
          },
          { type: "end", id: end },
        ],
      },
    });
    await call(request, "business-processes/publish", {
      id: saved.id,
      expectedDraftRevision: saved.draftRevision,
      expectedBindingRevision: details.bindingRevision,
    });
    const { clientId, groupId } = await clientInGroup(request);
    await expire(request, clientId, groupId, "Без email клиента");

    await expect
      .poll(
        async () =>
          (await call(request, "business-processes/runs/list", { page: 0, pageSize: 10 })).items,
      )
      .toMatchObject([{ processName: name, state: "FAILED" }]);
    const notices = await call(manager.api, "notifications", {});
    const failure = notices.notifications.find(
      ({ subject }) => subject.type === "business_process_run",
    );
    if (failure?.subject.type !== "business_process_run") {
      throw new Error("Нет уведомления об отказе");
    }
    const runId = failure.subject.id;
    const runPath = `/business-processes/runs/${runId}`;
    const getRun = () => call(request, "business-processes/runs/detail", { id: runId });
    const before = await getRun();
    expect(before.run.state).toBe("FAILED");
    const failureId = before.steps.find(({ nodeId }) => nodeId === email)?.lastFailureId;
    if (failureId == null) {
      throw new Error("Нет идентификатора отказа");
    }

    await page.goto("/");
    const bell = page.getByRole("button", { name: new RegExp(`^${t["notifications.title"]}`) });
    await bell.click();
    const notice = page.getByRole("link", { name: failure.title });
    await expect(notice).toHaveAttribute("href", runPath);
    await notice.click();
    await expect(page).toHaveURL(new RegExp(`${runPath}$`));
    await expect(page.getByRole("heading", { name })).toBeVisible();

    await expect
      .poll(async () => {
        const current = await call(manager.api, "notifications", { id: failure.id });
        return current.notifications[0]?.isRead;
      })
      .toBe(true);

    await call(request, "business-processes/runs/retry", { runId, lastFailureId: failureId });
    await drain(request);
    const retry = page.getByRole("button", { name: t["businessProcesses.retryStep"] });
    await retry.click();
    await expect(page.getByRole("alert")).toHaveText(t["businessProcesses.retryConflict"]);
    await expect(
      paragraph(page, t["businessProcesses.attempt"].replace("{number}", "2")),
    ).toBeVisible();
    const updated = await getRun();
    const updatedFailureId = updated.steps.find(({ nodeId }) => nodeId === email)?.lastFailureId;
    expect(updatedFailureId).toBeTruthy();
    expect(updatedFailureId).not.toBe(failureId);
    const submissions: unknown[] = [];
    page.on("request", (sent) => {
      if (sent.url().endsWith("/api/business-processes/runs/retry")) {
        submissions.push(sent.postDataJSON());
      }
    });
    const requested = page.waitForResponse((response) =>
      response.url().endsWith("/api/business-processes/runs/retry"),
    );
    await expect(retry).toBeEnabled();
    await retry.evaluate((button) => {
      if (!(button instanceof HTMLButtonElement)) throw new Error("Кнопка повтора отсутствует");
      button.click();
      button.click();
    });
    expect((await requested).ok()).toBe(true);
    await drain(request);
    await expect(
      paragraph(page, t["businessProcesses.attempt"].replace("{number}", "3")),
    ).toBeVisible({ timeout: 10_000 });
    expect(submissions).toEqual([{ runId, lastFailureId: updatedFailureId }]);
    await expect(
      paragraph(
        page,
        `${t["businessProcesses.attempt"].replace("{number}", "1")} · ${t["businessProcesses.runStatus.failed"]}`,
      ),
    ).toBeVisible();
    await expect(page).toHaveURL(new RegExp(`${runPath}$`));

    await page.goto("/");
    await bell.click();
    const currentNotice = page.getByRole("link", { name: failure.title }).first();
    await expect(currentNotice).toHaveAttribute("href", runPath);
    await call(request, "employees/update", {
      id: manager.id,
      name: "Менеджер",
      email: manager.email,
      roleIds: [role.id],
      revokedPermissions: [grant],
    });
    expect(
      (await callError(manager.api, "business-processes/runs/detail", { id: runId })).code,
    ).toBe("PERMISSION_DENIED");
    await currentNotice.click();
    await expect(page).toHaveURL(new RegExp(`${runPath}$`));
    await expect(paragraph(page, t["businessProcesses.noAccess"])).toBeVisible();
    await expect(page.getByRole("heading", { name })).toHaveCount(0);
    await expect(retry).toHaveCount(0);
    await expect(page.getByRole("link", { name: openProcesses, exact: true })).toHaveCount(0);
    await page.goto("/business-processes");
    await expect(paragraph(page, t["businessProcesses.noAccess"])).toBeVisible();
    await expect(page.getByRole("link", { name: openProcesses, exact: true })).toHaveCount(0);
  } finally {
    await manager.api.dispose();
  }
});
