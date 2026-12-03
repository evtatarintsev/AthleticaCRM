import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { SendEmployeeAccessRequestSchema } from "@/api/generated/contracts";
import { ru } from "@/i18n/ru";
import { appServer, center, empty, json, openApp, session } from "@/test/app";

/** Первый элемент [items] или ошибка, если список пуст — для строгого `noUncheckedIndexedAccess`. */
function first<T>(items: readonly T[]): T {
  const [item] = items;
  if (item === undefined) {
    throw new Error("список пуст");
  }
  return item;
}

const anna = {
  id: "0199a0b2-7c3e-7d2a-9f10-000000000401",
  name: "Анна Иванова",
  avatarId: null,
  isOwner: true,
  status: "ACTIVE",
  lastSeenAt: new Date(Date.now() - 2 * 60_000).toISOString(),
  online: true,
  joinedAt: "2024-01-01T00:00:00Z",
  roles: [{ id: "0199a0b2-7c3e-7d2a-9f10-000000000301", name: "Тренер" }],
  phoneNo: "+79990000000",
  email: "anna@example.com",
};
const boris = {
  id: "0199a0b2-7c3e-7d2a-9f10-000000000402",
  name: "Борис Петров",
  avatarId: null,
  isOwner: false,
  status: "NO_ACCESS",
  lastSeenAt: null,
  online: false,
  joinedAt: "2024-02-01T00:00:00Z",
  roles: [{ id: "0199a0b2-7c3e-7d2a-9f10-000000000302", name: "Администратор" }],
  phoneNo: null,
  email: "boris@example.com",
};

const vera = {
  ...boris,
  id: "0199a0b2-7c3e-7d2a-9f10-000000000405",
  name: "Вера Не входила",
  status: "INVITED",
  email: "vera@example.com",
};
const gleb = {
  ...boris,
  id: "0199a0b2-7c3e-7d2a-9f10-000000000406",
  name: "Глеб Заблокирован",
  status: "BLOCKED",
  lastSeenAt: new Date(Date.now() - 3 * 3_600_000).toISOString(),
  email: "gleb@example.com",
};

/** Детали сотрудника [employee] для ответа `employees/detail`. */
function detailOf(employee: typeof anna | typeof boris) {
  return {
    ...employee,
    grantedPermissions: [],
    revokedPermissions: [],
    allBranchesAccess: true,
    branchIds: [],
  };
}

/** Сервер со списком сотрудников, ролями и филиалами в памяти; сессия владельца при [isOwner]. */
function employeesServer(isOwner = true) {
  return appServer({
    "auth/me": () => json({ ...session(), isOwner }),
    "employees/list": () => json({ employees: [anna, boris, vera, gleb], total: 4 }),
    "employees/roles": () => json({ roles: [] }),
    "branches/list": () => json({ branches: [center] }),
    "employees/detail": ({ query }) => {
      const id = query.get("id");
      return json(detailOf(id === boris.id ? boris : anna));
    },
    "employees/send-access": () => empty(),
  });
}

