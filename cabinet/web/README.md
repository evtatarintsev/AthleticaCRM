# Кабинет клиента

Веб-кабинет клиента на `clients.<домен>`: TypeScript + React + Vite. Отдельный проект со своим
образом `cabinet`; к CRM (`crm/web/`) не относится и выпускается отдельно
(изменение `openspec/changes/archive/2026-11-27-client-cabinet-web`, design §2).

## Команды

```bash
npm run dev        # dev-сервер на http://localhost:5174, /api → dev-nginx https://clients.athletica.crm (API_PROXY)
npm run format
npm run check      # typecheck + eslint + type-coverage + prettier --check + vitest
npm run contracts  # перегенерировать src/api/generated/ из спеки typespec/ (namespace Cabinet)
```

Локальный хост `clients.athletica.crm` разрешён в `vite.config.ts` (как `app.athletica.crm` у CRM).

## Правила

Те же, что у `crm/web/` (см. `crm/web/README.md` и раздел «Web Client» в `CLAUDE.md`): без `any`, `as`,
non-null `!` и `@ts-*`-директив, `eslint-disable` не действует, внешние данные декодируются
zod-схемой, видимые строки — из `src/i18n/ru.ts` / `en.ts`.

Код взят из `crm/web/` копированием и дальше живёт своей жизнью: общего npm-пакета нет (design §2).

## Исключения из строгих правил

Нет.
