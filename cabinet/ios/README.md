# iOS-кабинет клиента (прототип)

Нативное iOS-приложение кабинета клиента: те же разделы и переходы, что у веб-кабинета (`cabinet/web`)
и Android-прототипа (`cabinet/android`), вход по номеру звонком или кодом в Telegram, сеанс в Keychain.
Поведение описано в спеках `client-app-*` и `client-cabinet-ios` (`openspec/`). Статус — прототип:
сборка и запуск только локально, CI приложение не собирает.

## Требования

- macOS и Xcode 16+ (проект с синхронизированными папками; проверено на Xcode 27). Открывать Xcode не
  обязательно: сборка, тесты и запуск — из командной строки.
- Симулятор iPhone из состава Xcode. Сторонних зависимостей и генераторов проекта нет.

## Адрес API

Ключ `ApiURL` в `Info.plist` берётся из build setting `ATHLETICA_API_URL` (`Config/Cabinet.xcconfig`):
по умолчанию прод `https://clients.athletictools.ru/api/`, как у Android. Локальные серверы — файл
`Config/Local.xcconfig` (не коммитится) с адресом dev-nginx (`mise run compose`, `mise run server` и
`mise run server-rs`): его порт 8090 без TLS делит API кабинета между Kotlin и Rust, как
`clients.athletica.crm` (`dev/nginx/dev.conf`):

```
ATHLETICA_API_URL = http:/$()/localhost:8090/api/
```

`$()` не даёт `//` стать комментарием xcconfig. Симулятор видит `localhost` машины разработчика;
HTTP к локальной сети (`NSAllowsLocalNetworking`) разрешён только Debug-сборке (`Config/Info-Debug.plist`).

## Команды

```bash
mise run cabinet-ios       # из корня: сборка и запуск на первом доступном iPhone-симуляторе
CABINET_IOS_SIMULATOR="iPhone 17" mise run cabinet-ios
mise run generate:ios      # перегенерировать клиент API из спеки
```

Проверки перед коммитом (в `cabinet/ios/`):

```bash
xcodebuild test -project Cabinet.xcodeproj -scheme Cabinet -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath build
xcrun swift-format lint --strict -r Cabinet CabinetTests
```

`Cabinet/API/Generated/` swift-format пропускает (`// swift-format-ignore-file` в заголовке файлов):
стиль вывода задаёт эмиттер. Отформатировать свой код — `xcrun swift-format format -i -r Cabinet CabinetTests`.

## Установка на свой iPhone

Подпись не настроена: в Xcode откройте `Cabinet.xcodeproj`, в Signing & Capabilities таргета `Cabinet`
выберите свою команду (Personal Team подходит — сборка живёт 7 дней) и запустите на подключённом
iPhone. Вход звонком проверяется только на устройстве: симулятор не открывает `tel:`.

## Устройство кода

| Путь | Что это |
|---|---|
| `Cabinet.xcodeproj` | Таргеты `Cabinet` (iOS 17, Swift 6) и `CabinetTests` (Swift Testing); папки синхронизированы — новый файл не меняет `project.pbxproj` |
| `Config/` | `Cabinet.xcconfig` (адрес API), `Info.plist` и `Info-Debug.plist` (ключи поверх сгенерированных) |
| `Cabinet/API/Generated/` | Модели, `CabinetApi` и `ApiSupport.swift` из спеки (`typespec-swift-client-emitter`), не редактируются |
