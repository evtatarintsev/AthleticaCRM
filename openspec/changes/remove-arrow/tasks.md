# Tasks

Общая проверка для каждой таски, если не указано другое: `./gradlew build` и `./gradlew ktlintFormat` проходят. Arrow остаётся подключённым до группы 7, поэтому промежуточные состояния собираются.

## 1. Типы ошибок и общий обработчик

- [ ] 1.1 `shared/.../core/errors/AppError.kt`: `AppError` и `DomainError` превращаются в `open class` поверх `RuntimeException` (design, решение 1), `CommonDomainError` остаётся data class. Все реализации переводятся на классы: `EmployeeBlocked`, `SessionRevoked` (синглтоны становятся `class`), `DbError`/`ConstraintViolation`, `CodeDeliveryError`, `SignUpError`, `PaymentGatewayError`, ошибка в `Payments`, `UserNotFound`, `assistantError(...)`. Места, где эти ошибки сравниваются через `==`, переходят на `is`. Проверка: `./gradlew build`, все существующие тесты зелёные без правок логики.
- [ ] 1.2 `shared/.../core/errors/`: свои `ensure` и `ensureNotNull` на Kotlin contracts (решение 3) и юнит-тест в `shared` (бросает переданную ошибку, после вызова работает smart cast). Arrow-версии пока не трогаем. Проверка: тест в `shared` проходит.
- [ ] 1.3 `StatusPages` в `Application.kt` (решение 2): `EmployeeBlocked`/`SessionRevoked` → 401, `DomainError` → 400 `ErrorResponse(code, message)`, прочие `AppError`/`Throwable` → 500. Ветку `UnhandledAppError` пока оставляем. Проверка: тест маршрута, который бросает `CommonDomainError` через `throw`, получает тот же 400 и тело, что и через `raise`; тесты на 401 для заблокированного сотрудника и отозванной сессии.

## 2. Хранилище и инфраструктура маршрутов

- [ ] 2.1 `storage/Database.kt`, `QueryBuilder`: `execute`/`list`/`firstOrNull`/`guarded` без `Raise`, `guarded` бросает ошибку из `onViolation` или `ConstraintViolation` (решение 4). Проверка: существующие тесты на `onViolation` (уникальные имена групп, логин при регистрации) зелёные; тест, что неизвестное нарушение даёт `ConstraintViolation`.
- [ ] 2.2 `routes/RouteWithContext.kt`: `post`/`get` и `body()` без `Raise` и `either`, `body()` бросает `INVALID_REQUEST`. `respondError` остаётся, пока его используют немигрированные маршруты. Проверка: тесты маршрутов на некорректное тело и на доменную ошибку дают прежние 400 и тело.

## 3. Сервер: слой `domain`

Каждая таска: `raise` → `throw`, `Raise<…>` убирается из сигнатур, `ensure` переключается на импорт из `core/errors`. Тесты пакета (`server/src/test/.../domain/<пакет>`) переводятся на прямой вызов и `assertFailsWith` (решение 10). Каждый `try`/`catch` в пакете проверяется по решению 6. Проверка: `./gradlew test --tests "org.athletica.crm.domain.<пакет>.*"` и `./gradlew build`.

- [ ] 3.1 `domain/auth`, `domain/employees`, `domain/org`, `domain/branch`, `domain/hall`.
- [ ] 3.2 `domain/clients`, `domain/clientnotes`, `domain/leadSource`, `domain/discipline`, `domain/groups`.
- [ ] 3.3 `domain/sessions`, `domain/attendance`, `domain/attendancecontrol`, `domain/memberships`, `domain/tariffs`.
- [ ] 3.4 `domain/ledger`, `domain/sales`, `domain/orgbalance`, `domain/payment`, `domain/audit`.
- [ ] 3.5 `domain/clientapp` (включая `codes`: отправители кодов бросают `CodeDeliveryError`), `domain/channels`, `domain/conversations`, `domain/messagedelivery`, `domain/mail`, `domain/events`, `domain/widgets`.
- [ ] 3.6 Остальные пакеты `domain/**`, которые ещё ссылаются на Arrow. Проверка: `grep -rlE "import arrow" server/src/main/kotlin/org/athletica/crm/domain` пуст.

## 4. Сервер: `read`, `usecases`, маршруты и прочее

