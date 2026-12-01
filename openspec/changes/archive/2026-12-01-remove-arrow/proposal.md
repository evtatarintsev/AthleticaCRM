# Proposal

## Why

Ошибки в проекте передаются через Arrow `Raise`, но обработки ошибок от этого почти нет: в 1077 из ~1090 сигнатур стоит `Raise<AppError>`, то есть аналог `throws Exception`. Ошибку по-настоящему разбирают примерно в десяти местах. Остальное — проброс до маршрута, где один общий обработчик отвечает 400 или 500. При этом исключения из кода никуда не делись (`orThrow`, `UnhandledAppError`, ~116 `try`/`catch` в инфраструктуре). Получилось два параллельных механизма и шум в каждой сигнатуре, а выигрыша по сравнению с обычными исключениями нет. Прода пока нет, так что сейчас миграцию сделать дешевле всего.

## What Changes

- `AppError` и `DomainError` (`shared`) становятся исключениями (`open class` поверх `RuntimeException`). Отдельного `AppException` нет.
- `StatusPages` отвечает напрямую: `DomainError` — HTTP 400 с `code`/`message`, сессионные ошибки — 401, прочие `AppError` и любые исключения — 500. Формат ответа не меняется.
- `raise(X)` заменяется на `throw X`, `Raise<…>` уходит из сигнатур, `either { }` и `.bind()` больше не используются.
- `ensure`/`ensureNotNull` заменяются собственными функциями с теми же именами в `shared` (`core/errors`), на Kotlin contracts.
- `onViolation` сохраняется (лямбда возвращает ошибку, бросает её `QueryBuilder`). `orThrow` и `UnhandledAppError` удаляются. Ошибки-синглтоны (`EmployeeBlocked`, `SessionRevoked`) становятся классами.
- Ошибки строк импорта перестают подниматься через `Raise<Pair<…>>` и возвращаются значением.
- Мобильное приложение: `ApiError` становится исключением, `ClientApi` возвращает значения, `Loader` ловит `ApiError` и переводит его в состояние ошибки.
- `parZip` из `arrow-fx-coroutines` заменяется на `coroutineScope { async }`.
- Зависимости `arrow-core` и `arrow-fx-coroutines` удаляются из `server`, `shared` и `mobile`.
- CLAUDE.md и `docs/QUICK_REFERENCE.md` переписываются: раздел «Arrow Either for Error Handling» заменяется правилами работы с исключениями.

Внешнее поведение (HTTP-ответы, контракты API, поведение экранов) не меняется. Для разработчиков это **BREAKING**: меняется соглашение об ошибках во всём серверном и мобильном коде.

## Capabilities

### New Capabilities

Нет.

### Modified Capabilities

Нет. Изменение внутреннее: требования ни одной спецификации не меняются, HTTP-контракт ошибок сохраняется байт в байт. Поэтому в `.openspec.yaml` стоит `skip_specs: true`.

## Impact

- **server**: ~400 файлов `main` (`domain`, `read`, `usecases`, `routes`, `storage`, `infra`, `assistant`, `admin`), 129 тестовых файлов (395 `assertIs<Either…>`), `Application.kt` (`StatusPages`), `RouteWithContext.kt`, `storage/Database.kt`.
- **shared**: `core/errors/AppError.kt` и ~16 умных конструкторов с сериализаторами.
- **mobile**: `api/ClientApi.kt`, `ui/Loaded.kt`, `ClientApiTest`, экраны, которые вызывают `ClientApi` напрямую.
- **Сборка**: `gradle/libs.versions.toml`, `build.gradle.kts` модулей `server`, `shared`, `mobile`.
- **Документация**: CLAUDE.md, `docs/QUICK_REFERENCE.md`, KDoc, где упоминаются `Raise` и `either`.
- `web/`, `cabinet/`, `e2e/` и сгенерированные контракты не меняются: `npm run contracts` должен дать пустой diff.
