# Спека API и эмиттеры

Спека HTTP API на [TypeSpec](https://typespec.io) и собственные эмиттеры, которые генерируют
по ней код сервера и клиентов. Цель — spec-first: роуты и схемы описываются здесь, а не в Kotlin.

Из спеки генерируются zod-контракты `crm/web/` и `cabinet/web/`, клиенты API Android-кабинета
(`cabinet/android/.../api/generated`) и iOS-кабинета (`cabinet/ios/Cabinet/API/Generated`), Kotlin-модели сервера
(`server/src/main/kotlin/org/athletica/crm/api/generated/models`) и роуты Ktor: на каждый `interface`
спеки — `XxxApi.kt` с интерфейсом и функцией `Route.xxxRoutes(api, …)` в `server/.../api/generated`; для
Rust-сервера (миграция, `openspec/changes/rust-server-migration`) — модели serde, трейты `XxxApi` и роутеры axum
в `server-rs/crates/api/src/generated`.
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
| `bindings/rust.tsp` | Привязки `@@rustType`: те же типы — к типам крейта `athletica-core` (`server-rs/crates/core`) |
| `tspconfig.yaml` | Опции эмиттеров; какой эмиттер запускать, выбирает команда (`--emit`) |
| `emitters/ktor/` | Эмиттер Kotlin/Ktor: модели, интерфейсы `<Сущность>Api` и `Route.<сущность>Routes()` на каждый `interface` |
| `emitters/axum/` | Эмиттер Rust/axum: `models.rs`, на каждый `interface` — трейт `XxxApi` и `xxx_routes()` |
| `emitters/zod/` | Эмиттер TypeScript: zod-схемы и манифест `endpoints` — `contracts.ts` веб-клиента и кабинета |
| `emitters/kotlin-client/` | Эмиттер Kotlin-клиента: модели и `CabinetApi` на Ktor client для `cabinet/android/` |
| `emitters/swift-client/` | Эмиттер Swift-клиента: модели и `CabinetApi` поверх транспорта приложения для `cabinet/ios/` |
| `emitters/fuzz/` | Эмиттер OpenAPI для фаззера e2e: `e2e/openapi/openapi.json` без `@noFuzz`-операций, со связями по id |

Эмиттеры — npm workspaces; у каждого свои golden-тесты (`test/cases/<кейс>/main.tsp` → `expected/`).

## Команды

```bash
mise run generate:server   # Kotlin: модели, интерфейсы и роуты (server/.../api/generated)
mise run generate:server-rs  # Rust: модели, трейты и роутеры axum (server-rs/crates/api/src/generated)
mise run generate:clients  # zod: crm/web/ и cabinet/web/src/api/generated/contracts.ts (= npm run contracts)
mise run generate:fuzz     # OpenAPI для фаззера: e2e/openapi/openapi.json
mise run generate:android  # Kotlin-клиент: cabinet/android/app/src/main/kotlin/org/athletica/cabinet/api/generated
mise run generate:ios      # Swift-клиент: cabinet/ios/Cabinet/API/Generated
mise run generate          # все цели
mise run typespec-test     # golden-тесты эмиттеров
```

Обновить golden-файлы после намеренного изменения вывода эмиттера:

```bash
cd typespec/emitters/<эмиттер> && npm run build && UPDATE=1 node --test dist/test/*.test.js
```

## Rust-сервер (axum)

Эмиттер `typespec-axum-emitter` компилирует `bindings/rust.tsp` (спека плюс привязки) и пишет в
`server-rs/crates/api/src/generated` (опции — `typespec-axum-emitter` в `tspconfig.yaml`):

- `mod.rs` и `models.rs` — модели всех схем спеки: `struct` с `Serialize`/`Deserialize` на model, `enum` с
  `#[serde(rename)]` на enum, `enum` с `#[serde(tag = …)]` на `@discriminated` union (дискриминатор пишет
  union; у варианта своего поля-дискриминатора нет), `#[serde(untagged)]` на union scalar'ов. JSON — как
  `serverJson`: в ответе все поля, пустые — `null`; `x?: T = v` — поле со значением по умолчанию, `x?: T` —
  `Option` с `None` по умолчанию, обязательное `T | null` — `Option`, которое нельзя пропустить;
  `Record<T>` — `IndexMap`. Модель с дефолтом `#{}` получает `Default`.
- `<группа>.rs` на каждый `interface` (или namespace операций вне interface) — `pub trait <Группа>Api` и
  `pub fn <группа>_routes(api, auth) -> Router`. Метод получает `&mut Call` (запрос и заголовки ответа, как
  `call` у Ktor), контекст схемы аутентификации и параметры: query, path и заголовки — по отдельности
  (`@query x?: T = v` уже с дефолтом), тело — моделью, multipart — `axum::extract::Multipart`. Роутер
  строит контекст резолвером (`auth-resolver`, метод из `auth-contexts`) до разбора запроса и отвечает
  `void` — `void-status` с `{}` (`void-body: unit`), байтами — `Vec<u8>`, остальным — JSON.

Тип, который уже есть в `core`, привязывается в `bindings/rust.tsp`:

```tsp
@@rustType(Athletica.ClientId, "athletica_core::ids::ClientId");
```

Каждый тип, привязанный в `kotlin.tsp`, должен быть привязан и здесь — иначе эмиттер сгенерирует свой тип
вместо типа `core`; это и полный список привязок проверяет golden-тест `emitters/axum/test/bindings.test.ts`
(обновить: `UPDATE=1`, как остальные golden-файлы). Сверх `kotlin.tsp` привязаны `LocalDate`, `LocalTime` и
`Instant`: Kotlin берёт их из kotlinx-datetime по базовому scalar'у, а Rust — строгие типы `athletica_core::time`
(форматы kotlinx-datetime; serde jiff принимает больше). Сгенерированный код и отличия от Kotlin —
`server-rs/README.md`, «Сгенерированный код».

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

## Клиент Android-кабинета (kotlin-client)

Эмиттер `typespec-kotlin-client-emitter` печатает по операциям namespace `Cabinet` (опция `namespaces`)
три файла в пакет `org.athletica.cabinet.api.generated`:

- `Models.kt` — только типы, достижимые из операций: `@Serializable data class` на model,
  `enum class` с `@SerialName` на enum, `sealed interface` с `@JsonClassDiscriminator` на
  `@discriminated` union (вариант без полей — `data object`). Scalar над объявленным scalar'ом
  (`ClientId extends Uuid`) — `value class` над `String`; scalar с ограничением, шаблоном, форматом над
  стандартным scalar'ом (`Uuid`) или над датой и временем — тип своей основы: `String`, `LocalDate`,
  `LocalTime` (kotlinx-datetime), `Instant` (`kotlin.time`). `Money` — обычная модель, как в JSON.
- `CabinetApi.kt` — `interface CabinetApi` с `suspend`-методом на операцию и `KtorCabinetApi(HttpClient)`:
  query — аргументы (`T? = null` для необязательных), тело — `setBody`, multipart — `submitFormWithBinaryData`
  с файлом `UploadFile`, `void` — `Unit`. Пути печатаются относительными (`client-app/home`, опция
  `path-prefix`): базовый адрес `…/api/` задаёт `DefaultRequest` приложения. Операция с `@useAuth(NoAuth)`
  помечается атрибутом `AuthCircuitBreaker` (как `markAsRefreshTokenRequest()`): плагин `Auth` не шлёт на ней токен и не обновляет сеанс на её 401.
- `ApiResult.kt` — `ApiResult<T>` (`Success` | `Failure(ApiError)`) и `ApiError` (`Business(status, code, message)`,
  `Unauthenticated`, `Unavailable`, `Contract`), как `ApiResult` веба: ошибки — значения, а не исключения.

Конструкция спеки, которой нет в `Cabinet` (path-параметры, union без `@discriminated`, безымянные модели,
query-параметр не scalar), — ошибка эмиттера, а не молчаливый пропуск.

## Клиент iOS-кабинета (swift-client)

Эмиттер `typespec-swift-client-emitter` обходит спеку так же, как `kotlin-client` (golden-входы
`test/cases/*/main.tsp` у них одинаковые), и печатает по операциям namespace `Cabinet` три файла:

- `Models.swift` — только достижимые типы: `struct: Codable, Hashable, Sendable` на model, `enum: String`
  на enum (случаи в lowerCamelCase: `LAST_MONTH` → `lastMonth`, значение — как в JSON), `enum` с
  associated value на `@discriminated` union (дискриминатор пишет и читает сам union). Scalar над
  объявленным scalar'ом — `struct XxxId { let value: String }` с однозначным кодированием; остальные —
  тип основы: `String`, `Int` (`int8`–`int32`), `Int64`, `LocalDate`, `LocalTime`, `Date`.
  Необязательное поле или `T | null` — опционал; поле с дефолтом — значение в объявлении и
  `decodeIfPresent ?? v` в явном `init(from:)`; обязательное `T | null` пишется явным `null`.
  Неизвестные поля JSON игнорируются.
- `CabinetApi.swift` — `protocol CabinetApi` с `async`-методом на операцию и `URLSessionCabinetApi(client:)`:
  query — `URLQueryItem` (пустой опционал не передаётся), тело — JSON, multipart — `MultipartForm` в памяти
  с файлом `UploadFile(fileName, contentType, data)` (готовое тело можно отправить повторно после refresh),
  `void` — `Void`. Пути относительные (`client-app/home`), базовый адрес `…/api/` — в `ApiClient`.
- `ApiSupport.swift` — `ApiResult<T>`, `ApiError` (`business`, `unauthenticated`, `unavailable`, `contract`),
  протокол транспорта `ApiTransport.send(_:authorized:)` (у операции `@useAuth(NoAuth)` — `authorized: false`:
  без токена и без refresh на её 401; авторизацию, `User-Agent` и язык добавляет приложение),
  `LocalDate`/`LocalTime` и JSON-кодеки: `Date` читается из ISO 8601 с долями секунды и без.

Неподдержанная конструкция — ошибка эмиттера, как у `kotlin-client`.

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
- Эмиттер axum не поддерживает cookie-параметры и схему аутентификации без записи в `auth-contexts`
  (ktor-эмиттер умеет `authenticate` без контекста) — это ошибка эмиттера, а не молчаливый пропуск.
