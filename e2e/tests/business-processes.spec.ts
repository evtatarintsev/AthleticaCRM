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

function block(number: number, name: string) {
  return t["businessProcesses.blockOption"]
    .replace("{number}", String(number))
    .replace("{name}", name);
}

function paragraph(page: Page, text: string) {
  return page.getByRole("paragraph").filter({ hasText: text });
}

async function select(page: Page, name: string, label: string) {
  await page.getByRole("combobox", { name, exact: true }).selectOption({ label });
}

async function addBlock(page: Page, name: string) {
  await select(page, t["businessProcesses.blockType"], name);
  await page.getByRole("button", { name: t["businessProcesses.addBlock"] }).click();
}

async function connect(page: Page, branch: string, target: string) {
  await select(page, branch, target);
  await page
    .getByRole("button", {
      name: t["businessProcesses.applyConnection"].replace("{branch}", branch),
    })
    .click();
}

async function publish(page: Page, description: string, version: string) {
  await page.getByRole("button", { name: publishLabel, exact: true }).click();
  const confirm = page.getByRole("dialog", { name: publishLabel, exact: true });
  await expect(confirm).toHaveAccessibleDescription(description);
  await confirm.getByRole("button", { name: publishLabel, exact: true }).click();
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

  const selected = t["businessProcesses.selectedBlock"];
  const next = t["businessProcesses.nextBlock"];
  await select(page, selected, block(1, t["businessProcesses.block.start"]));
  await connect(page, next, block(2, condition));
  await select(page, selected, block(2, condition));
  await connect(page, yes, block(3, extend));
  await connect(page, no, block(4, end));
  await select(page, selected, block(3, extend));
  await connect(page, next, block(4, end));

  const save = page.getByRole("button", { name: t["businessProcesses.saveDraft"] });
  const publishButton = page.getByRole("button", { name: publishLabel, exact: true });
  await expect(publishButton).toBeDisabled();
  await save.click();
  await expect(publishButton).toBeEnabled();
  await expect(paragraph(page, t["businessProcesses.unpublishedChanges"])).toBeVisible();
  await page.reload();
  await select(page, selected, block(3, extend));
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

  await publish(page, t["businessProcesses.publishReplace"].replace("{name}", active.name), "1");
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
  await select(page, selected, block(3, extend));
  await days.fill("14");
  await save.click();
  await publish(page, t["businessProcesses.publishConfirm"], "2");
  await page.goto(runUrl);
  await expect(paragraph(page, versionOne)).toBeVisible();
  await expect(
    step.getByRole("definition").filter({ hasText: formatDate.format(new Date(runEnd)) }),
  ).toBeVisible();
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
