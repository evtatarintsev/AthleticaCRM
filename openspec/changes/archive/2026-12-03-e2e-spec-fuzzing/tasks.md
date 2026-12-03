# Tasks

## 1. Разведка рисков

- [x] 1.1 Проверить, что `@typespec/openapi3` той же версии, что `@typespec/compiler`, отдаёт документ программно (`getOpenAPI3`) для `main.tsp`. Результат (подходит API или нужен запасной путь через временный каталог) записать в design.md, решение 1
- [x] 1.2 Вручную сделать OpenAPI с одним link `clients/create → clients/update` (`requestBody` с runtime expression в поле `id`) и прогнать Schemathesis (зафиксированный образ) в stateful-режиме на dev- или e2e-стенде. Подтвердить, что `update` получает id созданного клиента и отвечает 200. Результат и выбранный вариант (link или хук) записать в design.md, раздел «Риски»

## 2. Эмиттер fuzz

- [x] 2.1 Создать workspace `typespec/emitters/fuzz` по образцу zod (package.json, tsconfig, `lib/main.tsp`, golden-тест). Добавить зависимость `@typespec/openapi3`. Проверка: `mise run typespec-test` проходит с пустым кейсом
- [x] 2.2 Объявить декоратор `@noFuzz(reason: valueof string)` на операции и interface, с диагностикой-ошибкой на пустую причину. Проверка: golden-кейсы «операция исключена из документа» и «пустая причина даёт ошибку компиляции»
- [x] 2.3 Генерация OpenAPI-документа с удалением `@noFuzz`-операций. Проверка: golden-кейс с двумя операциями, одна исключена
- [x] 2.4 Вывод links из id-scalar'ов: производители по ответам 2xx (с массивами), потребители по телу и query, links на ответ производителя. Проверка: golden-кейсы «объект», «массив в ответе», «id в query», «новый тип id без разметки»
- [x] 2.5 Опция вывода в `typespec/tspconfig.yaml` (`e2e/openapi/openapi.json`), скрипт `generate:fuzz` в `typespec/package.json`, задача `generate:fuzz` в `mise.toml`, включённая в `mise run generate`. Проверка: `mise run generate` создаёт файл, повторный запуск не даёт диффа
- [x] 2.6 Описать эмиттер, `@noFuzz` и links в `typespec/README.md` (структура, команды, раздел про фаззер). Проверка: команды из README выполняются как написано

## 3. Спека

- [x] 3.1 Добавить в `main.tsp` модель `Unauthorized` (401, `text/plain`) и `| Unauthorized` ко всем операциям без `@useAuth(NoAuth)`. Проверка: `mise run generate` не меняет `server/.../api/generated/`, `crm/web/.../generated/` и `cabinet/web/.../generated/`. Если меняет, поправить ktor- и zod-эмиттер с golden-кейсом и добиться отсутствия диффа
- [x] 3.2 Расставить `@noFuzz` с причинами по первичному списку из design.md, решение 3. Проверка: этих операций нет в `e2e/openapi/openapi.json`
- [x] 3.3 Добавить `e2e/openapi/` в сверку `.github/workflows/contracts.yml`. Проверка: локально изменить спеку без перегенерации и убедиться, что шаг сверки падает

## 4. Прогон Crm на стенде

- [x] 4.1 `e2e/fuzz/prepare.spec.ts` (свой конфиг `prepare.config.ts`): регистрирует организацию через `support/` и пишет `e2e/fuzz/.run/fuzz.env`. Добавить `.run/` в `.gitignore`. Проверка: `npm run check` в `e2e/`, файл появляется после запуска в контейнере Playwright
- [x] 4.2 `e2e/fuzz/hooks.py`: провайдер EmployeeJwt (login по `FUZZ_*`, обновление каждые 5 мин). `e2e/fuzz/schemathesis.toml`: base URL, TLS без проверки, фиксированный seed, проверки из design.md (решение 5), фильтр «всё, кроме `/api/client-app/`», отчёты в `e2e/fuzz-report/`. Проверка: прогон на поднятом через `--keep` стенде проходит фазу аутентификации без массовых 401
- [x] 4.3 Сервис `schemathesis` в `e2e/stand/docker-compose.e2e.yaml` (профиль `test`, точная версия образа). `run.sh`: этапы UI и fuzz, флаги `--only-ui`, `--only-fuzz`, `--explore` (случайный seed, печать seed), ненулевой код при падении любого этапа, `e2e-fuzz-report/` в выводе при падении. Проверка: каждый флаг запускает только свой этап, стенд поднимается один раз
- [x] 4.4 Первый полный прогон Crm. Падения сгруппированы по причинам и записаны в design.md («Находки первого прогона»); исправления сервера и спеки — отдельным изменением (решение пользователя). Проверка: прогон проходит до конца и выдаёт отчёт `e2e/fuzz-report/crm/index.html`
- [x] 4.5 Обновить `e2e/README.md` (устройство стенда, команды, флаги, как читать отчёт фаззера, как закреплять находки `--explore`) и `openspec/specs/end-to-end-testing` через дельту этого изменения. Проверка: `npm run check` в `e2e/`

## 5. Прогон Cabinet

- [x] 5.1 Расширить `prepare.ts`: `enableCabinet`, клиент с телефоном и подключённым доступом, телефон в credentials. Проверка: вход `client-app/auth/mobile/login` по этому телефону проходит на стенде с `CLIENT_APP_FAKE_CALL_CHECK`
- [x] 5.2 Провайдер ClientJwt в `hooks.py` (ротация refresh-токена) и второй запуск Schemathesis с фильтром `/api/client-app/` в `run.sh`. Проверка: операции кабинета проходят авторизацию (нет «Authentication failed», кроме refresh-эндпоинтов со случайным токеном), отчёт `e2e/fuzz-report/cabinet/index.html`; падения — в design.md

## 6. Итоговая проверка

- [x] 6.1 Полный `mise run e2e` без флагов: UI-смоук зелёный, оба контура фаззера доходят до конца и падают только на находках из design.md. Плюс обязательные проверки CLAUDE.md для затронутых частей (`mise run typespec-test`, `mise run generate` без диффа, `npm run check` в `e2e/`, `./gradlew build` в `server/`, если сервер менялся)

## Workflow follow-up

- После ревью и мержа архивировать изменение и проверить, что `openspec/specs/end-to-end-testing/spec.md` содержит новые требования.
- Отдельным изменением исправить находки фаззера из design.md («Находки первого прогона»), чтобы прогон стал зелёным.
- Отдельным изменением спланировать второй слой: сценарии golden master и управляемые часы стенда.
