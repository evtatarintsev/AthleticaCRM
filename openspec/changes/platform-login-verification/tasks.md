# Tasks

## 1. Схема БД и конфигурация

- [ ] 1.1 Миграция `client_app_codes`: `code_hash` NULL-able, `channel` (`TELEGRAM|SMS|CALL`) обязателен для новых строк (CHECK `NOT VALID`, старые NULL не переписываются), `outcome` NULL-able (старые строки NULL), `failure_reason`, `check_id`, `confirmed_at`, `status_checked_at`, `charged_org_id` и CHECK «не-CALL ⇒ code_hash; CALL и SENT ⇒ check_id». Проверка: `./gradlew test` поднимает схему на TestPostgres.
- [ ] 1.2 Миграция: значение `login_verification` в `org_balance_operation_type`. Выгрузка и `DROP TABLE telegram_gateway_integrations`, удаление выданного права `CAN_MANAGE_TELEGRAM_GATEWAY` из ролей и сотрудников. Проверка: миграции применяются на чистой БД и на дампе с данными интеграций.
- [ ] 1.3 `application.conf`: `telegramGateway.token` (`TELEGRAM_GATEWAY_TOKEN`), `smsRu.apiId` (`SMSRU_API_ID`), `clientApp.verification.{telegram,call}.{cost,markup}` (рубли), `debtThreshold` (строго > 0, иначе сервер не стартует) и `fakeCallCheck` (`CLIENT_APP_FAKE_CALL_CHECK`, по умолчанию false). Те же переменные, кроме `CLIENT_APP_FAKE_CALL_CHECK`, — в `docker-compose.prod.yaml` и `.env.prod.example`. `CLIENT_APP_FAKE_CALL_CHECK=true` — в окружении стенда `e2e/stand`. Проверка: сервер стартует с пустыми токенами в dev и не стартует с порогом 0.
- [ ] 1.4 Тест маршрута `request-code` с телом, где есть `viaSms` (старые мобильные сборки): запрос принимается — `appJson` игнорирует неизвестные ключи.

## 2. Провайдеры

- [ ] 2.1 `infra/smsru/SmsRuApi`: `callcheck/add` (phone, ip, json=1) и `callcheck/status`, таймаут 5 с, без ключа и полного номера в логах. Проверка: тест на `MockEngine` для кодов 100/400/401/402/202, ошибки и таймаута.
- [ ] 2.2 `CallCheck` с исходами старта и статуса, реализации `SmsRuCallCheck` (для номеров не из России — «ошибка: регион не поддерживается» без запроса в sms.ru) и `FakeCallCheck` (подтверждение при запросе статуса через 3 с и позже; при включении — `warn` в журнал на старте). Проверка: юнит-тесты обеих реализаций, включая `+77…` и `+76…`.
- [ ] 2.3 `TelegramGateway` и `ProviderTelegramGateway` переводятся на токен платформы из конфигурации, параметр организации убирается, пустой токен даёт «ошибку: не настроено». Проверка: обновлённые `ProviderTelegramGatewayTest` и `TelegramGatewayApiTest`.
- [ ] 2.4 Удалить интеграции Gateway организаций: `domain/telegramgateway/*Integration*`, `TelegramGatewayRoutes`, `TelegramGatewayAccess`, `CAN_MANAGE_TELEGRAM_GATEWAY`, сообщения i18n и их тесты. Удалить `SmsVerificationCodeSender`. Проверка: `./gradlew build` без ссылок на удалённое (`grep -r TelegramGatewayIntegration` пуст).

## 3. Оплата входа

- [ ] 3.1 `OrgBalance.charge(amount, description)` с `SystemRequestContext` и типом `login_verification`, баланс может уйти в минус. `charge`, `adjust` и `replenish` берут `pg_advisory_xact_lock` по организации перед вставкой в журнал. Проверка: доменный тест `orgbalance`, в котором списание делает баланс отрицательным и пишет `balance_after`, и тест двух параллельных списаний с верным `balance_after` у обоих.
- [ ] 3.2 `VerificationBilling.payer(phone)`: правило `CodePayers` плюс «валюта RUB» и «`SUM(amount)` журнала > −порог» без веток Telegram/SMS. Удалить `CodePayers`. Проверка: DB-тест на сценарии «Плательщик подтверждения» из `login-verification-billing`.
- [ ] 3.3 `VerificationBilling.charge(codeId, orgId, channel)`: идемпотентно по `charged_org_id`, цена из конфигурации, при нулевой цене операции нет, уведомление владельцу `ClientAppLoginSuspended` при переходе через порог. Проверка: DB-тесты «Цена с наценкой», «Бесплатный звонок», «Параллельные коды», «Порог пройден», «Без повторов» и двойного вызова для одного кода.
- [ ] 3.4 Вид уведомления `ClientAppLoginSuspended` (ru/en) в `NotificationContent`. Проверка: тест сериализации и заголовка на обоих языках.

## 4. Вход: код в Telegram и звонок

