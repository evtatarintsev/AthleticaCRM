## 1. Проба сборки

- [x] 1.1 Пустой `cabinet/ios/Cabinet.xcodeproj` с синхронизированной папкой `Cabinet/` и таргетом `CabinetTests` (Swift Testing): `xcodebuild build` и `xcodebuild test` на симуляторе проходят без открытия Xcode, новый `.swift`-файл в папке подхватывается без правки `project.pbxproj`; если нет — записать в design.md переход на XcodeGen и поправить задачу 3.1

## 2. Эмиттер `swift-client`

- [x] 2.1 Пакет `typespec/emitters/swift-client` (npm workspace, `tsconfig`, `golden.test.ts` и `unsupported.test.ts` по образцу `emitters/kotlin-client`, golden-входы `test/cases/*/main.tsp` скопированы оттуда); опции `namespaces`, `output-dir`, `path-prefix` в `tspconfig.yaml`; `npm run build` проходит
- [x] 2.2 Модели: `Codable`-struct и `String`-enum, scalar-id → `struct XxxId` с однозначным кодированием, `Money(minorUnits: Int64, currency:)`, `LocalDate`/`LocalTime` (`Codable` из строки, `Comparable`) и `Date` с декодером ISO 8601 с долями секунды и без в `ApiSupport.swift` (плюс `JSONEncoder` с `.iso8601`), nullable и дефолты полей, только типы, достижимые из операций namespace; неподдержанная конструкция — ошибка эмиттера; `mise run typespec-test` проходит
- [x] 2.3 Клиент: `protocol CabinetApi` с `async`-методом на операцию и `URLSessionCabinetApi` поверх переданного транспорта — query, JSON-тело, multipart из `UploadFile` с данными в памяти (тело можно отправить повторно), `void` → `Void`, `ApiResult<T>` с `ApiError` (`business` | `unauthenticated` | `unavailable` | `contract`); пути относительные; golden-кейсы на query, тело, multipart, `NoAuth`, `void`, путь; `mise run typespec-test` проходит
- [x] 2.4 Скрипт `generate:ios` в `typespec/package.json`, задача `generate:ios` в `mise.toml`, включена в `generate`; раздел об эмиттере в `typespec/README.md`; `mise run generate` создаёт `cabinet/ios/Cabinet/API/Generated/` и не меняет остальные сгенерированные файлы

## 3. Каркас `cabinet/ios`

- [x] 3.1 Проект из пробы: bundle id `org.athletica.cabinet`, iOS 17.0, Swift 6 strict concurrency, `Config/Cabinet.xcconfig` с `ATHLETICA_API_URL` (прод по умолчанию) → `ApiURL` в `Info.plist`, необязательный `Config/Local.xcconfig` в `.gitignore`, `NSAllowsLocalNetworking` только в Debug; `CFBundleDevelopmentRegion = ru`; `.swift-format` с исключением `API/Generated`; сборка со сгенерированным кодом и `swift-format lint --strict` проходят
- [x] 3.2 Задача `cabinet-ios` в `mise.toml` (`xcodebuild` + `simctl boot/install/launch`, симулятор из переменной), `cabinet/ios/README.md` (Xcode, симулятор, адрес API, команды проверки, установка на свой iPhone); `mise run cabinet-ios` запускает пустой экран на симуляторе
- [x] 3.3 `CLAUDE.md`: модуль `cabinet/ios` в разделе Modules и обязательные проверки при его изменении (`xcodebuild test` и `swift-format lint` в `cabinet/ios/`)

## 4. Сеть и сеанс

- [x] 4.1 `SessionStore`: Keychain (`AfterFirstUnlockThisDeviceOnly`) и in-memory для тестов, нечитаемая запись = нет сеанса, очистка при первом запуске после установки; тесты на in-memory и на очистку при первом запуске; проверка Keychain — вручную на симуляторе (перезапуск сохраняет вход)
- [x] 4.2 `AuthorizedTransport` (actor): Bearer, `User-Agent` с `iPhone; iOS <версия>`, `Accept-Language` из `Bundle.main.preferredLocalizations.first`, один общий refresh на параллельные 401 без опоры на `WWW-Authenticate`, повтор запроса один раз, отказ сервера в refresh (401 или бизнес-ошибка, кроме 429) очищает сеанс и публикует «выход», сбой сети и 429 сеанс не трогают; тесты на подменном транспорте: 401 → refresh → повтор (в т. ч. multipart с тем же телом); сбой сети при refresh → сеанс жив; два параллельных 401 → один refresh; повторный 401 → сеанс удалён и «выход»; выход → вход → запрос с новым токеном
- [x] 4.3 Тесты разбора контракта на фикстурах ответов `profiles`, `schedule`, `balance`, `sessions` (JSON как у сервера, в т. ч. неизвестное поле и время с долями секунды и без); `xcodebuild test` проходит

