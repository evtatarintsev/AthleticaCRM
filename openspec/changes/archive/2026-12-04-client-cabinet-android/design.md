## Context

- Веб-кабинет `cabinet/web` (≈2,8 тыс. строк TSX) — эталон поведения: вход (`signIn/SignIn.tsx`:
  телефон → звонок или код в Telegram → условия), профили и разделы (`profiles/Cabinet.tsx`:
  `home | schedule | payments | chat | more` плюс вложенные `visits | devices | policy | switcher`).
- Клиентское API описано в `typespec/main.tsp`, namespace `Cabinet` (интерфейсы `ClientApp` и
  `ClientAppAuth`, около 25 операций). Сервер уже принимает `Authorization: Bearer` и отдаёт токены
  в теле `/client-app/auth/mobile/login` и `/mobile/refresh`.
- Kotlin-модели сервера (эмиттер `ktor`) напрямую не переиспользуются: через `bindings/kotlin.tsp`
  они ссылаются на `org.athletica.crm.core.*` (`Money`, id, доменные enum).
- Сервер выводит подпись сеанса из `User-Agent` (`read/auth/UserAgentInfo.kt`): строка с `Android`
  даёт ОС «Android» и платформу `ANDROID` без изменений сервера.
- Раньше был KMP-модуль `mobile/` (удалён 2026-12-02 в пользу нативных приложений по платформам);
  из него берутся только проверенные параметры: minSdk 26, `BuildConfig`-адрес API.

## Goals / Non-Goals

**Goals:**
- Клиент API Android генерируется из спеки так же строго, как zod-контракты веба: ручных моделей нет.
- Приложение повторяет экраны и переходы веб-кабинета; общие требования берутся из `client-app-*`.
- Минимум зависимостей и слоёв: прототип, который потом дорастёт, а не каркас «на вырост».

**Non-Goals:**
- Общий код с вебом или будущим iOS (кроме спеки).
- Офлайн-кэш данных, фоновая синхронизация, push.
- Тесты экранов (Compose UI-тесты) и эмуляторные тесты — только JVM-юнит-тесты.

## Decisions

### 1. Отдельный эмиттер `kotlin-client`, а не режим ktor-эмиттера
Новый пакет `typespec/emitters/kotlin-client` (npm workspace, свои golden-тесты
`test/cases/*/main.tsp → expected/`). Опция `namespaces: [Cabinet]` и `package`, вывод — в
`cabinet/android/app/src/main/kotlin/org/athletica/cabinet/api/generated/`.

Что генерируется:
- модели: `@Serializable data class` для model, `@Serializable enum class` для enum,
  `@JvmInline @Serializable value class XxxId(val value: String)` для scalar-id
  (UUID как строка: клиенту не нужен разбор), `LocalDate`/`LocalTime`/`Instant` из kotlinx-datetime,
  `Money(minorUnits: Long, currency: Currency)` — та же форма, что в JSON;
- в файл попадают только типы, достижимые из операций namespace (правило zod-эмиттера);
- `interface CabinetApi` с `suspend`-методом на операцию и реализация `KtorCabinetApi(HttpClient)`:
  query — параметры, тело — `setBody`, multipart (`medicalCertificateUpload`) — `submitFormWithBinaryData`;
  `void`-ответ — `Unit`; результат — `ApiResult<T>` (успех | `ApiError(code, message)` из
  `ErrorResponse` | 401 | сеть) — ошибки как значения, как `ApiResult` в вебе;
- пути операций печатаются относительными, без ведущего `/` (`client-app/home`): иначе Ktor
  отбросит путь `/api/` из базового URL `DefaultRequest`;
- генерируются все операции `Cabinet`, включая cookie-операции веба `login` и `refresh`;
  приложение их не вызывает, входит и продлевает сеанс через `mobileLogin` / `mobileRefresh`;
- стиль вывода задаёт эмиттер: каталог `api/generated/` исключён из ktlint, как на сервере.

Альтернативы: режим «клиент» в ktor-эмиттере смешал бы серверные привязки к `core` и клиентские
типы в одном коде; ручные модели противоречат правилу «схемы не пишутся руками». Логику обхода
типов можно скопировать из ktor/zod-эмиттеров — общий пакет эмиттеров не заводится, как и в вебе
(`cabinet/web` скопирован из `crm/web`).

### 2. Сеть: Ktor client + OkHttp-движок
Ktor client уже знаком команде и делит kotlinx.serialization с сервером. Плагины: `ContentNegotiation`
(json, `ignoreUnknownKeys = true` — сервер может добавить поле раньше, чем обновится прототип),
`DefaultRequest` (базовый URL), `UserAgent` (`Athletica/<версия> (Android <release>; <модель>)` —
сервер распознаёт ОС), `Auth.bearer`: `loadTokens` из хранилища, `refreshTokens` — один вызов
`mobileRefresh`, помеченный `markAsRefreshTokenRequest()` (иначе 401 на нём снова запустит refresh);
неудача → очистка токенов и экран входа. Сервер отвечает на отозванный сеанс 401 без
`WWW-Authenticate` (StatusPages), поэтому refresh не должен зависеть от этого заголовка.
`Auth.bearer` кэширует токены в памяти: выход, удаление аккаунта и неудачный refresh вызывают
`clearToken()` у провайдера вместе с очисткой хранилища, иначе следующий вход пойдёт со старыми токенами. Retrofit не берём: эмиттеру пришлось бы
печатать аннотации, а движка Ktor уже достаточно.

