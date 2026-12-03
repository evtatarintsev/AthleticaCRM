# Design

## Context

- `typespec/main.tsp` описывает 235 операций в двух namespace: `Crm` (`@useAuth(EmployeeJwt)`) и `Cabinet` (`@useAuth(ClientJwt)`). У части операций стоит `@useAuth(NoAuth)`. Все операции объявляют `BadRequest` (400 + `ErrorResponse`), 401 не объявлен нигде.
- В спеке 30 идентификаторов вида `scalar XxxId extends Uuid`. Path-параметров нет: id передаются в теле POST или в query GET.
- Эмиттеры собственные (`typespec/emitters/{ktor,zod}`): npm workspaces, golden-тесты `test/cases/<кейс>/main.tsp → expected/`. Декоратор `@kotlinType` объявлен библиотекой ktor-эмиттера. Это готовый образец для своего декоратора.
- Обе схемы аутентификации принимают `Authorization: Bearer`. Токен сотрудника отдают `auth/sign-up` и `auth/login` (`LoginResponse.accessToken`), токен клиента отдаёт `client-app/auth/mobile/login`. Access-токены живут 15 минут, и через env это не настраивается.
- Сервер отвечает 401 телом `text/plain` «Token expired or invalid», а не `ErrorResponse`.
- Стенд: `e2e/stand/run.sh` поднимает прод-compose с оверлеем, Playwright работает контейнером профиля `test`. Для входа в кабинет на стенде есть `CLIENT_APP_FAKE_CALL_CHECK` и `support/db.ts` (`enableCabinet`).

## Goals / Non-Goals

**Goals:**
- Документ для фаззера целиком выводится из спеки: и операции, и связи между ними, и исключения.
- Подключение фаззера не меняет сгенерированный код сервера и клиентов.

**Non-Goals:**
- Не проверяем значения ответов, то есть бизнес-поведение (второй слой, отдельное изменение).
- Не запускаем фаззер в CI.
- Не пишем свой генератор тестов, данных или shrinking.

## Decisions

### 1. Третий эмиттер `typespec/emitters/fuzz`, а не стандартный openapi3 с постобработкой

Эмиттер строит OpenAPI-документ через программный API `@typespec/openapi3` (`getOpenAPI3`), затем удаляет операции с `@noFuzz` и дописывает links. Декоратор объявляет библиотека этого же эмиттера, так же как `@kotlinType` у ktor. Вывод пишется в `e2e/openapi/openapi.json`.

- *Альтернатива:* `tsp compile --emit @typespec/openapi3` плюс отдельный node-скрипт для постобработки. Отвергнута: декоратору всё равно нужна библиотека TypeSpec, а скрипту, работающему по JSON, пришлось бы угадывать id по `$ref`.
- Если `getOpenAPI3` окажется недоступен или неудобен, эмиттер вызывает `@typespec/openapi3` как обычный эмиттер во временный каталог и читает результат. Логика links в этом случае не меняется (см. решение 2).
- *Проверено (задача 1.1):* `@typespec/openapi3` 1.18.0 экспортирует `getOpenAPI3(program, options)`. Для `main.tsp` получается один документ: 234 пути, схемы безопасности `EmployeeJwt` и `ClientJwt` (http bearer), id-scalar'ы выходят отдельными компонентами (`ClientId`). Запасной путь не нужен.

### 2. Links выводятся из программы TypeSpec, а не из OpenAPI

Для каждой операции эмиттер обходит типы ответа и запроса в программе TypeSpec и собирает пути (JSON pointer) до полей, тип которых — id-scalar (`extends Uuid`, кроме самого `Uuid`).
- *Производитель* `XxxId`: операция, у которой в ответе 2xx есть поле `XxxId` (для массивов берётся первый элемент: `#/items/0/id`).
- *Потребитель*: операция, у которой поле `XxxId` есть в теле запроса или в query.
- Для каждой пары «производитель → потребитель» к ответу 2xx производителя добавляется link с `requestBody` или `parameters` и runtime expression `$response.body#/…`.

Типы известны точно, поэтому не нужна ни эвристика по именам полей, ни проверка того, как openapi3 печатает scalar'ы. Риск, который вынесен в первую задачу, — насколько полно Schemathesis поддерживает `requestBody` в links (см. «Риски»).

Ограничение числа links. Самый частый производитель (`ClientId`) может породить десятки пар. Links ставятся от каждого производителя ко всем потребителям, и глубину цепочек ограничивает конфигурация фаззера, а не документ.

### 3. Декоратор `@noFuzz(reason: valueof string)`

Принят вместо `@fuzz(false, "…")`: обязательная причина выражается сигнатурой, и булев флаг не нужен. Если строка пустая, эмиттер выдаёт диагностику-ошибку. Декоратор ставится на операцию или interface. Первичный список: выход из системы, смена и сброс пароля, отзыв сессий, блокировка или удаление текущего сотрудника, ЮKassa (`checkout`, `payments`), AI-помощник (`assistant/*`), отправка SMS и Telegram, Telegram Gateway. Окончательный список определяет первый прогон: операция, которая ломает прогон по причине вне спеки, получает `@noFuzz` с этой причиной.

