import { uuidv7 } from "../../../crm/web/src/lib/uuid";
import { anonymous, employee, logIn, otherOrganization } from "../../support/actors";
import { call, callError } from "../../support/api";
import { createCashAccount, createClient, createGroup } from "../../support/data";
import { expect, scenario } from "../../support/fixtures";
import { snap } from "../../support/snap";

scenario("P09 роли: создание, изменение и права сотрудника по роли", async ({ owner, request }) => {
  const roleId = uuidv7();
  await call(request, "employees/roles/create", {
    id: roleId,
    name: "Администратор",
    permissions: ["CAN_VIEW_FINANCE"],
  });
  const admin = await employee(owner, "Администратор зала", { roleIds: [roleId] });
  expect((await call(admin.api, "auth/me", undefined)).permissions).toEqual(["CAN_VIEW_FINANCE"]);
  await call(request, "employees/roles/update", {
    id: roleId,
    name: "Старший администратор",
    permissions: ["CAN_VIEW_FINANCE", "CAN_VIEW_REPORTS"],
  });
  expect((await call(admin.api, "auth/me", undefined)).permissions).toEqual([
    "CAN_VIEW_FINANCE",
    "CAN_VIEW_REPORTS",
  ]);
  snap("roles", await call(request, "employees/roles", undefined));
  snap(
    "роль без прав на сотрудников",
    await callError(admin.api, "employees/roles/create", {
      id: uuidv7(),
      name: "Своя роль",
      permissions: ["CAN_MANAGE_FINANCE"],
    }),
  );
});

scenario("P10 P17 сотрудник: создание, правка, доступ и вход", async ({ owner, request }) => {
  const coach = await employee(owner, "Тренер");
  const { id } = coach;
  await call(request, "employees/update", {
    id,
    name: "Старший тренер",
    phoneNo: "+79990001122",
    email: coach.email,
  });
  const me = await call(coach.api, "auth/me", undefined);
  expect(me.name).toBe("Старший тренер");
  expect(me.permissions).toEqual([]);
  expect(me.isOwner).toBe(false);
  snap("detail", await call(request, "employees/detail", { id }));
  const { employees } = await call(request, "employees/list", undefined);
  expect(employees.find((e) => e.id === id)?.lastSeenAt).not.toBeNull();
  snap(
    "list",
    employees.map(({ name, isOwner, status, roles, phoneNo, online }) => ({
      name,
      isOwner,
      status,
      roles,
      phoneNo,
      online,
    })),
  );
  const twin = await call(request, "employees/create", {
    id: uuidv7(),
    name: "Двойник",
    email: "twin@example.com",
  });
  expect(twin.email).toBe("twin@example.com");
  snap(
    "занятый логин",
    await callError(request, "employees/send-access", {
      employeeId: twin.id,
      email: owner.email,
      password: "Twin-pass-1",
    }),
  );
  snap(
    "создание сотрудника сотрудником",
    await callError(coach.api, "employees/create", { id: uuidv7(), name: "Помощник" }),
  );
  snap(
    "права себе без прав на сотрудников",
    await callError(coach.api, "employees/update", {
      id,
      name: "Старший тренер",
      email: coach.email,
      grantedPermissions: ["CAN_MANAGE_FINANCE"],
    }),
  );
  const guest = await anonymous();
  snap("присутствие без сессии", await callError(guest, "employees/list", undefined));
  await guest.dispose();
});

scenario("P11 выдача и отзыв права меняют доступ сразу", async ({ owner, request }) => {
  const cashier = await employee(owner, "Кассир");
  const journal = { from: "2026-01-01", to: "2026-01-31" };
  snap("без права", await callError(cashier.api, "finance/journal", journal));
  const update = { id: cashier.id, name: "Кассир", email: cashier.email };
  await call(request, "employees/update", { ...update, grantedPermissions: ["CAN_VIEW_FINANCE"] });
  expect((await call(cashier.api, "finance/journal", journal)).count).toBe(0);
  await call(request, "employees/update", { ...update, grantedPermissions: [] });
  snap("после отзыва", await callError(cashier.api, "finance/journal", journal));
});