Адрес API — `BuildConfig.API_URL`: debug по умолчанию `http://10.0.2.2:8080/api/` (локальный Ktor
с эмулятора), переопределяется gradle-свойством `athletica.cabinet.apiUrl`. Для cleartext на
`10.0.2.2` — `network_security_config` только в debug.

### 3. Сеанс: DataStore + Android Keystore
Пара токенов хранится в Preferences DataStore, значение зашифровано AES/GCM ключом из Android
Keystore (`KeyGenParameterSpec`, без экспорта). `EncryptedSharedPreferences` (security-crypto)
не используется — библиотека устарела. Выход и удаление аккаунта стирают запись; запись также
стирается при неудачном refresh. Шифрование — небольшая обёртка с юнит-тестом на JVM через
подменяемый шифратор; сам Keystore проверяется вручную на устройстве.

### 4. UI: Compose, один Activity, состояние на экран
- `MainActivity` → `CabinetApp()`: `SignedOut` (поток входа) или `SignedIn` (разделы).
- Разделы — нижнее меню из пяти пунктов (`client-app-style`: «Парящее нижнее меню»), вложенные
  экраны — Navigation Compose. Выбранный клиент и организация — в состоянии `SignedIn` и в
  DataStore (как `selectedProfile.ts` в вебе).
- Загрузка данных — `ViewModel` + `StateFlow<Loaded<T>>` (`Loading | Failed(message) | Ready(value)`),
  повторяя `useLoaded` веба. DI-фреймворка нет: зависимости собираются в `CabinetApplication`
  и передаются в фабрики `ViewModel`.
- Стиль — Material 3 с цветами и формами из `client-app-style` (палитра берётся из `styles.css`
  веба), без отдельной дизайн-системы.
- Справка — `ActivityResultContracts.GetContent` с MIME `image/*` и `application/pdf`
  (как `accept` в вебе), поток файла передаётся в multipart без копирования в память целиком.
- Вход звонком: номер — `Intent.ACTION_DIAL` (`tel:`), опрос `mobileLogin` раз в 2,5 с, пока экран
  ожидания открыт (корутина в `viewModelScope`, отменяется при уходе с шага).
- Текст политики — Markdown, отображается как текст (свой минимальный разбор, как `ui/Markdown.tsx`;
  HTML не исполняется — `WebView` не используется).

### 5. Строки и форматирование
Строки — `res/values/strings.xml` (ru, по умолчанию) и `values-en`, ключи как в
`cabinet/web/src/i18n/ru.ts` (точки → подчёркивания). Язык API-запроса — `Accept-Language` из
локали устройства. Деньги — `Money.formatted` с неразрывным разделителем разрядов (порт
`ui/money.ts`), «N минут назад» — порт `ui/ago.ts`, календарь посещений — порт `visits/calendar.ts`;
у каждого порта юнит-тесты, повторяющие тесты веба.

### 6. Проект и инструменты
`cabinet/android/` — самостоятельный Gradle-проект (как `server/`): wrapper, version catalog,
модуль `app`. AGP, Kotlin и Compose — текущие стабильные версии; `compileSdk`/`targetSdk` — последний
стабильный, `minSdk = 26` (Android 8.0, 2017 г.: ≈95% активных устройств, `java.time` и Keystore
AES/GCM без обходных путей). `applicationId = org.athletica.cabinet`. ktlint — тем же плагином,
что у сервера. Проверка: `./gradlew build ktlintCheck` в `cabinet/android/`.
`mise run cabinet-android` — `./gradlew installDebug` (нужны Android SDK и устройство/эмулятор;
SDK не ставится через mise). `mise run generate` дополнительно запускает `generate:android`.

## Risks / Trade-offs

- [Эмиттер покрывает только конструкции, которые встречаются в `Cabinet`] → golden-кейсы на каждую
  из них (model, enum, scalar-id, дефолты полей, nullable, multipart, void, NoAuth); неподдержанная
  конструкция — ошибка эмиттера, а не молчаливый пропуск.
- [CI не проверяет актуальность Kotlin-контракта и сборку приложения] → прототип; `mise run generate`
  перегенерирует Android вместе с остальными целями, так что расхождение видно в диффе PR. CI-job —
  отдельным изменением перед публикацией.
- [Отклонение UI от веба со временем] → поведение задают общие спеки `client-app-*`; при изменении
  веба автор изменения отмечает в tasks, нужна ли правка Android.
- [Токены в DataStore пропадут при переустановке или сбросе Keystore] → это ожидаемо: приложение
  просто покажет вход; расшифровка, которая не удалась, считается отсутствием сеанса.
- [Debug-сборка с cleartext к `10.0.2.2`] → разрешение только в debug-манифесте; release-сборка не
  планируется в этом изменении.
