import type { APIRequestContext } from "@playwright/test";
import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { expect, scenario, uniqueEmail } from "../../support/fixtures";
import { drain, runJob, setClock } from "../../support/hooks";
import { mailFor } from "../../support/mailbox";
import { clientInGroup, issue, stateOf } from "./helpers";

scenario("BP01 две организации публикуют разные процессы истечения", async ({ owner, request }) => {
  const other = await otherOrganization();
  try {
    await setClock(request, "2051-01-01T09:00:00Z");
    const closing = await call(request, "business-processes/install-template", {
      templateKey: "close_expired",
    });
    const reviewing = await call(other.api, "business-processes/install-template", {
      templateKey: "review_remaining",
    });
    const closeDraft = await call(request, "business-processes/detail", { id: closing.id });
    const reviewDraft = await call(other.api, "business-processes/detail", { id: reviewing.id });
    expect(closeDraft.latestVersion).toBeNull();
    expect(reviewDraft.latestVersion).toBeNull();
    const close = await call(request, "business-processes/publish", {
      id: closing.id,
      expectedDraftRevision: closing.draftRevision,
      expectedBindingRevision: closeDraft.bindingRevision,
    });
    const review = await call(other.api, "business-processes/publish", {
      id: reviewing.id,
      expectedDraftRevision: reviewing.draftRevision,
      expectedBindingRevision: reviewDraft.bindingRevision,
    });

    const first = await clientInGroup(request);
    const second = await clientInGroup(other.api);
    const firstId = await issue(request, first.clientId, first.groupId, { durationUnit: "DAYS" });
    const secondId = await issue(other.api, second.clientId, second.groupId, {
      durationUnit: "DAYS",
    });

    await setClock(request, "2051-01-02T09:00:00Z");
    await runJob(request, "memberships");
    await drain(request);

    expect(await stateOf(request, first.clientId, firstId)).toMatchObject({
      type: "closed",
      reason: "BUSINESS_PROCESS",
      closedOn: "2051-01-02",
    });
    expect(await stateOf(other.api, second.clientId, secondId)).toMatchObject({
      type: "active",
      termPosition: "EXPIRED",
      closePending: true,
    });
    expect((await call(request, "tasks/list", { clientId: first.clientId })).tasks).toEqual([]);
    const tasks = (await call(other.api, "tasks/list", { clientId: second.clientId })).tasks;
    expect(tasks).toMatchObject([{ clientId: second.clientId, assigneeId: null }]);

    const closeHistory = await onlyRun(request);
    const reviewHistory = await onlyRun(other.api);
    expect(closeHistory.run).toMatchObject({
      processId: closing.id,
      state: "SUCCEEDED",
      version: { id: close.versionId },
      source: { membershipId: firstId, clientId: first.clientId },
    });
    expect(reviewHistory.run).toMatchObject({
      processId: reviewing.id,
      state: "SUCCEEDED",
      version: { id: review.versionId },
      source: { membershipId: secondId, clientId: second.clientId },
    });
    expect(closeHistory.steps.flatMap((step) => step.result?.membershipId ?? [])).toEqual([
      firstId,
    ]);
    expect(reviewHistory.steps.flatMap((step) => step.result?.taskId ?? [])).toEqual(
      tasks.map((task) => task.id),
    );

    expect(
      await callError(other.api, "business-processes/runs/detail", { id: closeHistory.run.id }),
    ).toMatchObject({ status: 400, code: "BUSINESS_PROCESS_RUN_NOT_FOUND" });
    const viewer = await employee(owner, "Сотрудник без права на процессы");
    try {
      expect(
        await callError(viewer.api, "business-processes/runs/detail", { id: closeHistory.run.id }),
      ).toMatchObject({ status: 400, code: "PERMISSION_DENIED" });
    } finally {
      await viewer.api.dispose();
    }
  } finally {
    await other.api.dispose();
  }
});