- [ ] 4.1 `ClientAppCodes`: создание строки с каналом, запись исхода (`SENT|NO_PAYER|UNDELIVERABLE|PROVIDER_ERROR` с причиной), общий счёт лимитов по кодам и звонкам. Проверка: DB-тесты «Звонок сразу после кода» и исходов.
- [ ] 4.2 `VerificationCodeDelivery`: только Telegram, плательщик из `VerificationBilling`, исход в строку, списание после «отправлено». Проверка: обновлённый `VerificationCodeDeliveryTest` на «нет плательщика», «нельзя доставить», «ошибка провайдера», «отправлено + списание».
- [ ] 4.3 `ClientAppSignIn.requestCall(phone, ip)`: транзакция 1 — лимиты и строка `CALL` с `PENDING`; вне транзакции — `callcheck/add` для любого российского номера; транзакция 2 — `check_id` и `SENT` или `PROVIDER_ERROR` с причиной. `CLIENT_APP_CALL_UNAVAILABLE` при ошибке провайдера и для номеров не из России. Проверка: тесты «Звонок для постороннего номера», «Номер не из России», «Звонок не запустился» (лимит израсходован) с фейковым `CallCheck`.
- [ ] 4.4 `ClientAppSignIn.login` без кода: последняя CALL-проверка номера, `callcheck/status` вне транзакции и не чаще раза в 2 с, запись статуса, вход и списание — в короткой транзакции под `FOR UPDATE` с перепроверкой строки, `CLIENT_APP_CALL_PENDING` или `CLIENT_APP_CODE_EXPIRED`, при подтверждении принятие условий, списание и сеанс, `CLIENT_APP_LOGIN_SUSPENDED`, если платить некому, а доступы есть. Проверка: тесты сценариев «Вход звонком» из `client-app-access` и «Подтверждение без плательщика».
- [ ] 4.5 Схемы в `shared`: `ClientAppRequestCallRequest/Response`, `code` в `ClientAppLoginRequest` необязательный, `viaSms` убран (см. 1.4). Маршрут `POST /client-app/auth/request-call`, `login` и `mobile/login` без кода, IP клиента из `X-Forwarded-For`. Проверка: тесты маршрутов и `cd web && npm run contracts`.
- [ ] 4.6 nginx: `client-app/auth/login` и `mobile/login` не должны упираться в зону `client_app_auth` (10 r/m) при опросе раз в 2–3 с: отдельная зона для входа или более высокий лимит. Проверка: `mise run e2e` проходит сценарий входа звонком.

## 5. Настройки кабинета в CRM

- [ ] 5.1 `ClientAppAdmin.setEnabled`: `CLIENT_APP_CURRENCY_UNSUPPORTED` для организации не в RUB и `CLIENT_APP_BALANCE_BELOW_THRESHOLD` вместо `CLIENT_APP_NO_CODE_TRANSPORT`. В ответе настроек кабинета есть признак `loginSuspended`. Проверка: обновлённый `ClientAppAdminTest` на сценарии из `client-app-admin`.
- [ ] 5.2 web: удалить `settings/telegramGateway`, пункт в `SettingsPage` и `settingsSearch`. В `ClientAppSheet` вместо ссылок на Gateway и каналы показывать предупреждение «Клиенты не могут войти в кабинет — пополните баланс» со ссылкой на баланс. Строки в `ru.ts`/`en.ts`. Проверка: `npm run format && npm run check` в `web/`.

## 6. Экран входа клиента

- [ ] 6.1 cabinet `SignIn.tsx`: после номера две кнопки, основная «Подтвердить звонком». Экран звонка показывает номер (ссылкой `tel:`), опрашивает `login` каждые 2–3 с, обрабатывает истечение и условия, на обоих экранах есть переход к другому способу, кнопки SMS нет. Проверка: vitest-тесты экрана и `npm run format && npm run check` в `cabinet/`.
- [ ] 6.2 mobile `SignInScreen.kt` и `ClientApi`: те же два способа, набор номера через системный dialer, опрос через `rememberLoader`, строки в `strings.xml` (ru, en). Проверка: `jvmTest` на `FakeServer` и `./gradlew -Pathletica.mobile=true :mobile:check :mobile:androidApp:assembleDebug`.
- [ ] 6.3 e2e: сценарий входа в кабинет звонком (с `FakeCallCheck`, включённым `CLIENT_APP_FAKE_CALL_CHECK=true` в окружении стенда) и сохранение входа по коду в Telegram через `setKnownCode`. Проверка: `cd e2e && npm run format && npm run check`, затем `mise run e2e`.

## 7. Финальная проверка

- [ ] 7.1 `./gradlew build` и `./gradlew ktlintFormat` без изменений и ошибок. Сгенерированные контракты в `web/src/api/generated/` закоммичены.

## Workflow follow-up

- Закрыть issue #357 со ссылкой на это изменение: SMS для кодов больше нет.
- До деплоя завести аккаунты Telegram Gateway и sms.ru платформы и задать переменные окружения.
- Сообщить организациям с подключённым Gateway, что интеграция больше не используется.
- Мультивалютность и региональные способы подтверждения — issue #360.
- Архивировать изменение после ревью.
