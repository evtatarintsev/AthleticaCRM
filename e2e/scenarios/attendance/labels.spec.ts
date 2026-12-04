import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import {
  addToGroup,
  createClient,
  createGroup,
  createSession,
  todayInOrg,
} from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("A05 метки посещения: создание, правка, архив, восстановление", async ({ request }) => {
  const id = uuidv7();
  await call(request, "attendance-labels/create", { id, name: "Травма", scope: "ABSENT" });
  await call(request, "attendance-labels/update", { id, name: "Травма, справка", position: 1 });
  snap("после правки", await call(request, "attendance-labels/list", {}));
  snap(
    "дубль названия",
    await callError(request, "attendance-labels/create", {
      id: uuidv7(),
      name: "Болеет",
      scope: "ANY",
    }),
  );
  snap(
    "пустое название",
    await callError(request, "attendance-labels/create", { id: uuidv7(), name: " ", scope: "ANY" }),
  );

  await call(request, "attendance-labels/archive", { id });
  const active = await call(request, "attendance-labels/list", {});
  expect(active.labels.map((l) => l.id)).not.toContain(id);
  snap("с архивными", await call(request, "attendance-labels/list", { includeArchived: true }));

  const groupId = await createGroup(request, "Взрослые");
  const clientId = await createClient(request, "Вера");
  await addToGroup(request, clientId, groupId);
  const sessionId = await createSession(request, groupId, todayInOrg());
  snap(
    "архивная метка в отметке",
    await callError(request, "sessions/journal/mark", {
      sessionId,
      clientId,
      presence: "ABSENT",
      labelIds: [id],
    }),
  );
  const stranger = await otherOrganization();
  snap(
    "архив метки другой организации",
    await callError(stranger.api, "attendance-labels/restore", { id }),
  );

  await call(request, "attendance-labels/restore", { id });
  const journal = await call(request, "sessions/journal/mark", {
    sessionId,
    clientId,
    presence: "ABSENT",
    labelIds: [id],
  });
  expect(journal.participants[0]?.labels.map((l) => l.name)).toEqual(["Травма, справка"]);
});
