# Design

## Context

Мотивация — в proposal.md. Текущее состояние, от которого зависит подход:

- `AppError` и `DomainError` — интерфейсы в `shared/.../core/errors/AppError.kt`, `CommonDomainError` — data class. Других реализаций немного: `EmployeeBlocked` и `SessionRevoked` (`data object`), sealed-типы `DbError`/`ConstraintViolation`, `CodeDeliveryError`, `SignUpError`, `PaymentGatewayError`, ошибка в `Payments`, `UserNotFound`, функция `assistantError(...)`.
- Маршрут оборачивает тело в `either { }` и вызывает `respondError`: `DomainError` → 400, прочее → `throw UnhandledAppError` → `StatusPages`. `StatusPages` отвечает 401 на `EmployeeBlocked`/`SessionRevoked` (сравнение по ссылке) и 500 на всё остальное.
- `Database.transaction` откатывает транзакцию по `catch (e: Exception)`. `raise` внутри построен на `CancellationException`, поэтому откат сейчас срабатывает так же, как сработает на обычный `throw`.
- `QueryBuilder.guarded` ловит `R2dbcDataIntegrityViolationException` и поднимает через `raise` ошибку из `onViolation` или `ConstraintViolation`.
- Mobile: `ClientApi.call` возвращает `Either<ApiError, T>`, `ApiError` — sealed interface (`Business`, `Unavailable`), `Loader` хранит `LoadState.Failed(error)`.

## Goals / Non-Goals

**Goals:**
- Один механизм ошибок — исключения. Каждый шаг миграции оставляет сборку и тесты зелёными.
- HTTP-ответы на ошибки остаются байт в байт прежними (статус, `code`, `message`).
- Места, где ошибку действительно разбирают, сохраняют поведение и ловят ошибку по конкретному типу.

**Non-Goals:**
- Перепроектировать коды ошибок или дробить `CommonDomainError` на типы.
- Менять `web/`, `cabinet/`, контракты и e2e-сценарии.
- Отключать стектрейсы и другие оптимизации исключений.

## Decisions

### 1. Исключениями становятся сами `AppError`/`DomainError`, без параллельного `AppException`

```kotlin
open class AppError(val code: String, override val message: String) : RuntimeException(message)
open class DomainError(code: String, message: String) : AppError(code, message)
data class CommonDomainError(...) : DomainError(code, message)
```

Пока объект — `AppError`, `raise(X)` продолжает компилироваться. Поэтому после шага 1 оба механизма живут вместе: старый код поднимает ошибку через `raise`, новый бросает через `throw`, а `either {}` в маршруте и `StatusPages` обрабатывают оба случая. Миграцию можно вести по пакетам и коммитить в любом промежуточном состоянии.

*Альтернатива* — отдельный `AppException` с переходным мостом. Отклонена: появляется вторая иерархия и переходный код, который потом придётся удалять.

*Цена* — наследование от `RuntimeException` вместо интерфейса. Для исключений иначе нельзя.

Реализации, которые сейчас `interface`/`data object`, становятся классами. Sealed interface (`DbError`, `CodeDeliveryError`, `PaymentGatewayError`) превращается в sealed class поверх `AppError`. `EmployeeBlocked` и `SessionRevoked` становятся `class`: синглтон-исключение хранит стектрейс первого броска.

### 2. `StatusPages` — единственный общий обработчик HTTP

- `EmployeeBlocked`, `SessionRevoked` → 401 «Token expired or invalid» (проверка через `is`, а не `==`);
- `DomainError` → 400 `ErrorResponse(code, message)`;
- прочие `AppError` и `Throwable` → 500 `INTERNAL_ERROR` с записью в лог.

`respondError` и обёртки `either { }.onLeft { respondError }` в маршрутах удаляются, когда мигрирует соответствующий файл маршрутов. `RoutingCall.body()` бросает `CommonDomainError("INVALID_REQUEST", …)`.

### 3. `ensure`/`ensureNotNull` — свои, с теми же именами

В `shared/.../core/errors/` функции `inline fun ensure(condition: Boolean, error: () -> AppError)` и `inline fun <T : Any> ensureNotNull(value: T?, error: () -> AppError): T` с `contract { returns() implies … }`, чтобы smart cast работал как в Arrow. В вызывающем коде меняется только импорт.

*Альтернатива* — stdlib `require`/`check`. Отклонена: они бросают `IllegalArgumentException`/`IllegalStateException` без `code`.

### 4. `onViolation` сохраняет API

Сигнатура `onViolation(constraint) { DomainError }` остаётся: лямбда возвращает ошибку, бросает её `guarded`. `ConstraintViolation` становится подклассом `AppError`, поэтому без сопоставления это HTTP 500, как и сейчас.

### 5. `orThrow` и `UnhandledAppError` удаляются

