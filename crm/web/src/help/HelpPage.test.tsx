import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { ru } from "@/i18n/ru";
import { appServer, json, openApp, type FakeRequest } from "@/test/app";

const list = {
  sections: [
    {
      title: "Клиенты",
      articles: [
        { id: "client-create", title: "Как добавить клиента" },
        { id: "client-extra-info", title: "Своя информация о клиенте: доп. атрибуты и заметки" },
      ],
    },
    {
      title: "Сотрудники",
      articles: [{ id: "employees-roles", title: "Сотрудники, роли и права" }],
    },
  ],
};

/** Статья [id] с текстом [markdown]. */
const article = (id: string, markdown: string) =>
  json({ id, title: "Своя информация о клиенте", section: "Клиенты", markdown });

/** Сервер справки: оглавление [list], статьи отвечают через [articleHandler]. */
function helpServer(articleHandler: (request: FakeRequest) => Response) {
  return appServer({ "help/list": () => json(list), "help/article": articleHandler });
}

describe("справка", () => {
  it("открывается из меню аккаунта", async () => {
    const user = userEvent.setup();
    openApp("/", helpServer(() => json({}, 404)).fetch);
    await user.click(await screen.findByRole("button", { name: ru["account.menu"] }));
    await user.click(await screen.findByRole("menuitem", { name: ru["account.help"] }));
    expect(await screen.findByRole("heading", { level: 1, name: ru["help.title"] })).toBeVisible();
  });

  it("поиск «атрибут» оставляет нужную статью и скрывает пустые разделы", async () => {
    const user = userEvent.setup();
    openApp("/help", helpServer(() => json({}, 404)).fetch);
    expect(await screen.findByRole("heading", { name: "Сотрудники" })).toBeVisible();
    await user.type(screen.getByRole("searchbox", { name: ru["help.search"] }), "АТРИБУТ");
    expect(screen.getByRole("link", { name: /доп\. атрибуты/ })).toBeVisible();
    expect(screen.queryByRole("link", { name: "Как добавить клиента" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Сотрудники" })).not.toBeInTheDocument();
  });

  it("HTML в статье не попадает в DOM, ссылка /help/<id> ведёт на статью", async () => {
    const markdown =
      'Текст <script>window.hacked = true</script> <img src=x onerror="alert(1)">\n\nСм. [клиенты](/help/client-create).';
    openApp(
      "/help/client-extra-info",
      helpServer(() => article("client-extra-info", markdown)).fetch,
    );
    const link = await screen.findByRole("link", { name: "клиенты" });
    expect(link).toHaveAttribute("href", "/help/client-create");
    expect(document.querySelector("article script")).toBeNull();
    expect(document.querySelector("article img")).toBeNull();
  });

  it("неизвестная статья — «Статья не найдена» и ссылка на оглавление", async () => {
    openApp(
      "/help/removed",
      helpServer(() => json({ code: "HELP_ARTICLE_NOT_FOUND", message: "", fields: null }, 400))
        .fetch,
    );
    expect(await screen.findByRole("heading", { name: ru["help.notFound"] })).toBeVisible();
    expect(screen.getByRole("link", { name: ru["help.allArticles"] })).toHaveAttribute(
      "href",
      "/help",
    );
  });
});
