import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import type { ApiClientOptions } from "./api/client";
import { I18nProvider } from "./i18n/I18nProvider";

/** Ответ фейкового сервера на запрос с телом [body] и query [query]. */
type Handler = (body: unknown, query: URLSearchParams) => Response;

const ORG = "0190a000-0000-7000-8000-000000000001";
const IVAN = "0190a000-0000-7000-8000-000000000002";
const MARIA = "0190a000-0000-7000-8000-000000000003";

/** JSON-ответ с кодом [status]. */
function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

/** Пустой успешный ответ. */
function ok(): Response {
  return new Response(null, { status: 200 });
}

/** Профиль клиента [clientId] с именем [clientName] в «Динамо». */
function profile(clientId: string, clientName: string) {
  return { orgId: ORG, orgName: "Динамо", clientId, clientName };
}

/**
 * Фейковый сервер: маршрут `client-app/...` → обработчик; неизвестный маршрут — 404.
 * Посещения по умолчанию — пустой месяц, справки нет, чтобы блоки главной не мешали остальным сценариям.
 */
function server(routes: Readonly<Record<string, Handler>>) {
  const calls: { path: string; body: unknown; query: URLSearchParams }[] = [];
  const fetch = vi.fn<ApiClientOptions["fetch"]>((input, init) => {
    const url = new URL(input, "https://clients.example.com");
    const path = url.pathname.replace("/api/", "");
    const body: unknown =
      typeof init.body === "string"
        ? JSON.parse(init.body)
        : init.body instanceof FormData
          ? init.body
          : undefined;
    calls.push({ path, body, query: url.searchParams });
    const withDefaults: Readonly<Record<string, Handler>> = {
      "client-app/visits": () => json(month([])),
      "client-app/medical-certificate": () => json({ certificate: null }),
      ...routes,
    };
    const handler = withDefaults[path];
    return Promise.resolve(
      handler === undefined ? new Response(null, { status: 404 }) : handler(body, url.searchParams),
    );
  });
  return { fetch, calls };
}

/** Рендерит кабинет с запросами в [fetch]. */
function renderApp(fetch: ApiClientOptions["fetch"]) {
  render(
    <I18nProvider initialLocale="ru">
      <App fetch={fetch} />
    </I18nProvider>,
  );
}

/** Баланс клиента: 500 ₽ после начисления, два неоплаченных занятия. */
const BALANCE = {
  balance: { minorUnits: 50_000, currency: "RUB" },
  unpaidSessions: 2,
  entries: [
    {
      id: "0197a3c2-0000-7000-8000-000000000001",
      occurredOn: "2026-11-20",
      kind: "ADJUSTMENT",
      amount: { minorUnits: 50_000, currency: "RUB" },
    },
  ],
};

/** Ответ на запрос звонка: звонить на 8-800, повтор через минуту, секрет попытки. */
const CALL_STARTED = {
  started: true,
  retryAfterSeconds: 60,
  callPhone: "78005008275",
  callPhoneHtml: null,
  expiresInSeconds: 300,
  termsVersion: "v1",
  callSecret: "secret-1",
};

