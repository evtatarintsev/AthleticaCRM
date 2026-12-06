## Context

- Эталон поведения — веб-кабинет `cabinet/web` и Android-прототип `cabinet/android`
  (изменение `client-cabinet-android`): экраны, переходы, поток входа и раскладка уже отлажены,
  iOS повторяет их, а не придумывает заново.
- Клиентское API — namespace `Cabinet` в `typespec/main.tsp` (~25 операций). Эмиттер
  `typespec/emitters/kotlin-client` (574 строки TS) уже умеет обходить только достижимые из
  `Cabinet` типы, печатать scalar-id, `Money`, даты, multipart и `void`; его golden-кейсы
  (`test/cases/model`, `test/cases/operations`) покрывают каждую конструкцию спеки.
- Сервер ничего не требует: `read/auth/UserAgentInfo.kt` по `iPhone`/`iPad` в `User-Agent` даёт
  систему «iOS» и `DevicePlatform.IOS`; токены отдаются в теле `/client-app/auth/mobile/login` и
  `/mobile/refresh`, запросы принимаются с `Authorization: Bearer`.
- `kotlin.time.Instant` печатает доли секунды, только когда они ненулевые; в Swift
  `JSONDecoder.DateDecodingStrategy.iso8601` доли секунды не принимает.
- В Foundation нет типов «дата без времени» и «время без даты»; Android берёт их из kotlinx-datetime.
- На машине разработчика — Xcode 27 (в составе `xcrun swift-format`); XcodeGen и Tuist не стоят.

## Goals / Non-Goals

**Goals:**
- Контракт API для iOS генерируется из спеки так же строго, как для веба и Android: ручных моделей нет,
  форма результата (`ApiResult` с теми же вариантами ошибки) одинакова во всех трёх клиентах.
- Ноль сторонних зависимостей: Foundation, SwiftUI, PhotosUI, Security.
- Проект собирается и тестируется из командной строки (`xcodebuild`), Xcode нужен только как SDK.

**Non-Goals:**
- Общий код с Android (KMP) или вебом — кроме спеки.
- iPad-раскладка, горизонтальная ориентация, виджеты, Sign in with Apple.
- UI-тесты (XCUITest) — только юнит-тесты логики, как у Android.
- Подпись для устройства и распространение: на iPhone разработчик ставит сборку сам, своей командой.

## Decisions

### 1. Эмиттер `swift-client` — копия обхода `kotlin-client`, своя печать
Новый пакет `typespec/emitters/swift-client` (npm workspace, golden-тесты
`test/cases/*/main.tsp → expected/`, тест неподдержанных конструкций). Опции: `namespaces: [Cabinet]`,
`output-dir: cabinet/ios/Cabinet/API/Generated`, `path-prefix: "/api/"`. Обход типов и операций
копируется из `kotlin-client`; общий пакет эмиттеров не заводится (так же решено для Android).

Что генерируется (три файла: `Models.swift`, `CabinetApi.swift`, опорный `ApiSupport.swift`):
- model → `struct: Codable, Hashable, Sendable`; enum → `enum: String, Codable, Sendable`;
  scalar-id → `struct XxxId: Codable, Hashable, Sendable { let value: String }` с однозначным
  кодированием (single value container) — UUID как строка, разбор клиенту не нужен;
- `Money(minorUnits: Int64, currency: Currency)` — та же форма, что в JSON; `int64` → `Int64`;
- `plainDate` → `LocalDate { year, month, day }`, `plainTime` → `LocalTime { hour, minute, second }`:
  `Codable` из строки `YYYY-MM-DD` / `HH:mm[:ss]`, `Comparable`, перевод в `DateComponents`; определены
  в `ApiSupport.swift`. Альтернатива `String` отвергнута: календарь посещений и неделя расписания
  считают даты, разбор строк расползся бы по экранам;
- `utcDateTime`/`offsetDateTime` → `Date`; `ApiSupport.swift` даёт `JSONDecoder` со стратегией
  `.custom`: ISO 8601 сначала с долями секунды, затем без (`ISO8601FormatStyle`), и `JSONEncoder`
  со стратегией `.iso8601` — иначе `Date` в теле запроса ушёл бы числом (`deferredToDate`);
- nullable → опционал, дефолт поля → значение по умолчанию в `init` и `decodeIfPresent`;
  неизвестные поля JSON игнорируются (поведение `Codable` по умолчанию);
- `protocol CabinetApi: Sendable` с `async`-методом на операцию и `struct URLSessionCabinetApi`;
  query — `URLQueryItem`, тело — JSON, multipart (`medicalCertificateUpload`) — тело из
  `UploadFile(fileName, contentType, data)`, собранное в `Data` и положенное в `httpBody`: справка —
  фото или PDF в несколько мегабайт, а готовое тело транспорт может отправить повторно после
  refresh (поток `httpBodyStream` повторно не прочитать); `void` → `Void`;
