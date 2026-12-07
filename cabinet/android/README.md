# Android-кабинет клиента (прототип)

Нативное Android-приложение кабинета клиента: те же разделы и переходы, что у веб-кабинета
(`cabinet/web`), вход по номеру звонком или кодом в Telegram, сеанс на устройстве. Поведение описано в
спеках `client-app-*` и `client-cabinet-android` (`openspec/specs/`). Статус — прототип: сборка и
установка только локально, CI приложение не собирает.

## Требования

- JDK 17+ (Gradle wrapper скачает остальное).
- Android SDK: `ANDROID_HOME` или `sdk.dir` в `local.properties` (файл не коммитится). SDK через mise
  не ставится — проще всего поставить Android Studio. Недостающую платформу (`compileSdk 37.1`) Gradle
  докачает сам при принятых лицензиях.
- Эмулятор (AVD) или устройство с отладкой по USB, Android 8.0+ (`minSdk 26`).

## Адрес API

`BuildConfig.API_URL`: любая сборка ходит в прод `https://clients.athletictools.ru/api/` — новый
функционал удобнее разрабатывать в веб-кабинете. Локальные серверы — gradle-свойство с адресом
dev-nginx (`mise run compose`, `mise run server` и `mise run server-rs`): его порт 8090 без TLS делит
API кабинета между Kotlin и Rust, как `clients.athletica.crm` (`dev/nginx/dev.conf`); из эмулятора
компьютер виден как `10.0.2.2`:

```bash
./gradlew installDebug -Pathletica.cabinet.apiUrl=http://10.0.2.2:8090/api/
```

С устройства по USB dev-nginx доступен через `adb reverse tcp:8090 tcp:8090` и адрес
`http://localhost:8090/api/`. Cleartext-HTTP разрешён только debug-сборке и только к `10.0.2.2` и
`localhost` (`src/debug/res/xml/network_security_config.xml`).

## Команды

```bash
mise run server            # сервер; коды входа и номер для звонка пишутся в лог
mise run cabinet-android   # = ./gradlew installDebug в cabinet/android/
./gradlew build            # в cabinet/android/: сборка, JVM-тесты, lint, ktlint
./gradlew ktlintFormat
mise run generate:android  # перегенерировать клиент API из спеки
```

## Устройство кода

| Путь | Что это |
|---|---|
| `api/generated/` | Модели и `CabinetApi` из спеки (`typespec-kotlin-client-emitter`), не редактируются, исключены из ktlint |
| `session/` | Сеанс: токены в DataStore, зашифрованы AES/GCM ключом Android Keystore; выбранный профиль |
| `network/CabinetClient.kt` | Ktor client: базовый адрес, `User-Agent` с `Android` (сервер подписывает сеанс системой), `Accept-Language`, `Auth.bearer` с одним `mobileRefresh` |
| `ui/` | Тема `client-app-style`, `Loaded<T>` + `LoadedViewModel`, общие элементы, порты `money.ts`, `ago.ts`, `Markdown.tsx` |
| `signin/`, `cabinet/`, разделы | Экраны; переходы внутри профиля — Navigation Compose |

Строки — `res/values/strings.xml` (русский, по умолчанию) и `values-en`, ключи как в
`cabinet/web/src/i18n/ru.ts` (точки → подчёркивания). Шрифт Manrope веба не подключён — системный.

Тесты — только JVM-юнит-тесты (`src/test`): хранилище сеанса на подменённом шифраторе, клиент на
`MockEngine` (401 → refresh → повтор, отказ в продлении, выход и вход), разбор фикстур ответов сервера,
ViewModel входа и порты утилит веба. Keystore, экраны и системный выбор файлов проверяются вручную на
эмуляторе.
