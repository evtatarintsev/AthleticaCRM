import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createDiscipline, createEmployee, createGroup } from "../../support/data";
import { expect, scenario, uniqueEmail } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("S01 группы: создание, правка, дисциплины, преподаватели, списки", async ({ request }) => {
  const yoga = await createDiscipline(request, "Йога");
  const pilates = await createDiscipline(request, "Пилатес");
  const coach = await createEmployee(request, "Тренер", uniqueEmail("coach"));
  const groupId = uuidv7();
  snap(
    "создана",
    await call(request, "groups/create", {
      id: groupId,
      name: "Утро",
      disciplineIds: [yoga],
      employeeIds: [coach],
    }),
  );
  snap(
    "после правки",
    await call(request, "groups/edit", {
      id: groupId,
      name: "Утренняя",
      disciplineIds: [yoga],
      employeeIds: [coach],
      shownInWidgets: false,
    }),
  );
  await call(request, "groups/set-disciplines", { groupId, disciplineIds: [pilates] });
  await call(request, "groups/set-employees", { groupId, employeeIds: [] });
  const detail = await call(request, "groups/detail", { id: groupId });
  snap("карточка", detail);
  expect(detail.disciplines.map((d) => d.id)).toEqual([pilates]);
  expect(detail.employees).toEqual([]);

  await createGroup(request, "Вечер");
  snap("список", await call(request, "groups/list", {}));
  const filtered = await call(request, "groups/list", { disciplineIds: [pilates] });
  expect(filtered.groups.map((g) => g.id)).toEqual([groupId]);
  const byName = await call(request, "groups/list", { name: "веч" });
  expect(byName.groups.map((g) => g.name)).toEqual(["Вечер"]);
  expect(byName.total).toBe(2);
  snap("для выбора", await call(request, "groups/list-for-select", undefined));

  snap(
    "дубль названия",
    await callError(request, "groups/create", { id: uuidv7(), name: "Вечер" }),
  );
  const stranger = await otherOrganization();
  const foreignDiscipline = await createDiscipline(stranger.api, "Бокс");
  snap(
    "дисциплина другой организации",
    await callError(request, "groups/set-disciplines", {
      groupId,
      disciplineIds: [foreignDiscipline],
    }),
  );
  snap(
    "группа другой организации",
    await callError(stranger.api, "groups/detail", { id: groupId }),
  );
  expect((await call(request, "groups/detail", { id: groupId })).name).toBe("Утренняя");
});
