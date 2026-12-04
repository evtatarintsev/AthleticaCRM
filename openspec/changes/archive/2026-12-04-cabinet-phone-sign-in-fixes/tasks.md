# Tasks

## 1. Сервер: строгий разбор номера

- [x] 1.1 В `ClientAppSignIn.phone()` проверять алфавит `[0-9+()\- ]` и длину 10–15 цифр после `PhoneDigits.from`; иначе `INVALID_PHONE` до выпуска кода или звонка (design, решение 1). Проверка: новые тесты в `ClientAppSignInTest` и `ClientAppCallSignInTest` — `+796343s14676` и 9 цифр дают `INVALID_PHONE` для `requestCode`, `requestCall` и `login`, попытка не заведена (лимит не тронут); `8 (963) 431-46-76` принимается; `+77011234567` на звонок по-прежнему `CLIENT_APP_CALL_UNAVAILABLE`
- [x] 1.2 Сменить текст `Messages.ClientAppInvalidPhone` на «Проверьте номер телефона» / «Check the phone number». Проверка: тесты из 1.1 сверяют `message`

## 2. Сервер: номер для звонка цифрами

- [x] 2.1 В `SmsRuApi.add` нормализовать `call_phone` через `PhoneDigits.from`, а при пустом результате вернуть исход `NO_CHECK_ID` (design, решение 3). Проверка: в `SmsRuApiTest` ответ с `"+78007779999"` и с `"+7 (800) 777-99-99"` даёт `callPhone = "78007779999"`
- [x] 2.2 Прогнать `./gradlew build` и `./gradlew ktlintFormat` в `server/`, `mise run check-clock` из корня; всё зелёное

## 3. Веб-кабинет

- [x] 3.1 В `SignIn.tsx` `requestCode` при `sent === false` показывать `signIn.retryIn` с `retryAfterSeconds` и не менять шаг (design, решение 5). Проверка: тест в `App.test.tsx` — ответ `sent: false` оставляет экран номера с «Повторить можно через …» и без поля кода
- [x] 3.2 Подсказка `signIn.callHint` показывает `formatPhone` из цифр ввода с правилом `8XXXXXXXXXX → 7…`, а не сырой `step.phone` (design, решение 4). Проверка: тест в `App.test.tsx` — ввод `8 (963) 431-46-76` даёт подсказку с `+7 963 431-46-76`
- [x] 3.3 В `cabinet/web/` выполнить `npm run format` и `npm run check`; всё зелёное

## 4. Android-кабинет

- [x] 4.1 В `SignInViewModel.requestCode` при `sent == false` ставить `SignInError.RetryIn(retryAfterSeconds)` без перехода к `Step.Code`. Проверка: тест в `SignInViewModelTest` — шаг остаётся прежним, ошибка `RetryIn`
- [x] 4.2 В `SignInScreen` подсказка `signIn_callHint` получает `formatPhone` из цифр номера с правилом `8 → 7`, как на вебе. Проверка: JVM-тест вспомогательной функции на вводе `8 (963) 431-46-76` и `+796 343 14676`
- [x] 4.3 В `cabinet/android/` выполнить `./gradlew build ktlintFormat`; всё зелёное

## 5. e2e

- [x] 5.1 В `e2e/scenarios/cabinet/sign-in.spec.ts` добавить негативные пути: в C03 — `request-code` с буквой в номере и с 9 цифрами (`INVALID_PHONE`); в C04 — `request-call` для `+796343s14676`. Обновить строки C03 и C04 в `e2e/SCENARIOS.md`. Проверка: `npm run format` и `npm run check` в `e2e/`
- [x] 5.2 Прогнать `mise run e2e -- --only-scenarios --update-snapshots` для C03 и C04: новые снимки (снимок «номер без цифр» не меняется: в снимке только код ошибки, без текста). Затем `mise run e2e -- --only-scenarios` без обновления; всё зелёное

## Workflow follow-up

- После ревью архивировать изменение (`openspec-archive-change`). Помощь CRM (`help/`) не затронута: изменение касается только кабинета клиента.
