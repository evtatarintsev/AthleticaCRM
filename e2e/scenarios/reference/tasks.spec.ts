import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { employee, otherOrganization } from "../../support/actors";
import { call, callError, type ResponseOf } from "../../support/api";
import { createClient, upload } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

/** Записи журнала аудита без сетевого адреса и сырых данных: они зависят от окружения стенда. */
function auditView(log: ResponseOf<"audit/log">) {
  return log.items.map(({ username, actionType, description, entityType, subject }) => ({
    username,
    actionType,
    description,
    entityType,
    subject,
  }));
}

scenario("R15 журнал аудита с фильтрами", async ({ owner, request }) => {
  const coach = await employee(owner, "Тренер");
  await createClient(coach.api, "Жанна");
  await createClient(request, "Инна");

  const all = await call(request, "audit/log", {});
  expect(all.items.filter((i) => i.entityType === "client")).toHaveLength(2);
  snap(
    "по сотруднику",
    auditView(
      await call(request, "audit/log", {
        userId: (await call(coach.api, "auth/me", undefined)).id,
      }),
    ),
  );
  snap(
    "по сущности и действию",
    auditView(await call(request, "audit/log", { entityType: "client", actionType: "create" })),
  );
  snap("сотрудники журнала", await call(request, "audit/log/users", undefined));

  const stranger = await otherOrganization();
  expect((await call(stranger.api, "audit/log", {})).items.map((i) => i.entityType)).not.toContain(
    "client",
  );
  snap("неверная дата фильтра", await callError(request, "audit/log", { from: "не дата" }));
});

scenario(
  "R16 задачи: создание, назначение, статус, вложения и видимость",
  async ({ owner, request }) => {
    const coach = await employee(owner, "Тренер");
    const clientId = await createClient(request, "Зоя");
    const mine = uuidv7();
    await call(request, "tasks/create", {
      id: mine,
      title: "Позвонить Зое",
      description: "Уточнить расписание",
      clientId,
      dueDate: "2030-01-15T09:00:00Z",
      dueDateEnd: null,
    });
    const forCoach = uuidv7();
    await call(request, "tasks/create", {
      id: forCoach,
      title: "Подготовить зал",
      description: "",
      clientId: null,
      dueDate: null,
      dueDateEnd: null,
      assigneeId: coach.id,
    });
    await call(request, "tasks/update", {
      id: mine,
      title: "Позвонить Зое",
      description: "Уточнить расписание на март",
      clientId,
      dueDate: "2030-01-16T09:00:00Z",
      dueDateEnd: "2030-01-16T10:00:00Z",
    });
    expect(await call(request, "tasks/status", { taskIds: [mine], status: "IN_PROGRESS" })).toEqual(
      {
        updated: 1,
      },
    );
    const uploadId = await upload(request, {
      name: "plan.txt",
      mimeType: "text/plain",
      buffer: Buffer.from("план"),
    });
    await call(request, "tasks/attach", { taskId: mine, uploadId });
    snap("задача с вложением", await call(request, "tasks/detail", { taskId: mine }));
    await call(request, "tasks/detach", { taskId: mine, uploadId });
    snap("все задачи", await call(request, "tasks/list", {}));

    const admin = await employee(owner, "Администратор");
    await call(request, "tasks/assign", { taskIds: [mine], assigneeId: admin.id });
    snap("задачи тренера", await call(coach.api, "tasks/list", {}));
    await call(coach.api, "tasks/status", { taskIds: [forCoach], status: "COMPLETED" });
    snap(
      "чужая задача тренеру",
      await callError(coach.api, "tasks/update", {
        id: mine,
        title: "Поправил",
        description: "",
        clientId: null,
        dueDate: null,
        dueDateEnd: null,
      }),
    );
    snap("чужая задача в карточке", await callError(coach.api, "tasks/detail", { taskId: mine }));

    await call(request, "tasks/unassign", { taskIds: [forCoach] });
    snap(
      "после снятия исполнителя",
      await call(request, "tasks/list", { statuses: ["COMPLETED"] }),
    );
    expect((await call(coach.api, "tasks/list", {})).tasks.map((t) => t.id)).toEqual([forCoach]);

    const stranger = await otherOrganization();
    const strangerTask = uuidv7();
    await call(stranger.api, "tasks/create", {
      id: strangerTask,
      title: "Чужая задача",
      description: "",
      clientId: null,
      dueDate: null,
      dueDateEnd: null,
    });
    snap("клиент и исполнитель другой организации", {
      create: await callError(stranger.api, "tasks/create", {
        id: uuidv7(),
        title: "С чужим клиентом",
        description: "",
        clientId,
        dueDate: null,
        dueDateEnd: null,
      }),
      update: await callError(stranger.api, "tasks/update", {
        id: strangerTask,
        title: "Чужая задача",
        description: "",
        clientId,
        dueDate: null,
        dueDateEnd: null,
      }),
      assignee: await callError(stranger.api, "tasks/create", {
        id: uuidv7(),
        title: "С чужим исполнителем",
        description: "",
        clientId: null,
        dueDate: null,
        dueDateEnd: null,
        assigneeId: coach.id,
      }),
    });
    expect(
      (await call(stranger.api, "tasks/list", {})).tasks.map((t) => [t.id, t.clientId]),
    ).toEqual([[strangerTask, null]]);
  },
);