describe("список сотрудников", () => {
  // Список рендерит таблицу для широких экранов и карточки для узких одновременно (переключение
  // между ними — только классами Tailwind), поэтому в jsdom каждая запись присутствует в DOM дважды;
  // тексты и кнопки строк ищутся через `getAllBy…`, как и в `app/router.test.tsx` для навигации.
  it("показывает сотрудников с ролями, статусом и контактом", async () => {
    openApp("/employees", employeesServer().fetch);

    expect((await screen.findAllByText(anna.name))[0]).toBeVisible();
    expect(screen.getAllByText(boris.name)[0]).toBeVisible();
    expect(screen.getAllByText(ru["employees.statusActive"]).length).toBeGreaterThan(0);
    expect(screen.getAllByText(ru["employees.statusNoAccess"]).length).toBeGreaterThan(0);
    expect(screen.getAllByText("Администратор").length).toBeGreaterThan(0);
  });

  it("показывает владельца на месте ролей, а не рядом с именем", async () => {
    openApp("/employees", employeesServer().fetch);

    const names = await screen.findAllByText(anna.name);
    names.forEach((name) => {
      expect(name.parentElement).not.toHaveTextContent(ru["employees.owner"]);
    });
    const row = first(
      screen.getAllByRole("row").filter((r) => within(r).queryByText(anna.name) !== null),
    );
    const cells = within(row).getAllByRole("cell");
    expect(within(first(cells.slice(3))).getByText(ru["employees.owner"])).toBeVisible();
    expect(screen.queryAllByText("Тренер")).toHaveLength(0);
  });

  it("фильтрует по тексту поиска", async () => {
    openApp("/employees", employeesServer().fetch);
    const user = userEvent.setup();

    await screen.findAllByText(anna.name);
    await user.type(screen.getByPlaceholderText(ru["employees.searchPlaceholder"]), "Борис");

    expect(screen.queryAllByText(anna.name)).toHaveLength(0);
    expect(screen.getAllByText(boris.name)[0]).toBeVisible();
  });

  it("быстрый фильтр «только активные» скрывает заблокированных и без доступа", async () => {
    openApp("/employees", employeesServer().fetch);
    const user = userEvent.setup();

    await screen.findAllByText(boris.name);
    await user.click(screen.getByRole("button", { name: ru["employees.filterOnlyActive"] }));

    expect(screen.queryAllByText(boris.name)).toHaveLength(0);
    expect(screen.queryAllByText(gleb.name)).toHaveLength(0);
    expect(screen.getAllByText(anna.name)[0]).toBeVisible();
    expect(screen.getAllByText(vera.name)[0]).toBeVisible();
  });

  it("показывает четыре статуса, отметку «В сети» и время активности", async () => {
    openApp("/employees", employeesServer().fetch);

    await screen.findAllByText(anna.name);
    const rowOf = (name: string) =>
      first(screen.getAllByRole("row").filter((r) => within(r).queryByText(name) !== null));
    expect(within(rowOf(anna.name)).getByText(ru["employees.online"])).toBeVisible();
    expect(within(rowOf(vera.name)).getByText(ru["employees.statusInvited"])).toBeVisible();
    expect(within(rowOf(vera.name)).queryByText(ru["employees.online"])).toBeNull();
    expect(within(rowOf(gleb.name)).getByText(ru["employees.statusBlocked"])).toBeVisible();
    expect(within(rowOf(gleb.name)).getByText("3 часа назад")).toBeVisible();
  });

  it("отправляет доступ неактивному сотруднику прямо из списка", async () => {
    const api = employeesServer();
    openApp("/employees", api.fetch);
    const user = userEvent.setup();

    await screen.findAllByText(boris.name);
    const sendAccessButton = first(
      screen.getAllByRole("button", {
        name: ru["employees.sendAccessFor"].replace("{name}", boris.name),
      }),
    );
    await user.click(sendAccessButton);
    const dialog = await screen.findByRole("dialog", { name: ru["employees.sendAccess"] });
    expect(within(dialog).getByLabelText(ru["employees.sendAccessEmail"])).toHaveValue(boris.email);
    await user.type(within(dialog).getByLabelText(ru["employees.sendAccessPassword"]), "secret123");
    await user.click(within(dialog).getByRole("button", { name: ru["employees.sendAccess"] }));

    await screen.findAllByText(boris.name);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    const [sent] = api
      .to("employees/send-access")
      .map((r) => SendEmployeeAccessRequestSchema.parse(r.body));
    expect(sent).toMatchObject({ employeeId: boris.id, email: boris.email, password: "secret123" });
  });

  it("не-владельцу не показывает добавление сотрудника и отправку доступа", async () => {
    openApp("/employees", employeesServer(false).fetch);

    await screen.findAllByText(boris.name);
    expect(screen.queryByRole("link", { name: ru["employees.add"] })).not.toBeInTheDocument();
    expect(
      screen.queryAllByRole("button", {
        name: ru["employees.sendAccessFor"].replace("{name}", boris.name),
      }),
    ).toHaveLength(0);
  });

  it("клик по сотруднику открывает панель карточки с контактами и ролями", async () => {
    openApp("/employees", employeesServer().fetch);
    const user = userEvent.setup();

    const nameLink = first(await screen.findAllByText(anna.name));
    await user.click(nameLink);

    const card = within(await screen.findByRole("dialog", { name: anna.name }));
    expect(await card.findByText(anna.email)).toBeVisible();
    expect(card.getByText(anna.phoneNo)).toBeVisible();
    expect(card.queryByText("Тренер")).not.toBeInTheDocument();
    expect(card.getByText(ru["employees.owner"]).closest("section")).toHaveTextContent(
      ru["employees.columnRoles"],
    );
    expect(
      card.queryByRole("button", { name: ru["employees.sendAccess"] }),
    ).not.toBeInTheDocument();
  });
});
