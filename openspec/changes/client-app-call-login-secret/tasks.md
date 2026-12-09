# Tasks

## 1. Спека API

- [x] 1.1 В `typespec/main.tsp` добавить поля и прогнать `mise run typespec-test`:
  - `callSecret: string | null` в `ClientAppRequestCallResponse`;
  - `callSecret?: string | null = null` в `ClientAppLoginRequest`.
- [x] 1.2 Выполнить `mise run generate` и проверить, что `callSecret` появился в контрактах сервера, `cabinet/web`,
  `cabinet/android` и `cabinet/ios` (и в контрактах `crm/web`, если генератор их трогает).

## 2. Сервер

- [x] 2.1 Миграция `server/migrations/0003_client_app_call_secret.sql`:
  - колонка `client_app_codes.call_secret_hash text`;
  - ограничение «у `CALL` со статусом `SENT` хэш есть»;
  - проверка — DB-тесты поднимают шаблон с новой миграцией.
- [x] 2.2 `domain::clientapp::codes`:
  - `call_started` пишет `call_secret_hash`;
  - новая функция находит действующий звонок номера по хэшу секрета под `FOR UPDATE` вместо
    `latest_call`/`locked_call` (неиспользуемое удалить);
  - DB-тест: поиск по своему секрету находит попытку, по чужому и неизвестному — нет.
- [x] 2.3 `domain::clientapp::sign_in`:
  - `request_call` выдаёт секрет (`one_time_token`) в `CallRequest::Started`, в базу пишет
    `one_time_token_hash`;
  - `login` без кода берёт секрет: без него или с неверным — `CLIENT_APP_CODE_EXPIRED` без обращения к провайдеру
    и без записи `status_checked_at`.

  DB-тесты:
  - подтверждённый звонок и вход без секрета и с чужим секретом не дают сеанса и не меняют строку попытки;
  - вход с секретом выполняется;
  - попытка владельца действует после чужого `request-call` на тот же номер.
- [x] 2.4 `server::client_app_auth`: `request_call` отдаёт `call_secret`, `login` и `mobile_login` передают
  `body.call_secret`. Поправить `server/crates/server/tests/auth.rs`, проверить `cargo nextest run -p server`.
- [x] 2.5 Убрать из `server/README.md` пункт «Известная уязвимость обеих реализаций» и прогнать
  `mise run check` (с `TEST_DATABASE_URL`).

## 3. Клиенты

- [x] 3.1 `cabinet/web`:
  - хранить `callSecret` в шаге звонка и передавать его в `login` (опрос и вход после условий);
  - тест в `App.test.tsx`: запрос `login` содержит секрет из ответа `request-call`;
  - `npm run format && npm run check`.
- [x] 3.2 `cabinet/android`: то же в `SignInViewModel.kt` и тест в `SignInViewModelTest.kt`;
  `./gradlew build ktlintFormat`.
- [x] 3.3 `cabinet/ios`: то же в `SignInModel.swift`, `FakeCabinetApi.swift` и тест в `SignInModelTests.swift`;
  `xcodebuild test …` и `swift-format lint --strict`.

## 4. e2e

- [x] 4.1 `e2e/scenarios/cabinet/sign-in.spec.ts`:
  - негативный путь: после подтверждённого звонка `login` без секрета и с выдуманным секретом получает
    `CLIENT_APP_CODE_EXPIRED`;
  - владелец затем входит со своим секретом;
  - снимок «звонок запущен» вырезает `callSecret`;
  - строка в `e2e/SCENARIOS.md`.
- [x] 4.2 Передавать `callSecret` в `e2e/scenarios/cabinet/billing.spec.ts` и `e2e/fuzz/prepare.spec.ts`; в `e2e/`
  выполнить `npm run format && npm run check`.
- [x] 4.3 Прогнать `mise run e2e` (аутентификация); снимки обновлять только `--update-snapshots` с причиной в
  коммите.

## Workflow follow-up

- После слияния закрыть issue #420 и архивировать изменение.