- [ ] 4.1 `read/**` вместе с тестами в `server/src/test/.../read/`. Проверка: `./gradlew test --tests "org.athletica.crm.read.*"`, `grep -rlE "import arrow" .../read` пуст.
- [ ] 4.2 `usecases/**`, кроме импорта. `VerificationCodeDelivery` ловит `CodeDeliveryError.Undeliverable` и пробует следующий канал, на `Failed` останавливается (решение 6). В `MembershipScheduler` и `DebitReconciliation` прямой вызов вместо `getOrElse { throw IllegalStateException }`. Проверка: `VerificationCodeDeliveryTest` на «нельзя доставить → следующий канал» и «ошибка провайдера → стоп», тесты пакета `usecases`.
- [ ] 4.3 Импорт: `usecases/clients/import` (`ValueParsers` ловит `DomainError` умного конструктора и возвращает ошибку значением, `ImportClientsCommit`) и `assistant/imports` (`ImportRows` без `Raise<Pair<…>>`, ошибка строки возвращается значением, решение 8). Проверка: тесты пробного импорта и записи дают те же ошибки строк, что и раньше.
- [ ] 4.4 `assistant/AssistantService`: вызов инструмента ловит `DomainError` и отдаёт модели прежний JSON `{"error": code, …}`. Проверка: тест инструмента с доменной ошибкой возвращает тот же JSON.
- [ ] 4.5 `routes/**`: убрать `either { }.fold/onLeft { respondError }`, ответ на ошибку даёт `StatusPages`. Вебхук ЮKassa в `CheckoutRoutes` ловит `PaymentAlreadyProcessed` → 200, прочие ошибки → 500. `parZip` в `ProfileRoutes` → `coroutineScope { async }` (решение 11). Удалить `respondError`. Проверка: тесты маршрутов зелёные, тест вебхука на повторную доставку (200) и на сбой зачисления (500).
- [ ] 4.6 `infra/**`, `admin/**`, `demo/**`, `Application.kt`, `Di.kt` и фоновые воркеры: без `orThrow` и `either`. Верхний `catch` цикла остаётся единственным общим перехватом. Проверка: `grep -rnE "orThrow|either \{|Raise<|import arrow" server/src` пуст.
- [ ] 4.7 Удалить `UnhandledAppError` и ветку для него в `StatusPages`. Проверка: `./gradlew build`, тест «прочая `AppError` → 500 `INTERNAL_ERROR`».

## 5. `shared`: умные конструкторы

- [ ] 5.1 Умные конструкторы (`PositiveInt`, `NonBlankName`, `Validity`, `ClientNoteText`, `CustomFieldKey`, `CustomFieldValues`, `Currency`, `WidgetHorizon`, `ReportPeriods` и остальные с `Raise`) бросают `DomainError`, сериализаторы ловят его и бросают `SerializationException` (решение 7). Все места, где конструктор вызывается как проверка (`either { X.from(...) }`, `getOrNull()!!` в `DbGroupSchedule`, `getOrElse { error(it) }` в виджетах), в той же таске переходят на прямой вызов. Проверка: `grep -rnE "either \{|import arrow" shared/src` пуст; тесты `shared` и сервера зелёные; тест десериализации некорректного значения даёт `SerializationException`.

## 6. Mobile

- [ ] 6.1 `ApiError` становится sealed class поверх `RuntimeException`, `ClientApi` возвращает `T` и бросает `ApiError`, ловит исключения Ktor → `Unavailable`, `CancellationException` пробрасывает. `Loader` ловит только `ApiError` → `LoadState.Failed`. Экраны переходят с `fold`/`onLeft` на `catch (e: ApiError)` (решение 9). `ClientApiTest` переписывается на `assertFailsWith<ApiError.Business>`. Проверка: `./gradlew -Pathletica.mobile=true ktlintFormat` и `./gradlew -Pathletica.mobile=true :mobile:check :mobile:androidApp:assembleDebug`, `grep -rl "import arrow" mobile/src` пуст.

## 7. Удаление Arrow и документация

- [ ] 7.1 Удалить `arrow`, `arrow-core`, `arrow-fx-coroutines` из `gradle/libs.versions.toml` и `build.gradle.kts` модулей `server`, `shared`, `mobile`. Проверка: `./gradlew build` и мобильная сборка из 6.1 проходят, `grep -rn "arrow" --include='*.kts' --include='*.toml' .` пуст.
- [ ] 7.2 CLAUDE.md: раздел «Arrow Either for Error Handling» заменить разделом про исключения (иерархия, `StatusPages`, `ensure`, правило `catch` из решения 6, тесты на `assertFailsWith`). Поправить разделы «Smart Constructor», «Нарушения ограничений БД» (`orThrow`), «Test Patterns», «Known Constraints» п. 3, интерфейс `XxxView` в «Чтение: слой read/». Обновить `docs/QUICK_REFERENCE.md`, `docs/ARCHITECTURE_CORE.md` и KDoc, где упоминаются `Raise`/`either`/`orThrow`. Проверка: `grep -rnE "Raise|either \{|orThrow|UnhandledAppError|arrow" CLAUDE.md docs server/src shared/src mobile/src` не находит устаревших упоминаний.

## 8. Интеграционная проверка

- [ ] 8.1 Полный прогон: `./gradlew build`, `./gradlew ktlintFormat` без изменений, мобильные проверки из 6.1, `cd web && npm run contracts` с пустым `git diff web/src/api/generated/`, `mise run e2e` (миграция затрагивает аутентификацию). Проверка: всё зелёное, diff контрактов пуст.

## Workflow follow-up

- Архивировать change после ревью и мержа.
- Обновить память проекта (`project_stack.md`: Arrow больше не используется).
