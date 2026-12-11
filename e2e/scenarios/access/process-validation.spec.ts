import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { call, callError } from "../../support/api";
import { expect, scenario } from "../../support/fixtures";

scenario(
  "BP04 проверка схемы возвращает адреса полей, сохраняя активную версию",
  async ({ request }) => {
    const draft = await call(request, "business-processes/create", {
      name: "Проверка письма",
      eventType: "MembershipExpired",
    });
    const start = uuidv7();
    const email = uuidv7();
    const end = uuidv7();
    const before = await call(request, "business-processes/detail", { id: draft.id });
    const definition = {
      ...draft.definition,
      startNodeId: start,
      nodes: [
        { id: start, type: "start", next: email },
        { id: email, type: "email_send", next: end },
        { id: end, type: "end" },
      ],
    } as const;
    const { issues } = await call(request, "business-processes/validate", { definition });
    expect(issues).toEqual(
      ["recipient", "subject", "text"].map((path) => ({
        code: "BUSINESS_PROCESS_INCOMPLETE",
        scope: "node",
        target: { kind: "field", nodeId: email, path },
      })),
    );
    expect(
      await callError(request, "business-processes/preview", {
        definition,
        membershipId: uuidv7(),
      }),
    ).toMatchObject({ status: 400, code: "BUSINESS_PROCESS_INCOMPLETE" });
    expect(await call(request, "business-processes/detail", { id: draft.id })).toEqual(before);
  },
);
