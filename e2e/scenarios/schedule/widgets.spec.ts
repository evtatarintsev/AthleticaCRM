import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createGroup } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("S09 виджеты расписания: создание, правка, ключ, удаление", async ({ request, owner }) => {
  const groupId = await createGroup(request, "Взрослые");
  const id = uuidv7();
  const created = await call(request, "schedule-widgets/create", { id, name: "Сайт" });
  snap("создан", created);
  snap(
    "после правки",
    await call(request, "schedule-widgets/edit", {
      id,
      name: "Сайт клуба",
      enabled: true,
      horizon: 7,
      showCoaches: true,
      showHall: false,
      showDisciplines: false,
      excludedGroupIds: [groupId],
    }),
  );
  snap("список", await call(request, "schedule-widgets/list", undefined));

  const regenerated = await call(request, "schedule-widgets/regenerate-key", { id });
  expect(regenerated.publicKey).not.toBe(created.publicKey);
  snap(
    "старый ключ",
    await callError(request, "public/schedule-widget", { key: created.publicKey }),
  );
  await call(request, "public/schedule-widget", { key: regenerated.publicKey });

  const clerk = await employee(owner, "Администратор");
  snap(
    "без права на виджеты",
    await callError(clerk.api, "schedule-widgets/create", { id: uuidv7(), name: "Свой" }),
  );
  const stranger = await otherOrganization();
  snap("чужой виджет", await callError(stranger.api, "schedule-widgets/detail", { id }));
  snap("удаление чужого", await callError(stranger.api, "schedule-widgets/delete", { id }));

  await call(request, "schedule-widgets/delete", { id });
  expect((await call(request, "schedule-widgets/list", undefined)).widgets).toEqual([]);
  snap(
    "ключ удалённого",
    await callError(request, "public/schedule-widget", { key: regenerated.publicKey }),
  );
});