Вне HTTP (фоновые задачи, CLI, фикстуры) исключение и так долетает до верхнего `catch` цикла или процесса. `getOrElse { throw IllegalStateException(...) }` в планировщиках превращается в прямой вызов. Если нужен контекст, верхний `catch` цикла пишет его в лог.

### 6. Где разрешён `catch`

Ловить можно только конкретный тип. Перехватывать `AppError`, `DomainError` или `Exception` разрешено только на перечисленных границах:

| Граница | Что ловит |
|---|---|
| `StatusPages` | всё (решение 2) |
| верхний цикл фоновых задач и CLI | `Exception`, как сейчас |
| `AssistantService` (вызов инструмента LLM) | `DomainError` → JSON с ошибкой для модели |
| сериализаторы умных конструкторов | `DomainError` → `SerializationException` |
| `ValueParsers` и разбор строк импорта | `DomainError` от умного конструктора → ошибка строки |
| `VerificationCodeDelivery` | `CodeDeliveryError.Undeliverable` → следующий канал |
| вебхук ЮKassa (`CheckoutRoutes`) | `PaymentAlreadyProcessed` → 200 |
| mobile `Loader` | `ApiError` → `LoadState.Failed` |

Правило записывается в CLAUDE.md.

### 7. Умные конструкторы бросают исключение

`X.from()` бросает `DomainError`. При чтении из БД (`either { WidgetHorizon.from(...) }.getOrElse { error(it) }`, `getOrNull()!!` в `DbGroupSchedule`) — прямой вызов: битые данные дают 500, как и сейчас. Отдельных `fromOrNull` не заводим.

### 8. Ошибки строк импорта — значение

`Raise<Pair<AssistantImportRowError, String?>>` в `ImportRows` заменяется возвратом результата строки (sealed-результат или пара «значение / ошибка»): ошибка строки CSV — штатный исход. `ImportClientsCommit` уже собирает ошибки в список, ему хватает перевода `fold` на `ValueParsers`, которые возвращают `null`/значение.

### 9. Mobile: `ApiError` — исключение

`sealed class ApiError : RuntimeException` (`Business(code, message)`, `Unavailable`). `ClientApi` возвращает `T` и бросает `ApiError`. `call` по-прежнему ловит исключения Ktor и превращает их в `Unavailable`, `CancellationException` пробрасывает. `Loader` ловит только `ApiError`. Экраны, которые делают `fold`/`onLeft` по результату `ClientApi`, переходят на `try`/`catch (e: ApiError)`.

### 10. Тесты

`assertIs<Either.Right<T>>(x).value` → прямой вызов. Проверка ошибки → `assertFailsWith<CommonDomainError> { … }` с проверкой `code`. Своих хелперов нет. Тесты мигрируют вместе со своим пакетом `main`.

### 11. `parZip` → `coroutineScope { async }`

Один вызов в `ProfileRoutes` переписывается на `coroutineScope { val a = async { … }; val b = async { … }; … }`.

## Risks / Trade-offs

- [`either { X.from() }.getOrNull()` перестанет перехватывать ошибку, когда `X.from` начнёт бросать] → умный конструктор мигрирует в одной таске со всеми местами, где он вызывается как проверка (решение 7). Поиск: `grep "either { .*\.from("`.
- [Широкий `catch (e: Exception)` в бизнес-коде теперь глотает доменные ошибки] → так же он глотал и `raise`, поведение не меняется. Каждый из ~116 `try`/`catch` при миграции пакета проверяется на соответствие решению 6.
- [Ошибка 401 перестанет распознаваться после превращения синглтонов в классы] → проверка через `is` в `StatusPages` и тест маршрута на заблокированного сотрудника и отозванную сессию.
- [Изменится тело или статус HTTP-ответа на ошибку] → тесты маршрутов, `npm run contracts` с пустым diff, `mise run e2e`.
- [`data class` поверх `RuntimeException`: `equals` сравнивает только поля конструктора, стектрейс не учитывает] → это и нужно для `assertEquals` в тестах.
- [Объём: ~400 + 129 файлов] → миграция по пакетам, сборка остаётся зелёной после каждого (решение 1).

## Migration Plan

1. Типы ошибок, `StatusPages`, `ensure`/`ensureNotNull`. Сборка зелёная, Arrow ещё подключён.
2. `storage` (`QueryBuilder`) и общие хелперы маршрутов.
3. Пакеты `server` по слоям: `domain` → `read` → `usecases` → `routes`/`assistant`/`admin`/`infra`, каждый вместе со своими тестами.
4. `shared` — умные конструкторы вместе с местами, где они вызываются как проверка.
5. `mobile`.
6. Удалить Arrow из Gradle, `orThrow`, `UnhandledAppError`, обновить документацию, полная проверка.

Откат — `git revert` ветки. Данные и схема БД не меняются.