scenario("BP02 отказ первого действия виден, повтор выполняется один раз", async ({ request }) => {
  await setClock(request, "2052-01-01T09:00:00Z");
  const { clientId, groupId } = await clientInGroup(request);
  const membershipId = await issue(request, clientId, groupId, { durationUnit: "DAYS" });
  const draft = await call(request, "business-processes/create", {
    name: "Письмо при истечении",
    eventType: "MembershipExpired",
  });
  const { bindingRevision } = await call(request, "business-processes/detail", { id: draft.id });
  const start = uuidv7();
  const email = uuidv7();
  const end = uuidv7();
  const saved = await call(request, "business-processes/save-draft", {
    id: draft.id,
    expectedDraftRevision: draft.draftRevision,
    name: draft.name,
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
          text: [{ type: "text", text: "Срок вашего абонемента закончился." }],
          next: end,
        },
        { type: "end", id: end },
      ],
    },
    layout: { positions: {} },
  });
  const published = await call(request, "business-processes/publish", {
    id: saved.id,
    expectedDraftRevision: saved.draftRevision,
    expectedBindingRevision: bindingRevision,
  });

  await setClock(request, "2052-01-02T09:00:00Z");
  await runJob(request, "memberships");
  await drain(request);

  const first = await onlyRun(request);
  const id = first.run.id;
  const subject = { type: "business_process_run", id };
  expect(first.run).toMatchObject({ state: "FAILED", source: { membershipId } });
  expect(first).toMatchObject({ version: { id: published.versionId }, currentNodeId: email });
  expect(first.steps).toMatchObject([
    { nodeId: start, state: "SUCCEEDED" },
    {
      nodeId: email,
      state: "FAILED",
      attempts: [{ attemptNumber: 1, error: { code: "BUSINESS_PROCESS_EMAIL_ADDRESS" } }],
    },
  ]);
  const firstFailure = first.steps[1]?.lastFailureId;
  if (firstFailure == null) throw new Error("У отказавшего шага нет идентификатора отказа");
  expect((await call(request, "notifications", {})).notifications).toMatchObject([{ subject }]);

  const retry = { runId: id, lastFailureId: firstFailure };
  const repeats = await Promise.all([
    request.post("/api/business-processes/runs/retry", { data: retry }),
    request.post("/api/business-processes/runs/retry", { data: retry }),
  ]);
  expect(repeats.map((response) => response.status()).sort((left, right) => left - right)).toEqual([
    200, 400,
  ]);
  const duplicate = repeats.find((response) => response.status() === 400);
  expect(await duplicate?.json()).toMatchObject({ code: "BUSINESS_PROCESS_FAILURE_CHANGED" });
  await drain(request);

  const second = await call(request, "business-processes/runs/detail", { id });
  expect(second.run.state).toBe("FAILED");
  expect(second.version).toEqual(first.version);
  expect(second.steps[0]).toEqual(first.steps[0]);
  expect(second.steps).toHaveLength(2);
  expect(second.steps[1]?.attempts).toMatchObject([
    { attemptNumber: 1, error: { code: "BUSINESS_PROCESS_EMAIL_ADDRESS" } },
    { attemptNumber: 2, error: { code: "BUSINESS_PROCESS_EMAIL_ADDRESS" } },
  ]);
  expect(second.steps[1]?.attempts[0]).toEqual(first.steps[1]?.attempts[0]);
  const secondFailure = second.steps[1]?.lastFailureId;
  if (secondFailure == null) throw new Error("У повторного отказа нет идентификатора");
  expect(secondFailure).not.toBe(firstFailure);
  expect((await call(request, "notifications", {})).notifications).toMatchObject([
    { subject },
    { subject },
  ]);
  expect(await callError(request, "business-processes/runs/retry", retry)).toMatchObject({
    status: 400,
    code: "BUSINESS_PROCESS_FAILURE_CHANGED",
  });
  await drain(request);
  expect(await call(request, "business-processes/runs/detail", { id })).toEqual(second);

  const address = uniqueEmail("process");
  await call(request, "clients/edit", {
    id: clientId,
    name: "Вера",
    gender: "FEMALE",
    contacts: [{ type: "EMAIL", value: address, isPrimary: true }],
  });
  await call(request, "business-processes/runs/retry", { runId: id, lastFailureId: secondFailure });
  await drain(request);

  const recovered = await onlyRun(request);
  expect(recovered.run).toMatchObject({ id, state: "SUCCEEDED" });
  expect(recovered.version).toEqual(first.version);
  expect(recovered.steps[0]).toEqual(first.steps[0]);
  expect(recovered.steps).toMatchObject([
    { nodeId: start, state: "SUCCEEDED" },
    { nodeId: email, state: "SUCCEEDED", email: { status: "SENT" } },
    { nodeId: end, state: "SUCCEEDED" },
  ]);
  expect(recovered.steps[1]?.attempts.slice(0, 2)).toEqual(second.steps[1]?.attempts);
  expect(recovered.steps[1]?.attempts[2]).toMatchObject({ attemptNumber: 3, error: null });
  await mailFor(request, address, /Срок вашего абонемента закончился\./u, 2_000);
});

scenario("BP03 отключение прекращает новые запуски истечения", async ({ request }) => {
  await setClock(request, "2053-01-01T09:00:00Z");
  const [capabilities, catalog] = await Promise.all([
    call(request, "business-processes/editor-capabilities", { eventType: "MembershipExpired" }),
    call(request, "business-processes/catalog", undefined),
  ]);
  expect(capabilities.selectedEvent).toMatchObject({ eventType: "MembershipExpired" });
  expect(capabilities.selectedEvent?.nodeTypes).toContain("membership_close");
  expect(catalog.templates).toContainEqual(
    expect.objectContaining({ key: "close_expired", eventType: "MembershipExpired" }),
  );

  const draft = await call(request, "business-processes/install-template", {
    templateKey: "close_expired",
  });
  const detail = await call(request, "business-processes/detail", { id: draft.id });
  const published = await call(request, "business-processes/publish", {
    id: draft.id,
    expectedDraftRevision: draft.draftRevision,
    expectedBindingRevision: detail.bindingRevision,
  });
  const disable = { id: draft.id, expectedBindingRevision: published.bindingRevision };
  await call(request, "business-processes/disable", disable);
  expect(await callError(request, "business-processes/disable", disable)).toMatchObject({
    code: "BUSINESS_PROCESS_BINDING_REVISION_CONFLICT",
  });

  const { clientId, groupId } = await clientInGroup(request);
  const membershipId = await issue(request, clientId, groupId, { durationUnit: "DAYS" });
  await setClock(request, "2053-01-02T09:00:00Z");
  await runJob(request, "memberships");
  await drain(request);
  expect(await call(request, "business-processes/runs/list", { processId: draft.id })).toEqual({
    items: [],
    total: 0,
  });
  expect(await stateOf(request, clientId, membershipId)).toMatchObject({
    type: "active",
    termPosition: "EXPIRED",
  });
});

/** История единственного запуска организации, включая шаги. */
async function onlyRun(request: APIRequestContext) {
  const { items, total } = await call(request, "business-processes/runs/list", {});
  expect(total).toBe(1);
  const [run] = items;
  if (run === undefined) throw new Error("В истории организации нет запуска");
  return call(request, "business-processes/runs/detail", { id: run.id });
}
