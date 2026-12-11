import { describe, expect, it } from "vitest";
import { BusinessProcessLayoutSchema, endpoints } from "./generated/contracts";

const id = "01912345-0000-7000-8000-000000000001";
const emailNodeId = "01912345-0000-7000-8000-000000000002";
const endNodeId = "01912345-0000-7000-8000-000000000003";

describe("контракты бизнес-процессов", () => {
  it("принимает только UUID в ключах расположения узлов", () => {
    const position = { x: 0, y: 0 };
    expect(
      BusinessProcessLayoutSchema.safeParse({
        positions: { "not-a-node": position },
        viewport: null,
      }).success,
    ).toBe(false);
    for (const key of [id, id.replaceAll("-", "")]) {
      const valid = { positions: { [key]: position }, viewport: null };
      expect(BusinessProcessLayoutSchema.parse(valid)).toEqual(valid);
    }
  });

  it("разбирает вложенное условие незавершённого черновика", () => {
    const save = endpoints["business-processes/save-draft"];
    const body = {
      id,
      name: "Проверка срока",
      expectedDraftRevision: 7,
      definition: {
        schemaVersion: 1,
        eventType: "MembershipExpired",
        nodes: [
          {
            type: "condition",
            id,
            condition: {
              type: "all",
              conditions: [
                { type: "any", conditions: [{ type: "compare", comparison: { value: null } }] },
              ],
            },
          },
        ],
      },
      layout: { positions: {} },
    };
    expect(save.request.parse(body)).toEqual(body);
    expect(save.response.safeParse({ ...body, draftRevision: 8 }).success).toBe(false);
  });

  it("читает историческую версию с её расположением и ожиданием SMTP", () => {
    const detail = endpoints["business-processes/runs/detail"];
    expect(detail).toMatchObject({ method: "GET", in: "query" });
    expect(detail.request.parse({ id })).toEqual({ id });

    const version = { id, versionNumber: 2, publishedAt: "2026-01-01T10:00:00Z" };
    const layout = { positions: { [id]: { x: 2, y: -3 } }, viewport: null };
    const history = {
      run: {
        id,
        processId: id,
        processName: "Проверка срока",
        eventType: "MembershipExpired",
        version,
        source: null,
        state: "WAITING_EMAIL",
        waitingEmailStatus: "PENDING",
        createdAt: version.publishedAt,
        startedAt: version.publishedAt,
        finishedAt: null,
      },
      version: {
        ...version,
        layout,
        definition: {
          schemaVersion: 1,
          eventType: "MembershipExpired",
          startNodeId: id,
          nodes: [
            { type: "start", id, next: emailNodeId },
            {
              type: "email_send",
              id: emailNodeId,
              recipient: { type: "client_primary_email" },
              subject: [{ type: "text", text: "Абонемент истёк" }],
              text: [{ type: "field", field: "membership_name" }],
              next: endNodeId,
            },
            { type: "end", id: endNodeId },
          ],
        },
      },
      currentNodeId: emailNodeId,
      nextAttemptAt: null,
      steps: [
        {
          id,
          nodeId: emailNodeId,
          state: "WAITING_EMAIL",
          startedAt: version.publishedAt,
          finishedAt: null,
          lastFailureId: null,
          result: null,
          email: { id, status: "PENDING" },
          attempts: [],
        },
      ],
    };
    expect(detail.response.parse(history)).toEqual(history);
    expect(detail.response.safeParse({ ...history, version }).success).toBe(false);
  });
});
