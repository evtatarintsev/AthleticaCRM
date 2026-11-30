# Tasks

## 1. Схема БД и конфигурация

- [ ] 1.1 Миграция `client_app_codes`: `code_hash` NULL-able, обязательный `channel` (`TELEGRAM|SMS|CALL`, у старых NULL → `TELEGRAM`), `outcome`, `failure_reason`, `check_id`, `confirmed_at`, `status_checked_at`, `charged_org_id` и CHECK «CALL ⇔ check_id, иначе code_hash». Проверка: `./gradlew test` поднимает схему на TestPostgres.
- [ ] 1.2 Миграция: значение `login_verification` в `org_balance_operation_type`. Выгрузка и `DROP TABLE telegram_gateway_integrations`, удаление выданного права `CAN_MANAGE_TELEGRAM_GATEWAY` из ролей и сотрудников. Проверка: миграции применяются на чистой БД и на дампе с данными интеграций.
- [ ] 1.3 `application.conf`: `telegramGateway.token` (`TELEGRAM_GATEWAY_TOKEN`), `smsRu.apiId` (`SMSRU_API_ID`), `clientApp.verification.{telegram,call}.{cost,markup}` и `debtThreshold`. Те же переменные в `docker-compose.prod.yaml` и `.env.prod.example`. Проверка: сервер стартует с пустыми значениями в dev.
- [ ] 1.4 Проверить, что `appJson` на сервере пропускает неизвестные ключи (`viaSms` от старых мобильных сборок). Если нет, оставить `viaSms` устаревшим полем. Проверка: тест маршрута с телом, где есть `viaSms`.

## 2. Провайдеры

- [ ] 2.1 `infra/smsru/SmsRuApi`: `callcheck/add` (phone, ip, json=1) и `callcheck/status`, таймаут 5 с, без ключа и полного номера в логах. Проверка: тест на `MockEngine` для кодов 100/400/401/402/202, ошибки и таймаута.
- [ ] 2.2 `CallCheck` с исходами старта и статуса, реализации `SmsRuCallCheck` и `FakeCallCheck` (подтверждение при запросе статуса через 3 с и позже). Проверка: юнит-тесты обеих реализаций.
- [ ] 2.3 `TelegramGateway` и `ProviderTelegramGateway` переводятся на токен платформы из конфигурации, параметр организации убирается, пустой токен даёт «ошибку: не настроено». Проверка: обновлённые `ProviderTelegramGatewayTest` и `TelegramGatewayApiTest`.
- [ ] 2.4 Удалить интеграции Gateway организаций: `domain/telegramgateway/*Integration*`, `TelegramGatewayRoutes`, `TelegramGatewayAccess`, `CAN_MANAGE_TELEGRAM_GATEWAY`, сообщения i18n и их тесты. Удалить `SmsVerificationCodeSender`. Проверка: `./gradlew build` без ссылок на удалённое (`grep -r TelegramGatewayIntegration` пуст).

## 3. Оплата входа

- [ ] 3.1 `OrgBalance.charge(amount, description)` с `SystemRequestContext` и типом `login_verification`, баланс может уйти в минус. Проверка: доменный тест `orgbalance`, в котором списание делает баланс отрицательным и пишет `balance_after`.
- [ ] 3.2 `VerificationBilling.payer(phone)`: правило `CodePayers` плюс «баланс > −порог» без веток Telegram/SMS. Удалить `CodePayers`. Проверка: DB-тест на сценарии «Плательщик подтверждения» из `login-verification-billing`.
- [ ] 3.3 `VerificationBilling.charge(codeId, orgId, channel)`: идемпотентно по `charged_org_id`, цена из конфигурации, при нулевой цене операции нет, уведомление владельцу `ClientAppLoginSuspended` при переходе через порог. Проверка: DB-тесты «Цена с наценкой», «Бесплатный звонок», «Порог пройден», «Без повторов» и двойного вызова для одного кода.
- [ ] 3.4 Вид уведомления `ClientAppLoginSuspended` (ru/en) в `NotificationContent`. Проверка: тест сериализации и заголовка на обоих языках.

## 4. Вход: код в Telegram и звонок