- результат — `ApiResult<T>` = `success(T) | failure(ApiError)`, `ApiError` —
  `business(status, code, message) | unauthenticated | unavailable | contract(endpoint, details)`,
  как в `kotlin-client`;
- пути относительные, без ведущего `/` (`client-app/home`), складываются с базовым URL `…/api/`;
- генерируются все операции `Cabinet`, включая cookie-`login`/`refresh` веба; приложение вызывает
  только `mobileLogin`/`mobileRefresh`;
- стиль вывода задаёт эмиттер; `Generated/` исключён из `swift-format lint`.

Сетевой вызов `URLSessionCabinetApi` делает не сам, а через переданный транспорт — протокол
`ApiTransport.send(_ request: URLRequest, authorized: Bool) async throws -> (Data, HTTPURLResponse)`
(`authorized: false` у операций `NoAuth`: без токена и без refresh на 401; протокол, а не замыкание, —
его реализует `actor`): авторизация, refresh, `User-Agent` и язык —
забота приложения (решение 2), как у Android, где это делают плагины Ktor, а не сгенерированный код.

Альтернатива — OpenAPI + `swift-openapi-generator` (Apple): ноль своего кода, но вывод генерируется
при сборке и не коммитится (ломает правило «сгенерированное коммитится и сверяется»), форма ответов
другая (`Operations.x.Output`), три SPM-зависимости, а OpenAPI только для `Cabinet` пришлось бы
эмитить отдельно (текущий `openapi.json` — для фаззера, со всеми namespace).

### 2. Сеть: `URLSession` + `actor AuthorizedTransport`
`actor AuthorizedTransport` реализует транспорт из решения 1:
- подставляет `Authorization: Bearer`, `User-Agent`
  `Athletica/<версия> (iPhone; iOS <версия>; <модель>)` — сервер подписывает сеанс «iOS» —
  и `Accept-Language` — язык, который приложение выбрало для интерфейса
  (`Bundle.main.preferredLocalizations.first`), а не `Locale.preferredLanguages`: сервер смотрит
  только на первый тег, и при языках устройства `[de, en]` интерфейс был бы на английском,
  а ответы сервера — на русском. `CFBundleDevelopmentRegion = ru`: если ни один язык устройства
  не поддержан, интерфейс и сервер — на русском;
- на 401 запускает refresh одной задачей `Task` на всех: параллельные запросы ждут ту же задачу,
  затем повторяются один раз. Refresh — `mobileRefresh` через транспорт без авторизации
  (401 на нём не запускает refresh снова). Не зависит от `WWW-Authenticate`: сервер отвечает
  на отозванный сеанс 401 без него;
- отказ сервера в refresh (401 или бизнес-ошибка, кроме 429) очищает Keychain и токены в памяти
  и публикует «выход» — приложение показывает вход. Сбой сети и 429 сеанс не трогают: запрос
  завершается ошибкой `unavailable`/`business`, сеанс жив (как в `CabinetClient` Android) —
  иначе открытие приложения без сети после истечения access-токена выкидывало бы на вход.
Адрес API — ключ `ApiURL` в `Info.plist` из build setting `ATHLETICA_API_URL`
(`Config/Cabinet.xcconfig`), по умолчанию прод `https://clients.athletictools.ru/api/`, как у Android.
Локальный сервер — переопределение в `Config/Local.xcconfig` (в `.gitignore`); для
`http://localhost:8080/api/` на симуляторе — `NSAllowsLocalNetworking` только в Debug.

### 3. Сеанс: Keychain
Пара токенов — один `kSecClassGenericPassword` с `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`:
не попадает в резервную копию и на другое устройство, читается после первой разблокировки.
Своё шифрование не нужно (в отличие от DataStore + Keystore на Android). Хранилище — протокол
`SessionStore` с реализациями `KeychainSessionStore` и `InMemorySessionStore` для тестов; ошибка чтения
или нераспознаваемые данные — «нет сеанса». Keychain переживает удаление приложения, поэтому при
первом запуске (нет флага в `UserDefaults`) запись стирается — иначе переустановка «вспомнит» вход.

### 4. UI: SwiftUI, `@Observable`, iOS 17
- `CabinetApp` → `RootView`: `signedOut` (поток входа) или `signedIn` (разделы).
- Разделы — `TabView` из пяти вкладок; вложенные экраны — `NavigationStack` в каждой вкладке
  («Назад» и смахивание — системные). Выбранный клиент и организация — в состоянии `signedIn` и
  в `UserDefaults` (как `selectedProfile.ts` в вебе).
- Загрузка данных — `@Observable` модель экрана с `Loaded<T>` (`loading | failed(message) | ready(T)`),
  загрузка в `.task {}` (отменяется сама при уходе с экрана). DI-фреймворка нет: зависимости
  собираются в `CabinetApp` и передаются в `Environment`.
