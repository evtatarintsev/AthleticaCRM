# Спека API и эмиттеры

Спека HTTP API на [TypeSpec](https://typespec.io) и собственные эмиттеры, которые генерируют
по ней код сервера и клиентов. Цель — spec-first: роуты и схемы описываются здесь, а не в Kotlin.

Переход идёт по шагам: zod-контракты `web/` и `cabinet/` уже генерируются из спеки; Kotlin-код
пишется в `typespec/tsp-output/` (не коммитится) и в сборку не подключён — сервер по-прежнему
работает на `RouteWithContext`.

Сгенерированный код хранится в репозитории для всех целей: изменение спеки видно в диффе PR
вместе с его последствиями, а Gradle, Docker и фронтенды собираются без Node и TypeSpec. CI
перегенерирует код и падает, если он отличается от закоммиченного (как job `contracts` для zod).
Когда сервер перейдёт на спеку, Kotlin-вывод переедет из `tsp-output/` в исходники `shared`
и `server` и получит такую же проверку.

## Структура

| Путь | Что это |
|---|---|
| `main.tsp` | Спека: модели, scalar'ы и операции, сгруппированные в `interface` по сущностям |
| `bindings/kotlin.tsp` | Привязки `@@kotlinType`: типы спеки, которые уже есть в Kotlin (`shared`), не генерируются |
| `tspconfig.yaml` | Опции эмиттеров; какой эмиттер запускать, выбирает команда (`--emit`) |
| `emitters/ktor/` | Эмиттер Kotlin/Ktor: модели, интерфейсы `<Сущность>Api` и `Route.athleticaRoutes()` |
| `emitters/zod/` | Эмиттер TypeScript: zod-схемы и манифест `endpoints` — `contracts.ts` веб-клиента и кабинета |

Эмиттеры — npm workspaces; у каждого свои golden-тесты (`test/cases/<кейс>/main.tsp` → `expected/`).

## Команды

```bash
mise run generate:server   # Kotlin: модели (shared) + интерфейсы и роуты (server)
mise run generate:clients  # zod: web/ и cabinet/src/api/generated/contracts.ts (= npm run contracts)
mise run generate          # все цели
mise run typespec-test     # golden-тесты эмиттеров
```

Обновить golden-файлы после намеренного изменения вывода эмиттера:

```bash
cd typespec/emitters/<эмиттер> && npm run build && UPDATE=1 node --test dist/test/*.test.js
```

## Контракты фронтендов (zod)

Операции namespace `Crm` попадают в `web/src/api/generated/contracts.ts`, `Cabinet` — в
`cabinet/src/api/generated/contracts.ts` (опция `files` в `tspconfig.yaml`). В файл идут только
типы, достижимые из его операций.

- Поле `x?: T` — поле со значением по умолчанию: в запросе необязательно (`.optional()`), в ответе
  обязательно. Тип с такими полями, который встречается и в запросе, и в ответе, получает вторую
  схему `XxxInput` для запросов.
- Scalar спеки — номинальный тип: своя схема с брендом (`ClientId`, `LocalDate`). Без бренда,
  выражением на месте, печатаются scalar'ы с ограничениями длины или диапазона (`NonBlankName`)
  и формат над стандартным scalar'ом (`Uuid`). Поэтому id объявляются как `scalar XxxId extends Uuid`.
- Query-параметры операции собираются в безымянный `z.object` в `endpoints`; path-параметры
  в схему запроса не входят.

## Привязка к существующим типам

Тип спеки, у которого в Kotlin уже есть класс (id, `Money`, value-класс с инвариантом, доменный enum,
дискриминированный union), привязывается в `bindings/kotlin.tsp`:

```tsp
@@kotlinType(Athletica.ClientId, "org.athletica.crm.core.entityids.ClientId");
```

Такой тип не генерируется; код ссылается на указанный класс, а query/path/header-параметры
разбираются его сериализатором. У привязанного union не генерируются и варианты.

## Известные ограничения

- Пока сервер не генерируется из спеки, она поддерживается вручную: после изменения схем в `shared`
  или маршрутов поправить спеку. Расхождение спеки с сервером ничто не проверяет — его покажут
  только упавшие запросы фронтендов и e2e.
- Дефолты полей (`= emptyList()`) в спеке не выражены: такие поля генерируются как `T? = null`.
