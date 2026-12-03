# Спека API и эмиттеры

Спека HTTP API на [TypeSpec](https://typespec.io) и собственные эмиттеры, которые генерируют
по ней код сервера и клиентов. Цель — spec-first: роуты и схемы описываются здесь, а не в Kotlin.

Переход идёт по шагам: zod-контракты `crm/web/` и `cabinet/web/` и Kotlin-модели сервера
(`server/src/main/kotlin/org/athletica/crm/api/generated/models`) уже генерируются из спеки. Роуты
кабинета (namespace `Cabinet`) тоже генерируются: `CabinetApi.kt` и `CabinetRoutes.kt` лежат в
`server/.../api/generated`, сервер реализует интерфейсы `ClientAppApi`/`ClientAppAuthApi`. Роуты CRM
пишутся в `typespec/tsp-output/` (не коммитится) и в сборку не подключены — CRM по-прежнему работает
на `RouteWithContext`, но принимает и отдаёт сгенерированные модели.

Сгенерированный код хранится в репозитории для всех целей: изменение спеки видно в диффе PR
вместе с его последствиями, а Gradle, Docker и фронтенды собираются без Node и TypeSpec. CI
(job `contracts`) перегенерирует код и падает, если он отличается от закоммиченного. Когда сервер
перейдёт на спеку, интерфейсы и роуты тоже переедут из `tsp-output/` в исходники `server`.

## Структура

| Путь | Что это |
|---|---|
| `main.tsp` | Спека: модели, scalar'ы и операции, сгруппированные в `interface` по сущностям |
| `bindings/kotlin.tsp` | Привязки `@@kotlinType`: типы спеки, которые уже есть в Kotlin (`server/.../core`), не генерируются |
| `tspconfig.yaml` | Опции эмиттеров; какой эмиттер запускать, выбирает команда (`--emit`) |
| `emitters/ktor/` | Эмиттер Kotlin/Ktor: модели, интерфейсы `<Сущность>Api` и `Route.<namespace>Routes()` на каждый namespace под сервисом (`server-dirs` — куда писать) |
| `emitters/zod/` | Эмиттер TypeScript: zod-схемы и манифест `endpoints` — `contracts.ts` веб-клиента и кабинета |

Эмиттеры — npm workspaces; у каждого свои golden-тесты (`test/cases/<кейс>/main.tsp` → `expected/`).

## Команды

```bash
mise run generate:server   # Kotlin: модели (server/.../api/generated) + интерфейсы и роуты (tsp-output)
mise run generate:clients  # zod: crm/web/ и cabinet/web/src/api/generated/contracts.ts (= npm run contracts)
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

## Аутентификация

`@useAuth(Схема)` на операции, interface или namespace оборачивает сгенерированный роут в
`authenticate("Схема")`: имя модели схемы (`model ClientJwt is BearerAuth`) — имя провайдера Ktor.
`@useAuth(NoAuth)` снимает аутентификацию с операции. Необязательная аутентификация (`A | NoAuth`) пока
не поддерживается.

## Известные ограничения

- Пока роуты CRM не генерируются из спеки, пути и методы поддерживаются вручную: расхождение
  маршрута сервера со спекой ничто не проверяет — его покажут только упавшие запросы фронтендов и e2e.
  Схемы расходиться не могут: сервер работает на сгенерированных моделях.
- Mobile пока не собирается: ему нужны свои модели из спеки (namespace `Cabinet`).