scenario(
  "P11 право на бизнес-процессы меняется без повторного входа",
  async ({ owner, request }) => {
    const permission = "CAN_MANAGE_BUSINESS_PROCESSES";
    expect((await call(request, "auth/me", undefined)).permissions).toContain(permission);

    const role = { id: uuidv7(), name: "Менеджер задач" };
    await call(request, "employees/roles/create", { ...role, permissions: ["CAN_MANAGE_TASKS"] });
    const manager = await employee(owner, "Менеджер", { roleIds: [role.id] });
    const me = () => call(manager.api, "auth/me", undefined);
    expect((await me()).permissions).toEqual(["CAN_MANAGE_TASKS"]);

    const update = { id: manager.id, name: "Менеджер", email: manager.email, roleIds: [role.id] };
    await call(request, "employees/update", { ...update, grantedPermissions: [permission] });
    expect((await me()).permissions).toContain(permission);

    await call(request, "employees/update", update);
    expect((await me()).permissions).toEqual(["CAN_MANAGE_TASKS"]);
    await call(request, "employees/roles/update", {
      ...role,
      permissions: ["CAN_MANAGE_TASKS", permission],
    });
    expect((await me()).permissions).toContain(permission);

    await call(request, "employees/update", { ...update, revokedPermissions: [permission] });
    expect((await me()).permissions).toEqual(["CAN_MANAGE_TASKS"]);

    await call(request, "employees/update", update);
    expect((await me()).permissions).toContain(permission);
  },
);

scenario("P12 P13 сотрудник видит только свои филиалы", async ({ owner, request }) => {
  const { currentBranch } = await call(request, "auth/me", undefined);
  await createClient(request, "Клиент основного");
  const second = uuidv7();
  await call(request, "branches/create", { id: second, name: "Второй" });
  await call(request, "auth/switch-branch", { branchId: second });
  const secondClient = await createClient(request, "Клиент второго");
  const secondGroup = await createGroup(request, "Группа второго");
  const local = await employee(owner, "Тренер основного", { branchIds: [currentBranch.id] });
  snap("my-branches", await call(local.api, "auth/my-branches", undefined));
  const visible = await call(local.api, "clients/list", {});
  expect(visible.total).toBe(2);
  snap("clients", visible);
  expect((await call(local.api, "clients/detail", { id: secondClient })).name).toBe(
    "Клиент второго",
  );
  snap("группа чужого филиала", await callError(local.api, "groups/detail", { id: secondGroup }));
  snap(
    "переключение в чужой филиал",
    await callError(local.api, "auth/switch-branch", { branchId: second }),
  );
});

scenario("P14 сущности другой организации недоступны", async ({ request }) => {
  const clientId = await createClient(request, "Вера");
  const groupId = await createGroup(request, "Взрослые");
  const cashAccountId = await createCashAccount(request, "Касса");
  const { employeeId } = await call(request, "auth/me", undefined);
  const stranger = await otherOrganization();
  snap("refusals", {
    clientDetail: await callError(stranger.api, "clients/detail", { id: clientId }),
    clientEdit: await callError(stranger.api, "clients/edit", {
      id: clientId,
      name: "Взлом",
      gender: "FEMALE",
    }),
    groupDetail: await callError(stranger.api, "groups/detail", { id: groupId }),
    employeeDetail: await callError(stranger.api, "employees/detail", { id: employeeId }),
    cashAccountArchive: await callError(stranger.api, "finance/cash-accounts/archive", {
      id: cashAccountId,
      archived: true,
    }),
  });
  expect((await call(request, "clients/detail", { id: clientId })).name).toBe("Вера");
  expect((await call(stranger.api, "clients/list", {})).total).toBe(0);
});

scenario("P15 P16 блокировка сотрудника и его сессии", async ({ owner, request }) => {
  const coach = await employee(owner, "Тренер");
  const { items } = await call(request, "employees/sessions", { employeeId: coach.id });
  expect(items.length).toBe(1);
  await call(request, "employees/block", { employeeId: coach.id });
  expect((await coach.api.get("/api/auth/me")).status()).toBe(401);
  snap(
    "вход заблокированного",
    await callError(await anonymous(), "auth/branches", {
      username: coach.email,
      password: coach.password,
    }),
  );
  const { employeeId } = await call(request, "auth/me", undefined);
  snap("блокировка себя", await callError(request, "employees/block", { employeeId }));
  await call(request, "employees/unblock", { employeeId: coach.id });
  const again = await logIn(coach.email, coach.password);
  const sessions = await call(request, "employees/sessions", { employeeId: coach.id });
  expect(sessions.items.length).toBe(1);
  await call(request, "employees/sessions/terminate", {
    employeeId: coach.id,
    sessionId: sessions.items[0]?.id ?? "",
  });
  expect((await again.get("/api/auth/me")).status()).toBe(401);
  const fresh = await logIn(coach.email, coach.password);
  snap(
    "сессии без прав на сотрудников",
    await callError(fresh, "employees/sessions", { employeeId }),
  );
  snap(
    "блокировка без прав на сотрудников",
    await callError(fresh, "employees/block", { employeeId: coach.id }),
  );
});