- Стиль — цвета и формы из `client-app-style` (палитра из `cabinet/web/src/styles.css`) в
  `Theme.swift`; системные компоненты, без своей дизайн-системы. Нижнее меню — системный `TabView`
  (на iOS 26+ он сам «парящий»), без собственной реализации.
- Вход звонком: номер — `openURL(URL("tel:+<цифры>"))` (`callPhone` сервер отдаёт цифрами), подсказка
  «Позвоните с номера …» — номер из цифр ввода, как в вебе и Android (`cabinet-phone-sign-in-fixes`); опрос `mobileLogin` раз в 2,5 с в `.task(id: step)`:
  смена шага или уход с экрана отменяет задачу.
- Справка: кнопка открывает меню «Фото» / «Файл». «Фото» — `PhotosPicker` (`.images`), файл
  экспортируется как JPEG; «Файл» — `.fileImporter` с `[.image, .pdf]`, доступ через
  security-scoped URL. На iOS галерея и «Файлы» — разные пикеры, одного «системного выбора» нет.
- Политика — Markdown своим минимальным разбором в `AttributedString`/`Text` (порт `ui/Markdown.tsx`),
  без `WKWebView` и без HTML.

### 5. Строки и форматирование
Строки — String Catalog `Localizable.xcstrings`, исходный язык ru, перевод en; ключи как в
`cabinet/web/src/i18n/ru.ts`. Деньги — `Money.formatted` (порт `ui/money.ts` с неразрывным
разделителем разрядов), «N минут назад» — порт `ui/ago.ts`, календарь посещений — порт
`visits/calendar.ts`; у каждого порта тесты, повторяющие тесты веба.

### 6. Проект и инструменты
- `cabinet/ios/Cabinet.xcodeproj` с синхронизированными папками (`PBXFileSystemSynchronizedRootGroup`,
  Xcode 16+): новые файлы не меняют `project.pbxproj`. Таргеты `Cabinet` (app) и `CabinetTests`
  (Swift Testing). Bundle id `org.athletica.cabinet`, deployment target iOS 17.0, Swift 6 с
  strict concurrency.
- Генераторы проекта (XcodeGen, Tuist) не берём: лишний инструмент ради прототипа. SwiftPM-пакет
  с тонким app-таргетом не берём: две сущности вместо одной, а тесты всё равно идут через симулятор.
- Стиль — `xcrun swift-format` из Xcode с `.swift-format` в `cabinet/ios/`; проверка
  `swift-format lint --strict -r Cabinet CabinetTests`, исключая `Cabinet/API/Generated`.
- `mise run cabinet-ios`: `xcodebuild build` под симулятор, `simctl boot/install/launch` на
  симуляторе, имя которого задаётся переменной (по умолчанию — первый доступный iPhone).
  Проверка: `xcodebuild test -scheme Cabinet -destination 'platform=iOS Simulator,…'` + lint.
- Первая задача — проба: пустой проект с синхронизированной папкой собирается и тестируется
  `xcodebuild` без открытия Xcode, а новый файл в папке подхватывается без правки pbxproj.
  Если нет — фолбэк XcodeGen (меняет только задачу 3.1 и `mise.toml`).

## Risks / Trade-offs

- [Эмиттер покрывает только конструкции, которые есть в `Cabinet`] → golden-кейсы на каждую
  (model, enum, scalar-id, Money, LocalDate/LocalTime, Date, nullable, дефолты, query, тело,
  multipart, void, NoAuth, путь); неподдержанная конструкция — ошибка эмиттера.
- [Два мобильных эмиттера расходятся по поведению] → одинаковые golden-входы (`test/cases/*/main.tsp`
  копируются из `kotlin-client`), разные только `expected/`.
- [CI не проверяет Swift-контракт и сборку; CI на Linux Xcode не запустит] → прототип;
  `mise run generate` обновляет iOS вместе с остальными, расхождение видно в диффе PR. macOS-runner —
  отдельным изменением перед публикацией.
- [Сборка на iPhone требует подписи; бесплатная команда — сборка живёт 7 дней] → для прототипа
  достаточно; распространение (TestFlight) вне изменения.
- [Вход звонком не проверить на симуляторе: `tel:` там не открывается] → сценарий звонка проверяется
  на реальном iPhone; на симуляторе — вход кодом в Telegram и логика опроса юнит-тестом.
- [Деплой-таргет iOS 17, а симуляторы в Xcode 27 — iOS 27] → поведение на iOS 17 проверяется только
  компиляцией (`@available` не нужен: API iOS 17+); ручной прогон — на доступной версии.
- [Отклонение от веба и Android со временем] → поведение задают общие спеки `client-app-*`; при
  изменении веба автор отмечает в tasks, нужна ли правка мобильных приложений.
