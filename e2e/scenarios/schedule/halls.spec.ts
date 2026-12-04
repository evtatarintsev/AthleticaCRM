import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createGroup, todayInOrg } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("S07 залы: создание, правка, удаление", async ({ request }) => {
  const small = uuidv7();
  const big = uuidv7();
  await call(request, "halls/create", { id: small, name: "Малый" });
  await call(request, "halls/create", { id: big, name: "Большой" });
  await call(request, "halls/update", { id: small, name: "Малый зал" });
  snap("после правки", await call(request, "halls/list", undefined));
  snap(
    "дубль названия",
    await callError(request, "halls/create", { id: uuidv7(), name: "Большой" }),
  );

  const groupId = await createGroup(request, "Взрослые");
  await call(request, "sessions/create", {
    id: uuidv7(),
    groupId,
    date: todayInOrg(),
    startTime: "10:00:00",
    endTime: "11:00:00",
    hallId: big,
    employeeIds: [],
  });
  snap("удаление зала с занятиями", await callError(request, "halls/delete", { ids: [big] }));
  const stranger = await otherOrganization();
  snap(
    "правка зала другой организации",
    await callError(stranger.api, "halls/update", { id: small, name: "Чужой" }),
  );

  await call(request, "halls/delete", { ids: [small] });
  const { halls } = await call(request, "halls/list", undefined);
  expect(halls.map((h) => h.id)).not.toContain(small);
  expect(halls.map((h) => h.id)).toContain(big);
});