ktor- и zod-эмиттеры декоратор игнорируют. `main.tsp` импортирует библиотеку fuzz-эмиттера, поэтому для `generate:server` и `generate:clients` ничего не меняется, кроме того, что пакет должен быть собран.

### 4. 401 описывается в спеке как есть

```tsp
@error model Unauthorized {
  @statusCode statusCode: 401;
  @header contentType: "text/plain";
  @body body: string;
}
```

`| Unauthorized` добавляется к каждой операции без `@useAuth(NoAuth)` механической правкой `main.tsp`. Тело ответа соответствует реальности (`text/plain`), а не желаемому `ErrorResponse`. Менять формат ответа сервера — отдельное решение, вне этого изменения.

- *Альтернатива:* fuzz-эмиттер сам добавляет 401 к защищённым операциям. Отвергнута: клиенты и сервер должны видеть в спеке ту же правду, что и фаззер.
- Как ktor и zod обрабатывают второй `@error`-вариант, проверяется перегенерацией. Ожидается, что сгенерированный код не изменится. Если изменится, эмиттер правится в этом же изменении, чтобы игнорировать ответы-ошибки, кроме `BadRequest`.

### 5. Schemathesis — сервис стенда, учётные данные готовит node-скрипт

- Сервис `schemathesis` в `e2e/stand/docker-compose.e2e.yaml`, профиль `test`, образ `schemathesis/schemathesis:<точная версия>`. Монтирует `e2e/openapi/` и `e2e/fuzz/`. Base URL — `https://app.e2e.test`, проверка TLS выключена (самоподписанный сертификат стенда).
- Подготовка: `e2e/fuzz/prepare.spec.ts` запускается в контейнере Playwright со своим конфигом (`fuzz/prepare.config.ts`) и переиспользует `support/` (регистрация организации, на втором этапе `enableCabinet` и клиент с доступом). Он пишет `e2e/fuzz/.run/fuzz.env` с переменными `FUZZ_*`, а compose передаёт их сервису `schemathesis` (`env_file`, `required: false`). Каталог в `.gitignore`.
- Аутентификация: Python-хук `e2e/fuzz/hooks.py` (подключается `SCHEMATHESIS_HOOKS`) с двумя провайдерами. Провайдер сотрудника входит через `POST /api/auth/login` (`username`, `password`, `branchId` из `FUZZ_*`). Провайдер кабинета начинает с `FUZZ_CLIENT_REFRESH_TOKEN` и обновляет пару токенов через `mobile/refresh`: вход звонком одноразовый, а refresh-токен меняется при каждом обновлении (`sessions.rotate`), поэтому текущий хранится в памяти. Оба обновляют токен каждые 5 минут, раньше 15-минутного TTL. Встроенная динамическая аутентификация из конфига (`[auth.dynamic]`) отвергнута: с ней Schemathesis не применяет провайдеры из хуков (проверено), а без хука кабинет не войти.
- Контуры прогоняются отдельными запусками с фильтром операций: Crm — всё, кроме `/api/client-app/`, на `app.e2e.test`; Cabinet — `/api/client-app/` на `clients.e2e.test` (хост кабинета в nginx) со своим провайдером токена. Кабинет идёт первым: контур Crm фаззит `client-app-admin/set-enabled` и `clients/archive` и может отключить кабинет клиенту прогона. Операции `NoAuth` входят в контур своего namespace.
- Проверки: `not_a_server_error`, `response_schema_conformance`, `status_code_conformance`, `content_type_conformance`, а также stateful-фаза по links.
- *Альтернатива:* делать подготовку прямо в Python-хуке. Отвергнута: пришлось бы дублировать `support/db.ts` и регистрацию на Python и тащить драйвер Postgres в образ Schemathesis.

### 6. Детерминизм

`e2e/fuzz/schemathesis.toml` фиксирует `seed` и задаёт число примеров на операцию. Режим `deterministic` не используется: при нём Schemathesis игнорирует seed, а CLI не может выключить его для `--explore`. Два прогона с одним seed дают одинаковую генерацию (проверено). `run.sh --explore` передаёт случайный seed и печатает его. Найденный в таком прогоне вход закрепляется `@opExample` в спеке, если это вход операции, или записью в regression-набор Schemathesis (`e2e/fuzz/regressions/`).

### 7. `void` описан так, как отвечает сервер

openapi3 описывает `void` как 204 без тела, а сервер по соглашению ktor-эмиттера (`void-status: 200`, `void-body: unit`) отвечает 200 и `{}`. У fuzz-эмиттера те же опции, и он переписывает 204 в 200 с `application/json` пустым объектом. Иначе каждая `void`-операция давала бы ложное «Undocumented status code».

### 8. `run.sh`

