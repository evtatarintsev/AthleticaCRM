# Tasks

## 1. IP клиента и cookie CRM

- [ ] 1.1 Свести `RoutingCall.clientIp()` (`routes/EmployeeContexts.kt`) и `ApplicationRequest.clientIp()` (`routes/ClientAppAuthRoutes.kt`) в одну функцию, берущую последний адрес `X-Forwarded-For`; тест маршрута: запрос с `X-Forwarded-For: 10.0.0.1, 203.0.113.7` пишет в сессию `203.0.113.7`
- [ ] 1.2 Вынести `secureCookies` на уровень `Di` и передать в `jwtCookie` (`routes/AuthRoutes.kt`) флаг `secure`; тест: `Set-Cookie` входа содержит `Secure` при `secureCookies = true`

## 2. Ограничение попыток входа

- [ ] 2.1 Миграция Liquibase: таблица `login_failures (login text PRIMARY KEY, failed_count int NOT NULL, last_failed_at timestamptz NOT NULL)`; проверить `./gradlew test` на свежей схеме
- [ ] 2.2 В `DbAuth.verifyCredentials` отклонять заблокированный логин с `LOGIN_TEMPORARILY_LOCKED` до проверки пароля, удалять строку логина при успехе, для несуществующего логина проверять пароль против фиктивного хеша Argon2; добавить `Auth.recordFailedLogin(username)` — upsert и удаление строк старше 15 минут (системное время, как сроки сессий); тесты в `domain/auth`: 10 неудач → блок даже с верным паролем, через 15 минут вход проходит, успех сбрасывает счётчик, несуществующий логин после 10 попыток блокируется так же
- [ ] 2.3 В маршрутах `login` и `branches` ловить `UserNotFound`, фиксировать неудачу в отдельной транзакции и бросать ошибку дальше; тест маршрута: после 10 неверных запросов `/api/auth/login` 11-й возвращает 400 `LOGIN_TEMPORARILY_LOCKED`
- [ ] 2.4 Описать код `LOGIN_TEMPORARILY_LOCKED` в `typespec/main.tsp`, выполнить `mise run generate`, добавить сообщение в `crm/web/src/i18n/ru.ts` и `en.ts` и показ на странице входа; `npm run check` в `crm/web` и `mise run typespec-test` проходят
- [ ] 2.5 Зоны в `deploy/nginx/prod.conf.template` хоста `app.`: `crm_login` (`login|branches`, `${CRM_LOGIN_RATE}`, `burst=20`) и `crm_auth` (`sign-up|forgot-password|reset-password|confirm-email`, `${CRM_AUTH_RATE}`, `burst=10`); передать `CRM_LOGIN_RATE` (по умолчанию `40r/m`) и `CRM_AUTH_RATE` (по умолчанию `10r/m`) в сервис nginx в `docker-compose.prod.yaml`, описать в `.env.prod.example`, задать высокие лимиты в `e2e/stand/e2e.env`; `nginx -t` на отрендеренном шаблоне проходит

## 3. Загруженные файлы

- [ ] 3.1 В `storedUpload` (`usecases/upload/UploadFile.kt`) по белому списку типов из спеки `file-storage` класть небезопасные файлы с `Content-Type: application/octet-stream` и `Content-Disposition: attachment`, не меняя тип в `uploads`; добавить параметр заголовков в `MinioService.uploadObject`; тест на тестовом хранилище: `text/html` и `image/svg+xml` получают `attachment`, `image/jpeg` — нет
- [ ] 3.2 Перевести `UploadRoutes.info` и `TaskRoutes` (`ATTACHMENT_URL_TTL`) на ссылки в 1 час, ответ `info` — `Cache-Control: no-store`; тест маршрута на заголовок `Cache-Control`
- [ ] 3.4 `UPLOAD_URL_STALE_MS` в `crm/web/src/query/queries.ts` — 50 минут; `npm run check` в `crm/web` проходит
- [ ] 3.3 Добавить `X-Content-Type-Options: nosniff` в блок `minio.${DOMAIN}` nginx; проверить в 6.1

## 4. Уведомления ЮKassa