- [ ] 4.1 `ClientAppCodes`: создание строки с каналом, запись исхода (`SENT|NO_PAYER|UNDELIVERABLE|PROVIDER_ERROR` с причиной), общий счёт лимитов по кодам и звонкам. Проверка: DB-тесты «Звонок сразу после кода» и исходов.
- [ ] 4.2 `VerificationCodeDelivery`: только Telegram, плательщик из `VerificationBilling`, исход в строку, списание после «отправлено». Проверка: обновлённый `VerificationCodeDeliveryTest` на «нет плательщика», «нельзя доставить», «ошибка провайдера», «отправлено + списание».
- [ ] 4.3 `ClientAppSignIn.requestCall(phone, ip)`: лимиты, синхронный `callcheck/add` для любого номера, `CLIENT_APP_CALL_UNAVAILABLE` при ошибке провайдера. Проверка: тесты «Звонок для постороннего номера» и лимита с фейковым `CallCheck`.
- [ ] 4.4 `ClientAppSignIn.login` без кода: последняя CALL-проверка номера под `FOR UPDATE`, опрос статуса не чаще раза в 2 с, `CLIENT_APP_CALL_PENDING` или `CLIENT_APP_CODE_EXPIRED`, при подтверждении принятие условий, списание и сеанс, `CLIENT_APP_LOGIN_SUSPENDED`, если платить некому, а доступы есть. Проверка: тесты сценариев «Вход звонком» из `client-app-access` и «Подтверждение без плательщика».
- [ ] 4.5 Схемы в `shared`: `ClientAppRequestCallRequest/Response`, `code` в `ClientAppLoginRequest` необязательный, `viaSms` убран (см. 1.4). Маршрут `POST /client-app/auth/request-call`, `login` и `mobile/login` без кода, IP клиента из `X-Forwarded-For`. Проверка: тесты маршрутов и `cd web && npm run contracts`.
- [ ] 4.6 nginx: `client-app/auth/login` и `mobile/login` не должны упираться в зону `client_app_auth` (10 r/m) при опросе раз в 2–3 с: отдельная зона для входа или более высокий лимит. Проверка: `mise run e2e` проходит сценарий входа звонком.

## 5. Настройки кабинета в CRM

- [ ] 5.1 `ClientAppAdmin.setEnabled`: `CLIENT_APP_BALANCE_BELOW_THRESHOLD` вместо `CLIENT_APP_NO_CODE_TRANSPORT`. В ответе настроек кабинета есть признак `loginSuspended`. Проверка: обновлённый `ClientAppAdminTest` на сценарии из `client-app-admin`.
- [ ] 5.2 web: удалить `settings/telegramGateway`, пункт в `SettingsPage` и `settingsSearch`. В `ClientAppSheet` вместо ссылок на Gateway и каналы показывать предупреждение «Клиенты не могут войти в кабинет — пополните баланс» со ссылкой на баланс. Строки в `ru.ts`/`en.ts`. Проверка: `npm run format && npm run check` в `web/`.

## 6. Экран входа клиента

- [ ] 6.1 cabinet `SignIn.tsx`: после номера две кнопки, основная «Подтвердить звонком». Экран звонка показывает номер (ссылкой `tel:`), опрашивает `login` каждые 2–3 с, обрабатывает истечение и условия, на обоих экранах есть переход к другому способу, кнопки SMS нет. Проверка: vitest-тесты экрана и `npm run format && npm run check` в `cabinet/`.
- [ ] 6.2 mobile `SignInScreen.kt` и `ClientApi`: те же два способа, набор номера через системный dialer, опрос через `rememberLoader`, строки в `strings.xml` (ru, en). Проверка: `jvmTest` на `FakeServer` и `./gradlew -Pathletica.mobile=true :mobile:check :mobile:androidApp:assembleDebug`.
- [ ] 6.3 e2e: сценарий входа в кабинет звонком (с `FakeCallCheck` стенда) и сохранение входа по коду в Telegram через `setKnownCode`. Проверка: `cd e2e && npm run format && npm run check`, затем `mise run e2e`.

## 7. Финальная проверка

- [ ] 7.1 `./gradlew build` и `./gradlew ktlintFormat` без изменений и ошибок. Сгенерированные контракты в `web/src/api/generated/` закоммичены.

## Workflow follow-up

- Закрыть issue #357 со ссылкой на это изменение: SMS для кодов больше нет.
- До деплоя завести аккаунты Telegram Gateway и sms.ru платформы и задать переменные окружения.
- Сообщить организациям с подключённым Gateway, что интеграция больше не используется.
- Архивировать изменение после ревью.