beforeEach(() => {
  window.localStorage.clear();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("вход", () => {
  it.each([
    ["CLIENT_APP_CODE_WRONG", "Неверный код"],
    ["CLIENT_APP_CODE_EXPIRED", "Код истёк"],
  ])(
    "после условий ошибка %s позволяет исправить код или запросить новый",
    async (errorCode, message) => {
      const startedAt = Date.now();
      const now = vi.spyOn(Date, "now").mockReturnValue(startedAt);
      let accepted = false;
      const { fetch, calls } = server({
        "client-app/profiles": () => new Response(null, { status: 401 }),
        "client-app/auth/refresh": () => new Response(null, { status: 401 }),
        "client-app/auth/request-code": () =>
          json({ sent: true, retryAfterSeconds: 60, termsVersion: "v1" }),
        "client-app/auth/request-call": () => json(CALL_STARTED),
        "client-app/auth/login": () => {
          const result = json(
            {
              code: accepted ? errorCode : "CLIENT_APP_TERMS_REQUIRED",
              message: accepted ? message : "Примите условия",
              fields: null,
            },
            400,
          );
          accepted = true;
          return result;
        },
      });
      renderApp(fetch);
      fireEvent.change(await screen.findByLabelText("Номер телефона"), {
        target: { value: "+79031234567" },
      });
      fireEvent.click(screen.getByRole("button", { name: "Получить код в Telegram" }));
      fireEvent.change(await screen.findByLabelText("Код из сообщения"), {
        target: { value: "000000" },
      });
      expect(screen.getByText("Повторить можно через 1:00")).toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "Войти" }));
      const accept = await screen.findByRole("button", { name: "Принимаю условия и вхожу" });
      now.mockReturnValue(startedAt + 61_000);
      fireEvent.click(accept);
      expect(await screen.findByRole("alert")).toHaveTextContent(message);
      fireEvent.change(screen.getByLabelText("Код из сообщения"), { target: { value: "123456" } });
      expect(screen.getByLabelText("Код из сообщения")).toHaveValue("123456");
      expect(screen.queryByRole("button", { name: /SMS/ })).not.toBeInTheDocument();
      fireEvent.click(screen.getByRole("button", { name: "Подтвердить звонком" }));
      expect(await screen.findByRole("link", { name: "+7 800 500-82-75" })).toBeInTheDocument();
      expect(calls.at(-1)).toMatchObject({
        path: "client-app/auth/request-call",
        body: { phone: "+79031234567" },
      });
    },
  );

  it("номер → код → условия → главная", async () => {
    let signedIn = false;
    const { fetch, calls } = server({
      "client-app/profiles": () =>
        signedIn
          ? json({ profiles: [profile(IVAN, "Иван Петров")], newInvitations: 0 })
          : new Response(null, { status: 401 }),
      "client-app/auth/refresh": () => new Response(null, { status: 401 }),
      "client-app/auth/request-code": () =>
        json({ sent: true, retryAfterSeconds: 60, termsVersion: "v1" }),
      "client-app/auth/login": (body) => {
        const accepted =
          typeof body === "object" && body !== null && "acceptedTermsVersion" in body
            ? body.acceptedTermsVersion
            : null;
        if (accepted !== "v1") {
          return json(
            { code: "CLIENT_APP_TERMS_REQUIRED", message: "Примите условия", fields: null },
            400,
          );
        }
        signedIn = true;
        return ok();
      },
      "client-app/privacy-policy": () => json({ markdown: "# Политика\n\nТекст политики." }),
      "client-app/balance": () => json(BALANCE),
      "client-app/memberships": () => json({ memberships: [] }),
      "client-app/schedule": () => json(week([])),
    });
    renderApp(fetch);

    fireEvent.change(await screen.findByLabelText("Номер телефона"), {
      target: { value: "+7 903 123-45-67" },
    });
    expect(screen.queryByRole("navigation")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Получить код в Telegram" }));
    fireEvent.change(await screen.findByLabelText("Код из сообщения"), {
      target: { value: "123456" },
    });
    expect(screen.getByText("Повторить можно через 1:00")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Войти" }));
    fireEvent.click(
      await screen.findByRole("button", { name: "политику обработки персональных данных" }),
    );
    expect(await screen.findByText("Текст политики.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Назад" }));
    fireEvent.click(await screen.findByRole("button", { name: "Принимаю условия и вхожу" }));

    expect(await screen.findByText("Это кабинет клиента Иван Петров")).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Основное меню" })).toBeInTheDocument();
    expect(calls.filter((it) => it.path === "client-app/auth/login").map((it) => it.body)).toEqual([
      { phone: "+7 903 123-45-67", code: "123456", callSecret: null, acceptedTermsVersion: null },
      { phone: "+7 903 123-45-67", code: "123456", callSecret: null, acceptedTermsVersion: "v1" },
    ]);
  });

  it("номер → звонок: номер ссылкой tel:, опрос входа до звонка, главная без ввода кода", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let polls = 0;
    const { fetch, calls } = server({
      "client-app/profiles": () =>
        polls > 1
          ? json({ profiles: [profile(IVAN, "Иван Петров")], newInvitations: 0 })
          : new Response(null, { status: 401 }),
      "client-app/auth/refresh": () => new Response(null, { status: 401 }),
      "client-app/auth/request-call": () => json(CALL_STARTED),
      "client-app/auth/login": () => {
        polls += 1;
        return polls > 1
          ? ok()
          : json({ code: "CLIENT_APP_CALL_PENDING", message: "Ждём звонка", fields: null }, 400);
      },
      "client-app/balance": () => json(BALANCE),
      "client-app/memberships": () => json({ memberships: [] }),
      "client-app/schedule": () => json(week([])),
    });
    try {
      renderApp(fetch);
      fireEvent.change(await screen.findByLabelText("Номер телефона"), {
        target: { value: "8 (903) 123-45-67" },
      });
      fireEvent.click(screen.getByRole("button", { name: "Подтвердить звонком" }));

      expect(await screen.findByRole("link", { name: "+7 800 500-82-75" })).toHaveAttribute(
        "href",
        "tel:+78005008275",
      );
      expect(screen.getByText(/Позвоните с номера \+7 903 123-45-67\./)).toBeInTheDocument();
      expect(screen.getByText("Ждём звонка…")).toBeInTheDocument();
      await vi.advanceTimersByTimeAsync(2_500);
      await vi.advanceTimersByTimeAsync(2_500);

      expect(await screen.findByText("Это кабинет клиента Иван Петров")).toBeInTheDocument();
      expect(
        calls.filter((it) => it.path === "client-app/auth/login").map((it) => it.body),
      ).toEqual([
        {
          phone: "8 (903) 123-45-67",
          code: null,
          callSecret: "secret-1",
          acceptedTermsVersion: null,
        },
        {
          phone: "8 (903) 123-45-67",
          code: null,
          callSecret: "secret-1",
          acceptedTermsVersion: null,
        },
      ]);
    } finally {
      vi.useRealTimers();
    }
  });

  it("время звонка вышло — сообщение и запрос звонка заново или код в Telegram", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { fetch } = server({
      "client-app/profiles": () => new Response(null, { status: 401 }),
      "client-app/auth/refresh": () => new Response(null, { status: 401 }),
      "client-app/auth/request-call": () => json({ ...CALL_STARTED, retryAfterSeconds: 0 }),
      "client-app/auth/login": () =>
        json({ code: "CLIENT_APP_CODE_EXPIRED", message: "Код истёк", fields: null }, 400),
    });
    try {
      renderApp(fetch);
      fireEvent.change(await screen.findByLabelText("Номер телефона"), {
        target: { value: "+79031234567" },
      });
      fireEvent.click(screen.getByRole("button", { name: "Подтвердить звонком" }));
      await screen.findByRole("link", { name: "+7 800 500-82-75" });
      await vi.advanceTimersByTimeAsync(2_500);

      expect(await screen.findByRole("alert")).toHaveTextContent(
        "Время вышло — запросите звонок заново",
      );
      expect(screen.getByRole("button", { name: "Запросить звонок заново" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Получить код в Telegram" })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("лимит на код в Telegram — время до повтора, экран кода не открывается", async () => {
    const { fetch } = server({
      "client-app/profiles": () => new Response(null, { status: 401 }),
      "client-app/auth/refresh": () => new Response(null, { status: 401 }),
      "client-app/auth/request-code": () =>
        json({ sent: false, retryAfterSeconds: 1800, termsVersion: "v1" }),
    });
    renderApp(fetch);

    fireEvent.change(await screen.findByLabelText("Номер телефона"), {
      target: { value: "+79031234567" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Получить код в Telegram" }));

    expect(await screen.findByText("Повторить можно через 30:00")).toBeInTheDocument();
    expect(screen.queryByLabelText("Код из сообщения")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Номер телефона")).toBeInTheDocument();
  });

  it("звонок недоступен для номера — ошибка, код в Telegram остаётся", async () => {
    const { fetch } = server({
      "client-app/profiles": () => new Response(null, { status: 401 }),
      "client-app/auth/refresh": () => new Response(null, { status: 401 }),
      "client-app/auth/request-call": () =>
        json(
          { code: "CLIENT_APP_CALL_UNAVAILABLE", message: "Вход звонком недоступен", fields: null },
          400,
        ),
    });
    renderApp(fetch);

    fireEvent.change(await screen.findByLabelText("Номер телефона"), {
      target: { value: "+77011234567" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Подтвердить звонком" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Вход звонком недоступен");
    expect(screen.getByRole("button", { name: "Получить код в Telegram" })).toBeEnabled();
  });

  it("неверный код — текст ошибки сервера", async () => {
    const { fetch } = server({
      "client-app/profiles": () => new Response(null, { status: 401 }),
      "client-app/auth/refresh": () => new Response(null, { status: 401 }),
      "client-app/auth/request-code": () =>
        json({ sent: true, retryAfterSeconds: 60, termsVersion: "v1" }),
      "client-app/auth/login": () =>
        json({ code: "CLIENT_APP_CODE_WRONG", message: "Неверный код", fields: null }, 400),
    });
    renderApp(fetch);

    fireEvent.change(await screen.findByLabelText("Номер телефона"), {
      target: { value: "+79031234567" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Получить код в Telegram" }));
    fireEvent.change(await screen.findByLabelText("Код из сообщения"), {
      target: { value: "000000" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Войти" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Неверный код");
  });
});

describe("приглашения", () => {
  it("«Подключить» открывает главную подключённого клиента, имён до подключения нет", async () => {
    let connected = false;
    const { fetch, calls } = server({
      "client-app/profiles": () =>
        json(
          connected
            ? { profiles: [profile(IVAN, "Иван Петров")], newInvitations: 0 }
            : { profiles: [], newInvitations: 1 },
        ),
      "client-app/invitations": () =>
        json({
          invitations: [
            {
              orgId: ORG,
              orgName: "Спортшкола «Динамо»",
              invitedAt: "2026-11-18T10:00:00Z",
              clientCount: 2,
            },
          ],
        }),
      "client-app/connect": () => {
        connected = true;
        return ok();
      },
      "client-app/balance": () => json(BALANCE),
      "client-app/memberships": () => json({ memberships: [] }),
      "client-app/schedule": () => json(week([])),
    });
    renderApp(fetch);

    expect(await screen.findByText("Спортшкола «Динамо»")).toBeInTheDocument();
    expect(
      screen.getByText(/Приглашение от 18 ноября · 2 клиента с вашим номером/),
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Подключить" }));

    expect(await screen.findByText("Это кабинет клиента Иван Петров")).toBeInTheDocument();
    expect(calls.find((it) => it.path === "client-app/connect")?.body).toEqual({ orgId: ORG });
  });

  it("«Это не я» убирает приглашение; без профилей — «Профилей пока нет»", async () => {
    let rejected = false;
    const { fetch, calls } = server({
      "client-app/profiles": () => json({ profiles: [], newInvitations: rejected ? 0 : 1 }),
      "client-app/invitations": () =>
        json({
          invitations: [
            { orgId: ORG, orgName: "Динамо", invitedAt: "2026-11-18T10:00:00Z", clientCount: 1 },
          ],
        }),
      "client-app/not-me": () => {
        rejected = true;
        return ok();
      },
    });
    renderApp(fetch);

    fireEvent.click(await screen.findByRole("button", { name: "Это не я" }));

    expect(
      await screen.findByText("Профилей пока нет — спросите у администратора"),
    ).toBeInTheDocument();
    expect(calls.find((it) => it.path === "client-app/not-me")?.body).toEqual({ orgId: ORG });
  });
});

describe("профили", () => {
  it("переключатель меняет профиль, выбор запоминается на устройстве", async () => {
    const routes = {
      "client-app/profiles": () =>
        json({ profiles: [profile(IVAN, "Иван"), profile(MARIA, "Мария")], newInvitations: 1 }),
      "client-app/balance": () => json(BALANCE),
      "client-app/memberships": () => json({ memberships: [] }),
      "client-app/schedule": () => json(week([])),
    };
    renderApp(server(routes).fetch);

    expect(await screen.findByText("Это кабинет клиента Иван")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Сменить профиль/ }));
    expect(screen.getByRole("button", { name: /Новые приглашения/ })).toHaveTextContent("1");
    fireEvent.click(screen.getByRole("button", { name: "Мария" }));
    expect(await screen.findByText("Это кабинет клиента Мария")).toBeInTheDocument();

    cleanup();
    renderApp(server(routes).fetch);
    expect(await screen.findByText("Это кабинет клиента Мария")).toBeInTheDocument();
  });

  it("все доступы закрыты — «Профилей пока нет»", async () => {
    renderApp(
      server({ "client-app/profiles": () => json({ profiles: [], newInvitations: 0 }) }).fetch,
    );

    expect(
      await screen.findByText("Профилей пока нет — спросите у администратора"),
    ).toBeInTheDocument();
  });
});

/** Сервер с одним профилем Ивана: пустые неделя и абонементы, баланс [balance], маршруты [routes]. */
function withIvan(routes: Readonly<Record<string, Handler>> = {}, balance: unknown = BALANCE) {
  return server({
    "client-app/profiles": () => json({ profiles: [profile(IVAN, "Иван")], newInvitations: 0 }),
    "client-app/balance": () => json(balance),
    "client-app/memberships": () => json({ memberships: [] }),
    "client-app/schedule": () => json(week([])),
    ...routes,
  });
}

/** Открывает раздел меню [name]. */
async function openSection(name: string) {
  fireEvent.click(
    await within(await screen.findByRole("navigation", { name: "Основное меню" })).findByRole(
      "button",
      { name },
    ),
  );
}

describe("меню", () => {
  it("пять разделов значками; активный отмечен, «Чат» — заглушка без запросов", async () => {
    const { fetch, calls } = withIvan();
    renderApp(fetch);
    const menu = await screen.findByRole("navigation", { name: "Основное меню" });
    expect(
      within(menu)
        .getAllByRole("button")
        .map((it) => it.getAttribute("aria-label")),
    ).toEqual(["Главная", "Расписание", "Абонемент и оплата", "Чат", "Ещё"]);
    expect(within(menu).getByRole("button", { name: "Главная" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    await screen.findByText("Это кабинет клиента Иван");
    await waitFor(() => {
      expect(screen.queryByText("Загрузка…")).not.toBeInTheDocument();
    });
    const before = calls.length;

    await openSection("Чат");
    expect(within(menu).getByRole("button", { name: "Чат" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(screen.getByRole("textbox", { name: "Сообщение" })).toBeDisabled();
    expect(screen.getByText("Переписка с клубом скоро появится")).toBeInTheDocument();
    expect(calls).toHaveLength(before);
  });

  it("долг — красная точка на кошельке в любом разделе, в названии пункта тоже", async () => {
    const { fetch } = withIvan(
      {},
      {
        balance: { minorUnits: -120_000, currency: "RUB" },
        unpaidSessions: 2,
        entries: [],
      },
    );
    renderApp(fetch);
    expect(await screen.findByText("-1 200,00 ₽")).toHaveClass("debt");
    await openSection("Чат");
    expect(
      screen.getByRole("button", { name: "Абонемент и оплата, есть долг" }),
    ).toBeInTheDocument();
  });

  it("без долга точки нет", async () => {
    const { fetch } = withIvan();
    renderApp(fetch);
    expect(await screen.findByText("500,00 ₽")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Абонемент и оплата" })).toBeInTheDocument();
  });
});

describe("устройства и вход", () => {
  const CURRENT = "0190a000-0000-7000-8000-000000000010";
  const OLD = "0190a000-0000-7000-8000-000000000011";
  const LAPTOP = "0190a000-0000-7000-8000-000000000012";

  /** Сервер с профилем Ивана и сеансами [sessions] плюс дополнительные маршруты [routes]. */
  function withSessions(
    sessions: () => readonly unknown[],
    routes: Readonly<Record<string, Handler>> = {},
  ) {
    return withIvan({
      "client-app/sessions": () => json({ sessions: sessions(), phone: "+7 903 ***-**-67" }),
      ...routes,
    });
  }

  /** Сеанс [id] браузера [browser] на [os] с IP [ip]; [current] — этот браузер. */
  function session(
    id: string,
    browser: string | null,
    os: string | null,
    current: boolean,
    ip: string | null = null,
  ) {
    return {
      id,
      browser,
      os,
      platform: "OTHER",
      ip,
      createdAt: "2026-11-01T10:00:00Z",
      lastSeenAt: "2026-11-20T10:00:00Z",
      current,
    };
  }

  /** Открывает «Устройства и вход» через «Ещё». */
  async function openDevices() {
    await openSection("Ещё");
    fireEvent.click(await screen.findByRole("button", { name: "Устройства и вход" }));
  }

  it("это устройство отдельно, другой сеанс завершается крестиком без подтверждения", async () => {
    let terminated = false;
    const { fetch, calls } = withSessions(
      () =>
        terminated
          ? [session(CURRENT, "Safari", "iOS", true, "89.42.142.107")]
          : [
              session(CURRENT, "Safari", "iOS", true, "89.42.142.107"),
              session(OLD, "Chrome", "Android", false, "185.64.230.169"),
            ],
      {
        "client-app/sessions/terminate": () => {
          terminated = true;
          return ok();
        },
      },
    );
    renderApp(fetch);

    await openDevices();
    expect(await screen.findByText("Это устройство")).toBeInTheDocument();
    expect(screen.getByText("Safari · iOS")).toBeInTheDocument();
    expect(screen.getByText("89.42.142.107")).toBeInTheDocument();
    expect(screen.getByText(/^185\.64\.230\.169 · /)).toBeInTheDocument();
    expect(screen.getByText("Вход по номеру +7 903 ***-**-67")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Завершить сеанс Safari · iOS" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Завершить сеанс Chrome · Android" }));

    expect(await screen.findByText("Других активных сеансов нет.")).toBeInTheDocument();
    expect(calls.find((it) => it.path === "client-app/sessions/terminate")?.body).toEqual({
      sessionId: OLD,
    });
  });

  it("«Завершить все другие сеансы» — после подтверждения, текущий остаётся", async () => {
    let terminated = false;
    const { fetch, calls } = withSessions(
      () =>
        terminated
          ? [session(CURRENT, "Safari", "iOS", true)]
          : [
              session(CURRENT, "Safari", "iOS", true),
              session(OLD, "Chrome", "Android", false),
              session(LAPTOP, null, null, false),
            ],
      {
        "client-app/sessions/terminate-others": () => {
          terminated = true;
          return ok();
        },
      },
    );
    renderApp(fetch);

    await openDevices();
    expect(await screen.findByText("Неизвестное устройство")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Завершить все другие сеансы" }));
    expect(screen.getByText("Выйти на всех других устройствах?")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Отмена" }));
    expect(calls.some((it) => it.path === "client-app/sessions/terminate-others")).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Завершить все другие сеансы" }));
    fireEvent.click(screen.getByRole("button", { name: "Завершить" }));

    expect(await screen.findByText("Других активных сеансов нет.")).toBeInTheDocument();
    expect(screen.getByText("Safari · iOS")).toBeInTheDocument();
    expect(calls.filter((it) => it.path === "client-app/sessions/terminate-others")).toHaveLength(
      1,
    );
  });

  it("«Выйти» в «Ещё» возвращает к вводу номера", async () => {
    const { fetch, calls } = withSessions(() => [session(CURRENT, null, null, true)], {
      "client-app/auth/logout": () => ok(),
    });
    renderApp(fetch);

    await openSection("Ещё");
    fireEvent.click(await screen.findByRole("button", { name: "Выйти" }));

    expect(await screen.findByLabelText("Номер телефона")).toBeInTheDocument();
    expect(screen.queryByRole("navigation")).not.toBeInTheDocument();
    expect(calls.some((it) => it.path === "client-app/auth/logout")).toBe(true);
  });

  it("удаление аккаунта — только после подтверждения, затем вход по номеру", async () => {
    const { fetch, calls } = withSessions(() => [session(CURRENT, "Safari", "iOS", true)], {
      "client-app/account/delete": () => ok(),
    });
    renderApp(fetch);

    await openDevices();
    fireEvent.click(await screen.findByRole("button", { name: "Удалить аккаунт" }));
    expect(screen.getByText(/Вы выйдете на всех устройствах/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Отмена" }));
    expect(calls.some((it) => it.path === "client-app/account/delete")).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Удалить аккаунт" }));
    fireEvent.click(screen.getByRole("button", { name: "Удалить навсегда" }));

    expect(await screen.findByLabelText("Номер телефона")).toBeInTheDocument();
    expect(calls.filter((it) => it.path === "client-app/account/delete")).toHaveLength(1);
  });

  it("«Дети и организации» и «Уведомления» пока не нажимаются", async () => {
    renderApp(withIvan().fetch);
    await openSection("Ещё");
    expect(await screen.findByText("Дети и организации")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Дети и организации/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Уведомления/ })).toBeNull();
  });
});

describe("политика обработки данных", () => {
  it("из «Ещё»: текст с сервера, HTML показывается как текст, «Назад» — в «Ещё»", async () => {
    renderApp(
      withIvan({
        "client-app/privacy-policy": () =>
          json({ markdown: "# Политика\n\nТекст <b>не жирный</b> и **жирный**." }),
      }).fetch,
    );
    await openSection("Ещё");
    fireEvent.click(await screen.findByRole("button", { name: "Политика обработки данных" }));
    expect(await screen.findByRole("heading", { name: "Политика" })).toBeInTheDocument();
    expect(screen.getByText(/Текст <b>не жирный<\/b> и/)).toBeInTheDocument();
    expect(screen.getByText("жирный", { selector: "strong" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Назад" }));
    expect(await screen.findByRole("heading", { name: "Ещё" })).toBeInTheDocument();
  });
});

describe("баланс", () => {
  it("карточка на главной ведёт в «Абонемент и оплата»: неоплаченные занятия и история", async () => {
    const { fetch, calls } = withIvan();
    renderApp(fetch);
    expect(await screen.findByText("500,00 ₽")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /^Баланс/ }));
    expect(await screen.findByRole("heading", { name: "Абонемент и оплата" })).toBeInTheDocument();
    expect(screen.getByText(/Неоплаченных занятий: 2/)).toBeInTheDocument();
    expect(screen.getByText("Начисление")).toBeInTheDocument();
    expect(screen.getByText("+500,00 ₽")).toBeInTheDocument();
    expect(screen.getByText("20 ноября 2026 г.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Оплатить|Продлить/ })).toBeNull();
    await waitFor(() => {
      expect(calls.filter((it) => it.path === "client-app/balance")).toHaveLength(2);
    });
  });

  it("без движений и долга карточки на главной нет", async () => {
    const { fetch } = withIvan(
      {},
      {
        balance: { minorUnits: 0, currency: "RUB" },
        unpaidSessions: 0,
        entries: [],
      },
    );
    renderApp(fetch);
    expect(await screen.findByText("Это кабинет клиента Иван")).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByText("Загрузка…")).not.toBeInTheDocument();
    });
    expect(screen.queryByText("Баланс")).not.toBeInTheDocument();
  });
});

/** Абонемент [name] в состоянии [state] без срока и списаний; поля переопределяются [extra]. */
function membership(id: string, name: string, state: string, extra: Record<string, unknown> = {}) {
  return {
    id,
    name,
    state,
    sessionsTotal: 8,
    sessionsRemaining: 8,
    startDate: null,
    endDate: null,
    activateOn: null,
    endingSoon: [],
    ended: false,
    freeze: null,
    closedOn: null,
    debits: [],
    ...extra,
  };
}

/** Сервер с одним профилем Ивана и абонементами [memberships]. */
function withMemberships(memberships: unknown[]) {
  return withIvan({ "client-app/memberships": () => json({ memberships }) });
}

describe("абонементы", () => {
  it("на главной активный абонемент, в разделе — заморозка, списания и прошлые", async () => {
    const { fetch } = withMemberships([
      membership("0197a3c2-0000-7000-8000-000000000011", "8 занятий", "ACTIVE", {
        sessionsRemaining: 3,
        startDate: "2026-11-01",
        endDate: "2026-11-30",
        endingSoon: ["BY_DATE"],
        freeze: { startDate: "2026-11-10", endDate: "2026-11-20" },
        debits: [
          {
            sessionId: "0197a3c2-0000-7000-8000-000000000021",
            sessionDate: "2026-11-05",
            groupName: "Дети 7–9",
          },
        ],
      }),
      membership("0197a3c2-0000-7000-8000-000000000012", "Старый", "CLOSED", {
        closedOn: "2026-10-31",
      }),
    ]);
    renderApp(fetch);
    expect(await screen.findByText("Осталось 3 из 8, до 30 ноября")).toBeInTheDocument();
    expect(screen.getByText("Заканчивается")).toHaveClass("warning");
    expect(screen.queryByText("Старый")).not.toBeInTheDocument();
    await openSection("Абонемент и оплата");
    expect(await screen.findByText("Заморозка с 10 ноября по 20 ноября")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Списания: 1"));
    expect(screen.getByText("5 ноября")).toBeInTheDocument();
    expect(screen.getByText("Дети 7–9")).toBeInTheDocument();
    expect(screen.getByText("Прошлые абонементы")).toBeInTheDocument();
    expect(screen.getByText("Закрыт 31 октября")).toBeInTheDocument();
  });

  it("без абонементов карточки на главной нет", async () => {
    const { fetch } = withMemberships([]);
    renderApp(fetch);
    expect(await screen.findByText("500,00 ₽")).toBeInTheDocument();
    expect(screen.queryByText("Действующих абонементов нет")).not.toBeInTheDocument();
  });

  it("только прошлые — «действующих нет», закончившийся активный среди прошлых", async () => {
    const { fetch } = withMemberships([
      membership("0197a3c2-0000-7000-8000-000000000015", "Срок вышел", "ACTIVE", {
        sessionsRemaining: 2,
        startDate: "2026-09-01",
        endDate: "2026-09-30",
        ended: true,
      }),
      membership("0197a3c2-0000-7000-8000-000000000013", "Отозванный", "REVOKED"),
    ]);
    renderApp(fetch);
    expect(await screen.findByText("Действующих абонементов нет")).toBeInTheDocument();
    expect(screen.queryByText("Срок вышел")).not.toBeInTheDocument();
    await openSection("Абонемент и оплата");
    expect(await screen.findByText("Прошлые абонементы")).toBeInTheDocument();
    expect(screen.getByText("Срок вышел")).toBeInTheDocument();
    expect(screen.getByText("Закончился")).toBeInTheDocument();
    expect(screen.getByText("Осталось 2 из 8")).toBeInTheDocument();
    expect(screen.getByText("Отозван")).toBeInTheDocument();
  });

  it("неактивированный безлимит — дата начала", async () => {
    const { fetch } = withMemberships([
      membership("0197a3c2-0000-7000-8000-000000000014", "Безлимит", "INACTIVE", {
        sessionsTotal: null,
        sessionsRemaining: null,
        activateOn: "2026-12-01",
      }),
    ]);
    renderApp(fetch);
    expect(await screen.findByText("Начнёт действовать 1 декабря")).toBeInTheDocument();
    expect(screen.getAllByText("Безлимит")).toHaveLength(2);
  });
});

/** Неделя с понедельника 7 января 2030 с занятиями [sessions] и ближайшим занятием [next]. */
function week(sessions: unknown[], next: unknown = null) {
  return { weekStart: "2030-01-07", today: "2030-01-07", sessions, next };
}

/** Занятие [id] 7 января 2030 в 18:00 группы «Дети 7–9» с полями [extra]. */
function lesson(id: string, extra: Record<string, unknown> = {}) {
  return {
    sessionId: id,
    date: "2030-01-07",
    startTime: "18:00:00",
    endTime: "19:00:00",
    groupName: "Дети 7–9",
    hallName: "Зал А",
    coaches: ["Сергей"],
    status: "SCHEDULED",
    movedFrom: null,
    hasStarted: false,
    absenceNoticeAt: null,
    ...extra,
  };
}

describe("расписание", () => {
  const LESSON = "0197a3c2-0000-7000-8000-000000000031";
  const MOVED = "0197a3c2-0000-7000-8000-000000000032";
  const CANCELLED = "0197a3c2-0000-7000-8000-000000000033";

  /** Сервер с профилем Ивана, у которого «Не придём» по [LESSON] переключает предупреждение. */
  function withSchedule() {
    let notified = false;
    const schedule = () => {
      const first = lesson(LESSON, { absenceNoticeAt: notified ? "2030-01-07T12:00:00Z" : null });
      return json(
        week(
          [
            first,
            lesson(MOVED, {
              date: "2030-01-08",
              startTime: "11:00:00",
              endTime: "12:00:00",
              movedFrom: { date: "2030-01-08", startTime: "10:00:00" },
            }),
            lesson(CANCELLED, { date: "2030-01-09", startTime: "17:00:00", status: "CANCELLED" }),
          ],
          first,
        ),
      );
    };
    return withIvan({
      "client-app/schedule": schedule,
      "client-app/absence-notices/create": () => {
        notified = true;
        return ok();
      },
      "client-app/absence-notices/cancel": () => {
        notified = false;
        return ok();
      },
    });
  }

  it("на главной ближайшее занятие; в расписании дни, перенос, отмена и «Не придём»", async () => {
    const { fetch, calls } = withSchedule();
    renderApp(fetch);
    expect(await screen.findByText("Ближайшее занятие")).toBeInTheDocument();
    expect(screen.getByText("Сегодня, 7 января, 18:00")).toBeInTheDocument();
    await openSection("Расписание");
    expect(await screen.findByText("Перенесено с 10:00")).toHaveClass("warning");
    expect(screen.getByRole("heading", { name: "Сегодня, 7 января" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Вторник, 8 января" })).toBeInTheDocument();
    expect(screen.getByRole("listitem", { name: "11:00" })).toHaveTextContent("12:00");
    expect(screen.getByText("Отменено")).toHaveClass("danger");
    expect(screen.getAllByRole("button", { name: "Не придём" })).toHaveLength(2);

    fireEvent.click(
      within(screen.getByRole("listitem", { name: "18:00" })).getByRole("button", {
        name: "Не придём",
      }),
    );
    expect(await screen.findByText("Вы предупредили клуб")).toBeInTheDocument();
    expect(calls.find((it) => it.path === "client-app/absence-notices/create")?.body).toEqual({
      orgId: ORG,
      clientId: IVAN,
      sessionId: LESSON,
    });

    fireEvent.click(screen.getByRole("button", { name: "Отменить предупреждение" }));
    await waitFor(() => {
      expect(screen.queryByText("Вы предупредили клуб")).not.toBeInTheDocument();
    });
    expect(calls.some((it) => it.path === "client-app/absence-notices/cancel")).toBe(true);
  });

  it("карточка ближайшего занятия открывает расписание на неделе занятия", async () => {
    const { fetch, calls } = withSchedule();
    renderApp(fetch);
    fireEvent.click(await screen.findByRole("button", { name: /Ближайшее занятие/ }));
    expect(await screen.findByRole("heading", { name: "Расписание" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Расписание" })).toHaveAttribute(
      "aria-current",
      "page",
    );
    expect(
      calls.some(
        (it) => it.path === "client-app/schedule" && it.query.get("weekOf") === "2030-01-07",
      ),
    ).toBe(true);
  });

  it("переход на следующую неделю запрашивает её по дате", async () => {
    const { fetch, calls } = withSchedule();
    renderApp(fetch);
    await openSection("Расписание");
    fireEvent.click(await screen.findByRole("button", { name: "Следующая неделя" }));
    await waitFor(() => {
      expect(
        calls.some(
          (it) => it.path === "client-app/schedule" && it.query.get("weekOf") === "2030-01-14",
        ),
      ).toBe(true);
    });
  });

  it("два быстрых перехода вперёд сдвигают на две недели, не дожидаясь ответа", async () => {
    const { fetch, calls } = withSchedule();
    renderApp(fetch);
    await openSection("Расписание");
    const following = await screen.findByRole("button", { name: "Следующая неделя" });
    fireEvent.click(following);
    fireEvent.click(following);
    await waitFor(() => {
      expect(
        calls.some(
          (it) => it.path === "client-app/schedule" && it.query.get("weekOf") === "2030-01-21",
        ),
      ).toBe(true);
    });
  });

  it("без ближайшего занятия на главной — карточка «Ближайших занятий нет»", async () => {
    renderApp(withIvan().fetch);
    expect(await screen.findByText("Ближайших занятий нет")).toBeInTheDocument();
  });
});

/** Посещения января 2030 [visits]; число посещений — по отметкам «был». */
function month(visits: readonly { presence: string }[], planned: readonly string[] = []) {
  return {
    monthStart: "2030-01-01",
    visits,
    presentCount: visits.filter((it) => it.presence === "PRESENT").length,
    planned,
    today: "2030-01-15",
  };
}

/** Проведённое занятие [id] [date] в 18:00 группы «Дети 7–9» с отметкой [presence]. */
function visit(id: string, date: string, presence: string) {
  return { sessionId: id, date, startTime: "18:00:00", groupName: "Дети 7–9", presence };
}

describe("посещения", () => {
  /** Сервер с профилем Ивана: в январе одно посещение, один пропуск и занятие впереди. */
  function withVisits() {
    return withIvan({
      "client-app/visits": (_body, query) =>
        json(
          query.get("monthOf") === null
            ? month(
                [
                  visit("0197a3c2-0000-7000-8000-000000000041", "2030-01-03", "PRESENT"),
                  visit("0197a3c2-0000-7000-8000-000000000042", "2030-01-10", "ABSENT"),
                ],
                ["2030-01-17"],
              )
            : { ...month([]), monthStart: "2029-12-01" },
        ),
    });
  }

  it("на главной «N из M»; календарь — был, не был, сегодня и впереди", async () => {
    renderApp(withVisits().fetch);
    expect(await screen.findByText("Посещения за месяц")).toBeInTheDocument();
    expect(screen.getByText("1 из 2")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Посещения за месяц/ }));
    expect(await screen.findByText("январь 2030 г.")).toBeInTheDocument();
    expect(screen.getByText("3").closest("li")).toHaveClass("was");
    expect(screen.getByText("10").closest("li")).toHaveClass("miss");
    expect(screen.getByText("15").closest("li")).toHaveClass("today");
    expect(screen.getByText("17").closest("li")).toHaveClass("plan");
    fireEvent.click(screen.getByRole("button", { name: "Назад" }));
    expect(await screen.findByText("Это кабинет клиента Иван")).toBeInTheDocument();
  });

  it("из «Ещё»; предыдущий месяц по дате, пустой — «проведённых занятий нет»", async () => {
    const { fetch, calls } = withVisits();
    renderApp(fetch);
    await openSection("Ещё");
    fireEvent.click(await screen.findByRole("button", { name: "Посещения" }));
    fireEvent.click(await screen.findByRole("button", { name: "Предыдущий месяц" }));
    expect(await screen.findByText("В этом месяце проведённых занятий нет")).toBeInTheDocument();
    expect(
      calls.some(
        (it) => it.path === "client-app/visits" && it.query.get("monthOf") === "2029-12-01",
      ),
    ).toBe(true);
  });
});

describe("медицинская справка", () => {
  /** Сервер главной Ивана со справкой в состоянии [certificateState]; загрузка ставит справку на проверку. */
  function certificateServer(certificateState: Readonly<Record<string, unknown>> | null) {
    let pending = false;
    const file = {
      id: "0190a000-0000-7000-8000-000000000010",
      url: "https://files.example.com/spravka.pdf",
      originalName: "spravka.pdf",
      contentType: "application/pdf",
      sizeBytes: 10,
    };
    return server({
      "client-app/profiles": () => json({ profiles: [profile(IVAN, "Иван")], newInvitations: 0 }),
      "client-app/balance": () =>
        json({ balance: { minorUnits: 0, currency: "RUB" }, unpaidSessions: 0, entries: [] }),
      "client-app/memberships": () => json({ memberships: [] }),
      "client-app/schedule": () => json(week([])),
      "client-app/medical-certificate": () =>
        json({
          certificate:
            certificateState === null
              ? null
              : { state: certificateState, document: file, pendingDocument: pending ? file : null },
        }),
      "client-app/medical-certificate/upload": () => {
        pending = true;
        return ok();
      },
    });
  }

  it("текущая справка действует, после загрузки — новая на проверке", async () => {
    const { fetch, calls } = certificateServer({
      type: "valid",
      until: "2026-12-10",
      expiringSoon: true,
    });
    renderApp(fetch);

    expect(await screen.findByText("Действительна до 10 декабря 2026 г.")).toBeInTheDocument();
    expect(screen.getByText("Скоро закончится")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Скачать справку" })).toHaveAttribute(
      "href",
      "https://files.example.com/spravka.pdf",
    );
    const input = screen.getByLabelText("Загрузить фото или PDF справки");
    expect(input).toHaveAttribute("accept", "image/*,application/pdf");
    fireEvent.change(input, {
      target: { files: [new File(["x"], "photo.jpg", { type: "image/jpeg" })] },
    });

    expect(await screen.findByText("Новая справка на проверке")).toBeInTheDocument();
    expect(screen.getByText("Действительна до 10 декабря 2026 г.")).toBeInTheDocument();
    const uploads = calls.filter((it) => it.path === "client-app/medical-certificate/upload");
    expect(uploads).toHaveLength(1);
    const form = uploads[0]?.body;
    expect(form instanceof FormData ? [...form.keys()] : null).toEqual([
      "orgId",
      "clientId",
      "file",
    ]);
    expect(form instanceof FormData ? form.get("orgId") : null).toBe(ORG);
    expect(form instanceof FormData ? form.get("file") : null).toBeInstanceOf(File);
  });

  it("файл больше 10 МБ не отправляется", async () => {
    const { fetch, calls } = certificateServer({ type: "missing" });
    renderApp(fetch);

    const input = await screen.findByLabelText("Загрузить фото или PDF справки");
    fireEvent.change(input, {
      target: { files: [new File([new Uint8Array(10 * 1024 * 1024 + 1)], "big.jpg")] },
    });

    expect(await screen.findByRole("alert")).toHaveTextContent("Файл больше 10 МБ");
    expect(calls.some((it) => it.path === "client-app/medical-certificate/upload")).toBe(false);
  });

  it("организация не ведёт справки — блока нет", async () => {
    const { fetch } = certificateServer(null);
    renderApp(fetch);

    expect(await screen.findByText("Это кабинет клиента Иван")).toBeInTheDocument();
    expect(screen.queryByText("Медицинская справка")).not.toBeInTheDocument();
  });
});