- [ ] 4.1 Добавить в `PaymentGateway` получение платежа по идентификатору (статус, сумма, валюта), реализовать `GET /v3/payments/{id}` в `YookassaApi`; тест с `MockEngine` на разбор ответа и ошибку 404
- [ ] 4.2 Убрать проверку `X-HMAC-SHA256` из `CheckoutRoutes`, запрашивать платёж у шлюза; `confirmPayment` сверяет статус, сумму и валюту с ожидающим платежом; обновить `CheckoutRouteTest` и `ConfirmPaymentTest` сценариями спеки (подтверждённая оплата, `pending`, другая сумма, ошибка сети → 500)
- [ ] 4.3 Обновить раздел ЮKassa в `deploy/DEPLOY.md`: подпись не используется, подлинность проверяется запросом статуса
- [ ] 4.4 e2e: в `e2e/stand/wiremock/mappings/yookassa.json` — `GET /yookassa/payments/{id}` с ответом `404` для неизвестного платежа; `e2e/scenarios/money/org-balance.spec.ts` убирает подпись HMAC и перед уведомлением регистрирует через `POST /__admin/mappings` заглушку платежа со статусом `succeeded` и своей суммой; сценарий поддельного уведомления (платёж без заглушки) не зачисляет; `npm run check` в `e2e/` проходит

## 5. Конфигурация и секреты

- [ ] 5.1 В `Di.kt` рядом с существующими `check(developmentMode || ...)` проверить `JWT_SECRET` (≥ 32 байт, не `dev-jwt-secret`), ключи хранилища (не значения по умолчанию) и `YOOKASSA_SECRET_KEY` (не пуст и не `test_secret_key`); тест на построение `Di` с дефолтными секретами вне режима разработки падает с именем переменной в сообщении
- [ ] 5.2 Убедиться, что `e2e/stand/e2e.env` проходит новые проверки (длина `JWT_SECRET`, ключи хранилища); поправить значения при необходимости

## 6. Инфраструктура

- [ ] 6.1 Сниппет `deploy/nginx/security-headers.conf` (HSTS `max-age=31536000` без `includeSubDomains`, `nosniff`, `Referrer-Policy strict-origin-when-cross-origin`, все `always`), подключить во все HTTPS-блоки и в `location /widget/`; смонтировать в compose; `curl -I` на e2e-стенде показывает заголовки на `/`, `/api/` с 404 и `/widget/`
- [ ] 6.2 Удалить блок `console.minio.${DOMAIN}` из шаблона nginx, выключить `RUSTFS_CONSOLE_ENABLE`, убрать `console.minio.` из `CERT_DOMAINS` в `setup-server.sh`, `renew-certificates.sh`, `test-renew-certificates.sh` и из `DEPLOY.md`; `deploy/scripts/test-renew-certificates.sh` проходит
- [ ] 6.3 Сначала проверить на `rustfs/rustfs:1.0.0`, что можно создать пользователя с политикой на один бакет (если нельзя — остановиться и пересмотреть требование в `file-storage`). Разделить ключи хранилища: root — `RUSTFS_ROOT_ACCESS_KEY/SECRET_KEY`, сервер — отдельный пользователь с политикой на бакет; создание пользователя в `setup-server.sh`, переменные в compose и `.env.prod.example`, e2e-стенд создаёт такого же пользователя; ключ сервера на e2e не может создать бакет
- [ ] 6.4 `server/Dockerfile`: запуск от непривилегированного пользователя; `docker run … id -u` не равен 0, e2e-стенд стартует
- [ ] 6.5 Закрепить версии образов `nginx`, `certbot` в `docker-compose.prod.yaml` и базовых образов Dockerfile (`rustfs`, `postgres` уже закреплены); `docker compose config` проходит
- [ ] 6.6 `setup-server.sh`: после проверки входа ключом пользователя деплоя отключить вход по паролю и вход root по паролю (`sshd_config.d`), перезагрузить sshd; описать в `DEPLOY.md`
- [ ] 6.7 `npm audit fix` в `crm/web`; `npm audit --omit=dev` без high, `npm run check` проходит

## 7. Итоговая проверка

- [ ] 7.1 `./gradlew build`, `./gradlew ktlintFormat`, `mise run check-clock` в `server/`; `npm run check` в `crm/web`
- [ ] 7.2 `mise run e2e` (затронуты аутентификация, загрузка файлов, прод-compose и nginx) проходит полностью

## Workflow follow-up

- Перед архивом: статья справки о блокировке входа после неверных паролей в `server/src/main/resources/help/ru/` и `help/en/` с местом в `index.json`
- На сервере перед деплоем: новые переменные в `.env`, перевыпуск сертификата без `console.minio.`
