import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp, session } from "@/test/app";

/** Поддельный сервер, где у сессии право на баланс организации: ей видны все пункты настроек. */
const ownerServer = () =>
  appServer({
    "auth/me": () => json(session(undefined, undefined, undefined, ["CAN_MANAGE_ORG_BALANCE"])),
  });

describe("страница настроек", () => {
  it("пункты с экраном — ссылки веб-клиента, заготовки без экрана — без ссылки", async () => {
    openApp("/settings", ownerServer().fetch);

    const links = await screen.findAllByRole("link", { name: /./ });
    const settingsLinks = links.filter((link) =>
      (link.getAttribute("href") ?? "").includes("/settings"),
    );
    const hrefs = settingsLinks.map((link) => link.getAttribute("href"));
    expect(hrefs).toEqual(
      expect.arrayContaining([
        "/settings?panel=edit-profile",
        "/settings?panel=switch-branch",
        "/settings?panel=security",
        "/settings?panel=branches",
        "/settings?panel=disciplines",
        "/settings?panel=halls",
        "/settings?panel=roles",
        "/settings?panel=client-sources",
        "/settings?panel=client-additional-attributes",
        "/settings?panel=client-import",
        "/settings?panel=tariffs",
        "/settings?panel=basic",
        "/settings?panel=org-balance",
        "/settings/activity-log",
        "/settings/channels",
      ]),
    );
    expect(screen.queryByRole("link", { name: new RegExp(ru["settings.itemRanks"]) })).toBeNull();
  });

  it("баланс организации скрыт без права на него", async () => {
    openApp("/settings?panel=org-balance", appServer({}).fetch);

    await screen.findByRole("heading", { level: 1, name: ru["settings.title"] });
    expect(
      screen.queryByRole("link", { name: new RegExp(ru["settings.itemOrgBalance"]) }),
    ).toBeNull();
    expect(screen.queryByRole("dialog", { name: ru["orgBalance.title"] })).toBeNull();
  });

  it("каждый пункт веб-клиента открывает свою страницу", async () => {
    const user = userEvent.setup();
    const { history } = openApp("/settings", ownerServer().fetch);
    const titles = [ru["settings.itemActivityLog"], ru["settings.itemChannels"]];
    for (const title of titles) {
      await screen.findByRole("heading", { level: 1, name: ru["settings.title"] });
      await user.click(await screen.findByRole("link", { name: new RegExp(title) }));
      await waitFor(() => {
        expect(history.location.pathname).not.toBe("/settings");
      });
      expect(screen.queryByRole("heading", { name: ru["notFound.title"] })).toBeNull();
      expect(await screen.findByRole("heading", { level: 1 })).toBeVisible();
      history.push("/settings");
    }
  }, 15000);

  it("пункты разделов «Пользователь», «Основное», «Клиенты», роли и тарифы открывают панель на странице", async () => {
    const user = userEvent.setup();
    const { history } = openApp("/settings", ownerServer().fetch);
    const items = [
      [ru["settings.itemEditProfile"], ru["profile.title"]],
      [ru["settings.itemSecurity"], ru["security.title"]],
      [ru["settings.itemSwitchBranch"], ru["branch.title"]],
      [ru["settings.itemBasicSettings"], ru["orgSettings.title"]],
      [ru["settings.itemOrgBalance"], ru["orgBalance.title"]],
      [ru["settings.itemBranches"], ru["branches.title"]],
      [ru["settings.itemDisciplines"], ru["disciplines.title"]],
      [ru["settings.itemHalls"], ru["halls.title"]],
      [ru["settings.itemRoles"], ru["roles.title"]],
      [ru["settings.itemClientSources"], ru["leadSources.title"]],
      [ru["settings.itemClientAdditionalAttributes"], ru["customFields.title"]],
      [ru["settings.itemClientImport"], ru["import.title"]],
      [ru["settings.itemSubscriptionTemplates"], ru["tariffs.title"]],
    ] as const;
    for (const [item, title] of items) {
      await user.click(await screen.findByRole("link", { name: new RegExp(item) }));
      expect(await screen.findByRole("dialog", { name: title })).toBeInTheDocument();
      expect(history.location.pathname).toBe("/settings");
      await user.keyboard("{Escape}");
      await waitFor(() => {
        expect(screen.queryByRole("dialog", { name: title })).toBeNull();
      });
    }
  }, 15000);
});

describe("поиск в настройках", () => {
  /** Заголовки видимых разделов настроек. */
  const sectionHeadings = () =>
    screen.queryAllByRole("heading", { level: 2 }).map((heading) => heading.textContent);

  /** Открывает настройки и вводит [query] в поле поиска. */
  const search = async (query: string) => {
    const user = userEvent.setup();
    const result = openApp("/settings", ownerServer().fetch);
    const field = await screen.findByRole("searchbox", { name: ru["settings.search"] });
    await user.type(field, query);
    return { user, field, ...result };
  };

  it("оставляет только подходящие пункты и разделы с ними", async () => {
    await search("пароль");

    expect(sectionHeadings()).toEqual([ru["settings.sectionUser"]]);
    expect(
      screen.getByRole("link", { name: new RegExp(ru["settings.itemSecurity"]) }),
    ).toBeVisible();
    expect(
      screen.queryByRole("link", { name: new RegExp(ru["settings.itemEditProfile"]) }),
    ).toBeNull();
  });

  it("находит пункт по ключевому слову", async () => {
    await search("валюта");

    expect(
      screen.getByRole("link", { name: new RegExp(ru["settings.itemBasicSettings"]) }),
    ).toBeVisible();
  });

  it("не различает регистр, «ё» и «е»", async () => {
    await search("СЧЕТ");

    expect(
      screen.getByRole("link", { name: new RegExp(ru["settings.itemOrgBalance"]) }),
    ).toBeVisible();
  });

  it("сообщает, что ничего не найдено", async () => {
    await search("абракадабра");

    expect(sectionHeadings()).toEqual([]);
    expect(screen.getByText("Ничего не найдено по запросу «абракадабра»")).toBeVisible();
  });

  it("Esc очищает запрос", async () => {
    const { user, field } = await search("пароль");

    await user.keyboard("{Escape}");

    expect(field).toHaveValue("");
    expect(sectionHeadings()).toContain(ru["settings.sectionBasic"]);
  });

  it("запрос остаётся после открытия и закрытия панели", async () => {
    const { user, field } = await search("залы");

    await user.click(screen.getByRole("link", { name: new RegExp(ru["settings.itemHalls"]) }));
    expect(await screen.findByRole("dialog", { name: ru["halls.title"] })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: ru["halls.title"] })).toBeNull();
    });

    expect(field).toHaveValue("залы");
    expect(sectionHeadings()).toEqual([ru["settings.sectionBasic"]]);
  });
});