Флаги `--only-ui`, `--only-fuzz`, `--explore` разбираются вместе с существующим `--keep`, остальные аргументы по-прежнему уходят в Playwright. Порядок этапов: Playwright, затем фаззинг (короткий UI-смоук быстрее находит сломанный стенд). Если упал Playwright, фаззинг всё равно запускается, а код выхода — ненулевой, если упал хотя бы один этап. Отчёт фаззера (JUnit и cassette с воспроизводимыми запросами) кладётся в `e2e/fuzz-report/`.

## Risks / Trade-offs

- [Schemathesis не умеет подставлять в `requestBody` отдельное поле из link, только всё тело] → *снят (задача 1.2).* Schemathesis 4.34.4 на паре `clients/create → clients/edit` с link `requestBody: {"id": "$response.body#/id"}` подставляет id созданного клиента в поле `id` и генерирует остальное тело. Хук не нужен.
- [Проверка `positive_data_acceptance` (ST202) падает на любом бизнес-отказе 400 при валидном по схеме теле, например `UNKNOWN_CUSTOM_FIELD`] → в набор проверок она не входит. Бизнес-правила спека не описывает, это второй слой.
- [Без `Unauthorized` в спеке каждый запрос без токена даёт ST103] → подтверждено задачей 1.2. Решение 4 обязательно.
- [Фаззер мусорит в организации и находит ошибки в старом коде, которые никто не собирался чинить] → это и есть результат. Ошибки чинятся или осознанно уходят в `@noFuzz` с причиной. Каждый прогон работает в новой организации.
- [Долгий прогон] → допустимо: прогон ручной. Число примеров на операцию регулируется конфигом.
- [Детерминированный seed даёт ту же генерацию, но состояние базы между прогонами разное (новая организация, время)] → «тот же вход» гарантируется, «тот же ответ» — нет. Для воспроизведения используется cassette.
- [Фаззер может сломать собственную сессию операцией, не попавшей в `@noFuzz`] → такой сбой виден как массовые 401 после определённой операции. Операция получает `@noFuzz`.
- [Изменение спеки (`Unauthorized`) затронет вывод ktor и zod] → проверка перегенерацией и диффом в той же задаче.

## Находки первого прогона

Прогон 2026-12-03 на стенде (seed 20261203). Исправляются отдельным изменением; до него прогон фаззера красный.

| Причина | Операции |
|---|---|
| Строка длиннее колонки БД (`varchar(255)`/`(50)`): в спеке нет `@maxLength` | 21: `auth/me/update`, `branches/*`, `clients/create`, `custom-fields/save`, `disciplines/*`, `employees/create`, `employees/update`, `employees/roles/*`, `groups/create`, `groups/edit`, `halls/*`, `lead-sources/*`, `org/settings/update` и др. |
| Невалидный часовой пояс → `IllegalTimeZoneException` / Postgres `time zone not recognized` вместо 400 | ~16: `clients/list`, `clients/export`, `clients/create`, `groups/edit`, `groups/roster`, `groups/set-*`, `finance/journal*`, `finance/cash-accounts/save`, `memberships/issue`, `memberships/list`, `memberships/repay-debt`, `reports/table*`, `sales/create`, `sales/detail` |
| `\u0000` в строке: Postgres не хранит NUL | 8: `disciplines/create`, `employees/create`, `groups/create`, `halls/*`, `messaging/triage/chat`, `schedule-widgets/create`, `tasks/update` |
| Ссылка на несуществующую сущность: нарушение FK не переведено в доменную ошибку | `auth/me/update`, `employees/update` (`avatarId`), `clients/create` (`avatarId`), `tasks/create`, `tasks/update` (`clientId`), `clients/notes/add`, `tasks/attach`, `employees/roles/update` |
| Повторный id при создании / дубль ключа | `employees/roles/create`, `tasks/create`, `employees/update` (override) |
| `invalid input syntax for type json` | `channels/delete`, `disciplines/delete`, `halls/delete`, `lead-sources/delete` |
| Переполнение суммы (`numeric field overflow`) | `tariffs/create`, `tariffs/update` |
| Отрицательный `limit`, даты вне диапазона | `tasks/list`, `audit/log` |
| Битый multipart (нет boundary, недопустимые символы в заголовках части) | `upload`, `client-app/medical-certificate/upload` |
| Экспорт отдаёт `text/csv`, спека обещает `application/octet-stream` | `clients/export`, `finance/journal/export`, `reports/table/export` |

Наблюдения без падений: refresh-эндпоинты кабинета отвечают только 401 на случайный токен (ожидаемо); три операции входа кабинета в основном упираются в лимит nginx 429, поэтому их логика за лимитом почти не проверяется.

## Migration Plan

Миграция не нужна: продакшена нет, сервер и клиенты не меняются. Откат — удалить сервис, эмиттер и флаги.

## Open Questions

- Точный список `@noFuzz` определится по первому прогону. Подход от этого не меняется.
- Число примеров на операцию и глубину stateful-цепочек подберём по времени первого полного прогона.
