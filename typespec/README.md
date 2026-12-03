# Спека API и эмиттеры

Спека HTTP API на [TypeSpec](https://typespec.io) и собственные эмиттеры, которые генерируют
по ней код сервера и клиентов. Цель — spec-first: роуты и схемы описываются здесь, а не в Kotlin.

Из спеки генерируются zod-контракты `crm/web/` и `cabinet/web/`, Kotlin-модели сервера
(`server/src/main/kotlin/org/athletica/crm/api/generated/models`) и роуты Ktor: на каждый `interface`
спеки — `XxxApi.kt` с интерфейсом и функцией `Route.xxxRoutes(api, …)` в `server/.../api/generated`.
Сервер только реализует интерфейсы (`routes/*Routes.kt`) и подключает роуты в `Application.kt`.
Вне спеки — только вебхук ЮKassa: его подпись проверяется по сырому телу до разбора.

Сгенерированный код хранится в репозитории для всех целей: изменение спеки видно в диффе PR
вместе с его последствиями, а Gradle, Docker и фронтенды собираются без Node и TypeSpec. CI
(job `contracts`) перегенерирует код и падает, если он отличается от закоммиченного.

## Структура

| Путь | Что это |
|---|---|
| `main.tsp` | Спека: модели, scalar'ы и операции, сгруппированные в `interface` по сущностям |
| `bindings/kotlin.tsp` | Привязки `@@kotlinType`: типы спеки, которые уже есть в Kotlin (`server/.../core`), не генерируются |
| `tspconfig.yaml` | Опции эмиттеров; какой эмиттер запускать, выбирает команда (`--emit`) |
| `emitters/ktor/` | Эмиттер Kotlin/Ktor: модели, интерфейсы `<Сущность>Api` и `Route.<сущность>Routes()` на каждый `interface` |
| `emitters/zod/` | Эмиттер TypeScript: zod-схемы и манифест `endpoints` — `contracts.ts` веб-клиента и кабинета |
| `emitters/fuzz/` | Эмиттер OpenAPI для фаззера e2e: `e2e/openapi/openapi.json` без `@noFuzz`-операций, со связями по id |

Эмиттеры — npm workspaces; у каждого свои golden-тесты (`test/cases/<кейс>/main.tsp` → `expected/`).

## Команды

```bash
mise run generate:server   # Kotlin: модели, интерфейсы и роуты (server/.../api/generated)
mise run generate:clients  # zod: crm/web/ и cabinet/web/src/api/generated/contracts.ts (= npm run contracts)
mise run generate:fuzz     # OpenAPI для фаззера: e2e/openapi/openapi.json
mise run generate          # все цели
mise run typespec-test     # golden-тесты эмиттеров
```

Обновить golden-файлы после намеренного изменения вывода эмиттера:

```bash
cd typespec/emitters/<эмиттер> && npm run build && UPDATE=1 node --test dist/test/*.test.js
```

## Контракты фронтендов (zod)

Операции namespace `Crm` попадают в `crm/web/src/api/generated/contracts.ts`, `Cabinet` — в
`cabinet/web/src/api/generated/contracts.ts` (опция `files` в `tspconfig.yaml`). В файл идут только
типы, достижимые из его операций.

- Поле `x?: T` — поле со значением по умолчанию: в запросе необязательно (`.optional()`), в ответе
  обязательно. Тип с такими полями, который встречается и в запросе, и в ответе, получает вторую
  схему `XxxInput` для запросов.
- Scalar спеки — номинальный тип: своя схема с брендом (`ClientId`, `LocalDate`). Без бренда,
  выражением на месте, печатаются scalar'ы с ограничениями длины или диапазона (`NonBlankName`)
  и формат над стандартным scalar'ом (`Uuid`). Поэтому id объявляются как `scalar XxxId extends Uuid`.
- Query-параметры операции собираются в безымянный `z.object` в `endpoints`; path-параметры
  в схему запроса не входят.

## Дефолты полей

`x?: T = v` — поле со значением по умолчанию: в Kotlin `val x: T = v` (непустое), в zod-запросе
необязательное, в ответе обязательное. `x?: T` без значения — `T? = null`. Дефолт-объект пишется
только как `#{}` (модель со своими дефолтами), значение привязанного scalar'а строится его
smart constructor'ом: `horizon?: WidgetHorizon = 30` → `WidgetHorizon.from(30)`.

## Привязка к существующим типам

Тип спеки, у которого в Kotlin уже есть класс (id, `Money`, value-класс с инвариантом, доменный enum,
дискриминированный union), привязывается в `bindings/kotlin.tsp`:

```tsp
@@kotlinType(Athletica.ClientId, "org.athletica.crm.core.entityids.ClientId");
```

Такой тип не генерируется; код ссылается на указанный класс, а query/path/header-параметры
разбираются его сериализатором. У привязанного union не генерируются и варианты.

## Документ для фаззера

`emitters/fuzz` строит OpenAPI стандартным `@typespec/openapi3` и дописывает к нему две вещи:

- операции с `@noFuzz("причина")` (на операции или на всём `interface`) из документа удаляются. Причина
  обязательна: пустая строка — ошибка компиляции спеки;
- к успешным ответам добавляются OpenAPI links «производитель → потребитель». Id сущности — scalar поверх
  `@format("uuid")` (`scalar ClientId extends Uuid`). Производитель — операция, в ответе которой есть поле
  такого типа (для массивов берётся первый элемент), потребитель — операция с полем этого типа на верхнем уровне
  тела или в query. По links фаззер вызывает `clients/edit` с id клиента, созданного `clients/create`.
  Связи руками не пишутся: новый тип id и новые операции получают их после перегенерации.

```tsp
using TypeSpec.Fuzz;

@route("/auth/logout") @noFuzz("завершает сессию прогона") @post logout(): void | BadRequest;
```

Как документ прогоняется на стенде — `e2e/README.md`.

## Аутентификация

`@useAuth(Схема)` на операции, interface или namespace оборачивает сгенерированный роут в
`authenticate("Схема")`: имя модели схемы (`model ClientJwt is BearerAuth`) — имя провайдера Ktor.
Namespace `Crm` и `Cabinet` закрыты по умолчанию (`EmployeeJwt`, `ClientJwt`), публичные операции
помечены `@useAuth(NoAuth)`. Необязательная аутентификация (`A | NoAuth`) пока не поддерживается.

Опция `auth-contexts` в `tspconfig.yaml` сопоставляет схеме тип контекста: методы её операций получают
`context(ctx: EmployeeRequestContext)` (или `ClientAccountContext`), а `Route.xxxRoutes(api, employeeJwt)`
принимает функцию, которая строит контекст из запроса.

## Известные ограничения

- Реализация интерфейса, которую забыли подключить в `Application.kt`, компилятором не ловится:
  маршрут просто отвечает 404.
- Mobile пока не собирается: ему нужны свои модели из спеки (namespace `Cabinet`).
