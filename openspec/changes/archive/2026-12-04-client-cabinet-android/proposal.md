## Why

Клиенты организаций пользуются кабинетом только в браузере (`cabinet/web`), хотя спеки
`client-app-access`, `client-app-overview` и `client-app-style` с самого начала написаны для веба
и мобильных приложений, а сервер уже умеет мобильный вход (`/client-app/auth/mobile/login`,
`/mobile/refresh`, `Authorization: Bearer`). После удаления KMP-модуля `mobile/` нативного
приложения нет. Нужен прототип Android-приложения, повторяющий поведение веб-кабинета, чтобы
проверить мобильный сценарий на реальных устройствах до iOS и публикации.

## What Changes

- Новый эмиттер спеки `typespec/emitters/kotlin-client`: по операциям namespace `Cabinet`
  генерирует Kotlin-модели (`@Serializable`, свои простые типы id и `Money`, kotlinx-datetime)
  и интерфейс клиента API на Ktor client. Golden-тесты, как у остальных эмиттеров; вывод
  коммитится в `cabinet/android/` и перегенерируется `mise run generate`.
- Новый самостоятельный Gradle-проект `cabinet/android/`: Kotlin + Jetpack Compose, один Activity.
- Вход по номеру как в вебе: звонок (номер открывает набор `tel:`, опрос раз в 2,5 с), код в Telegram,
  принятие условий, политика до входа. Токены — в теле ответа `mobile/*`, хранятся зашифрованными
  на устройстве; при 401 один refresh, затем экран входа.
- Те же разделы и экраны, что в вебе: выбор клиента и организации, приглашения, главная, расписание
  с «Не придём», посещения, «Абонемент и оплата» (баланс, абонементы, история — без кнопок оплаты),
  справка на главной с загрузкой файла через системный пикер, «Ещё», «Устройства и вход», политика.
- «Чат» — только интерфейс-заглушка, как в вебе: пример переписки, поле ввода выключено.
- Строки ru/en через ресурсы Android.
- Сборка и установка только локально (`mise run cabinet-android`), без CI; статус — прототип.
- **Не входит**: push-уведомления, настоящий чат (`client-app-chat`), оплата, публикация в
  магазины приложений, CI-job, iOS, изменения сервера.

## Capabilities

### New Capabilities
- `client-cabinet-android`: Android-приложение кабинета клиента — сеанс на устройстве, вход
  звонком с устройства, загрузка справки, заглушка чата, раскладка под экран телефона и контракт
  API, генерируемый из спеки. Общее поведение остаётся в `client-app-*`.

### Modified Capabilities

## Impact

- `typespec/`: новый пакет `emitters/kotlin-client` (npm workspace), опции в `tspconfig.yaml`,
  задача генерации в `typespec/package.json` и `mise.toml` (`generate:android`, входит в `generate`),
  документация в `typespec/README.md`.
- `cabinet/android/`: новый проект (Gradle wrapper, `app/`), сгенерированный код в
  `app/src/main/kotlin/org/athletica/cabinet/api/generated/`, `README.md`.
- `mise.toml`: задача `cabinet-android` (сборка и установка debug-APK); Android SDK — внешняя
  зависимость разработчика.
- `CLAUDE.md`: модуль `cabinet/android` в структуре и обязательные проверки при его изменении.
- Сервер, спека API и веб-кабинет не меняются.