## 5. Общий UI

- [x] 5.1 `Theme.swift` по `client-app-style` (палитра из `cabinet/web/src/styles.css`), `Loaded<T>` + экран ошибки с повтором, иконки разделов; `Localizable.xcstrings` ru/en с ключами из `cabinet/web/src/i18n/ru.ts`
- [x] 5.2 Порты утилит веба с тестами, повторяющими тесты веба: деньги (`ui/money.ts`), «N назад» (`ui/ago.ts`), календарь посещений (`visits/calendar.ts`), Markdown как текст без HTML (`ui/Markdown.tsx`); `xcodebuild test` проходит
- [x] 5.3 `RootView`: «вошёл / не вошёл», `TabView` из пяти разделов, `NavigationStack` во вкладках; проверка на симуляторе: «Ещё → Посещения → Назад» и смахивание от края как в вебе

## 6. Вход

- [ ] 6.1 Поток входа по `signIn/SignIn.tsx`: телефон → «Подтвердить звонком» (номер открывает `tel:+<цифры>` и показан отформатированным, подсказка «Позвоните с номера …» — номер, отформатированный из цифр ввода с `8` → `7`, порт `phoneDigits`/`formatPhone`; опрос раз в 2,5 с в `.task(id:)` только пока шаг открыт) или код в Telegram (ответ `sent = false` — ошибка «Повторить можно через …» без перехода к вводу кода), переходы между способами, повторная отправка по таймеру, принятие условий, политика до входа и «Назад» к условиям, токены `mobileLogin` сохраняются; проверка на симуляторе кодом в Telegram против прода или локального сервера
- [x] 6.2 Модель входа: тест на подменном `CabinetApi` — опрос останавливается при смене способа и отмене задачи, ошибка сервера показывает его сообщение (в т. ч. `INVALID_PHONE`), `requestCode` с `sent = false` остаётся на шаге номера с «Повторить можно через …»; `phoneDigits` — тесты как у Android (`8` → `7`, нецифры отбрасываются)

## 7. Разделы

- [ ] 7.1 Профили: загрузка, выбор клиента и организации, запоминание выбранного профиля, приглашения («подключить» / «это не я»); проверка на симуляторе с двумя профилями
- [ ] 7.2 Главная и расписание с недельной навигацией и «Не придём» / отменой; проверка: превью и симулятор шириной 375 pt — неделя и кнопка без горизонтальной прокрутки, меню и заголовок не под вырезом
- [x] 7.3 «Абонемент и оплата»: баланс, абонементы, история — без кнопок оплаты; посещения с календарём по месяцам
- [ ] 7.4 Справка на главной: статус и меню «Фото» (`PhotosPicker`, экспорт в JPEG) / «Файл» (`fileImporter`, изображение или PDF) с загрузкой multipart `medicalCertificateUpload`; проверка на симуляторе: фото из галереи и PDF из «Файлов» загружаются, статус «на проверке»
- [ ] 7.5 «Ещё», «Устройства и вход» (текущее устройство отдельно, завершение одного сеанса без подтверждения, всех других — с подтверждением, номер входа, удаление аккаунта с очисткой сеанса), политика, выход; проверка: сеанс приложения в веб-кабинете виден как «iOS»
- [ ] 7.6 «Чат» — статичный пример переписки, поле ввода выключено, подпись «скоро»; запросов к серверу из раздела нет

## 8. Проверка

- [ ] 8.1 `mise run typespec-test`, `mise run generate` (без расхождений), в `cabinet/ios/` — `xcodebuild test` и `swift-format lint --strict` проходят; ручной прогон всех сценариев спеки `client-cabinet-ios` на симуляторе, вход звонком — на реальном iPhone
