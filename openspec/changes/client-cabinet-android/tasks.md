## 1. Эмиттер `kotlin-client`

- [x] 1.1 Пакет `typespec/emitters/kotlin-client` (npm workspace, `tsconfig`, `golden.test.ts` по образцу `emitters/zod`); опции `namespaces`, `package`, `output-dir` в `tspconfig.yaml`; `npm run build` проходит
- [x] 1.2 Модели: `@Serializable data class` / `enum class`, scalar-id → `value class` над `String`, `LocalDate`/`LocalTime`/`Instant` из kotlinx-datetime, `Money(minorUnits, currency)`, nullable и дефолты полей, только типы, достижимые из операций namespace; неподдержанная конструкция — ошибка эмиттера; golden-кейсы на каждую конструкцию, `mise run typespec-test` проходит
- [x] 1.3 Клиент: `interface CabinetApi` с `suspend`-методом на операцию и `KtorCabinetApi(HttpClient)` — query, JSON-тело, multipart, `void` → `Unit`, результат `ApiResult<T>` (успех | `ApiError(code, message)` | 401 | сеть); пути относительные, без ведущего `/`; golden-кейсы на query, тело, multipart, `NoAuth`, `void`, путь; `mise run typespec-test` проходит
- [x] 1.4 Скрипт `generate:android` в `typespec/package.json`, задача `generate:android` в `mise.toml`, включена в `generate`; раздел об эмиттере в `typespec/README.md`; `mise run generate` создаёт `cabinet/android/app/src/main/kotlin/org/athletica/cabinet/api/generated/` и не меняет остальные сгенерированные файлы

## 2. Каркас `cabinet/android`

- [x] 2.1 Gradle-проект: wrapper, version catalog, модуль `app` (Kotlin, Compose, Material 3, Navigation Compose, Ktor client OkHttp, kotlinx-serialization, kotlinx-datetime, DataStore), `minSdk 26`, `applicationId org.athletica.cabinet`, `BuildConfig.API_URL` (debug — `http://10.0.2.2:8080/api/`, свойство `athletica.cabinet.apiUrl`), cleartext только в debug, ktlint с исключением `api/generated/` (как в `server/build.gradle.kts`); `./gradlew build ktlintCheck` проходит со сгенерированным кодом
- [x] 2.2 Задача `cabinet-android` в `mise.toml` (`./gradlew installDebug`), `cabinet/android/README.md` (требования: Android SDK, эмулятор, адрес API, команды); приложение ставится на эмулятор и показывает пустой экран
- [x] 2.3 `CLAUDE.md`: модуль `cabinet/android` в разделе Modules и обязательные проверки при его изменении (`./gradlew build ktlintFormat` в `cabinet/android/`)

## 3. Сеть и сеанс

- [x] 3.1 Хранилище сеанса: DataStore + AES/GCM ключом Android Keystore за подменяемым шифратором, неудачная расшифровка = нет сеанса; JVM-тесты «записали — прочитали», «очистка», «битые данные → нет сеанса»
- [x] 3.2 `HttpClient`: `ContentNegotiation` с `ignoreUnknownKeys`, базовый URL, `User-Agent` `Athletica/<версия> (Android <release>; <модель>)`, `Accept-Language` по локали, `Auth.bearer` с одним `mobileRefresh` (`markAsRefreshTokenRequest()`) и сбросом сеанса при неудаче (хранилище + `clearToken()`); тест на `MockEngine`: 401 без `WWW-Authenticate` → refresh → повтор; повторный 401 → сеанс удалён и сигнал «выход»; выход → вход → запрос идёт с новым токеном; неизвестное поле в ответе разбирается
- [x] 3.3 Тесты разбора контракта на фикстурах ответов `profiles`, `schedule`, `balance` (JSON, как отдаёт сервер); `./gradlew test` проходит

## 4. Общий UI

- [x] 4.1 Тема Material 3 по `client-app-style` (палитра из `cabinet/web/src/styles.css`), `Loaded<T>` + экран ошибки с повтором, заголовок экрана, иконки разделов; строки `values/strings.xml` и `values-en` с ключами из `cabinet/web/src/i18n/ru.ts`
- [x] 4.2 Порты утилит веба с тестами, повторяющими тесты веба: форматирование денег (`ui/money.ts`), «N назад» (`ui/ago.ts`), календарь посещений (`visits/calendar.ts`), Markdown как текст без HTML (`ui/Markdown.tsx`); `./gradlew test` проходит
- [x] 4.3 `CabinetApp`: «вошёл / не вошёл», нижнее меню из пяти разделов, Navigation Compose для вложенных экранов и системного «Назад»; проверка на эмуляторе: переходы «Ещё → Посещения → Назад» как в вебе

## 5. Вход

- [x] 5.1 Поток входа по `signIn/SignIn.tsx`: телефон → «Подтвердить звонком» (номер открывает набор `tel:`, опрос раз в 2,5 с только пока шаг открыт) или код в Telegram, переходы между способами, повторная отправка по таймеру, принятие условий, политика до входа и «Назад» к условиям, токены `mobileLogin` сохраняются; проверка на эмуляторе против локального сервера (коды пишутся в лог)
- [x] 5.2 ViewModel входа: тест на подменённом `CabinetApi` — опрос останавливается при смене способа и уходе с шага, ошибка сервера показывает его сообщение

## 6. Разделы

- [x] 6.1 Профили: загрузка, выбор клиента и организации, запоминание выбранного профиля, приглашения («подключить» / «это не я»); проверка на эмуляторе с двумя профилями
- [ ] 6.2 Главная и расписание с недельной навигацией и «Не придём» / отменой; проверка на эмуляторе ширины 360 dp: неделя и кнопка без горизонтальной прокрутки
- [x] 6.3 «Абонемент и оплата»: баланс, абонементы, история — без кнопок оплаты; посещения с календарём по месяцам
- [x] 6.4 Справка на главной: статус и загрузка изображения или PDF через системный выбор файлов (multipart `medicalCertificateUpload`); проверка на эмуляторе: фото из галереи загружается, статус «на проверке»
- [x] 6.5 «Ещё», «Устройства и вход» (текущее устройство отдельно, завершение одного сеанса без подтверждения, всех других — с подтверждением, номер входа, удаление аккаунта с очисткой сеанса), политика, выход; проверка: сеанс приложения в веб-кабинете виден как «Android»
- [x] 6.6 «Чат» — статичный пример переписки, поле ввода выключено, подпись «скоро»; запросов к серверу из раздела нет

## 7. Проверка

- [ ] 7.1 `mise run typespec-test`, `mise run generate` (без расхождений), в `cabinet/android/` — `./gradlew build ktlintFormat` проходят; ручной прогон всех сценариев спеки `client-cabinet-android` на эмуляторе против `mise run server`
