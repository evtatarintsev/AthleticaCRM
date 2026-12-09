# Tasks

## 1. Замер до изменений

- [x] 1.1 Поднять отдельную базу с `admin org seed --size=large --seed=1` и снять `EXPLAIN (ANALYZE, BUFFERS)` основного SQL списка для трёх случаев: страница без фильтров (`LIMIT 50 OFFSET 500`), поиск по имени, `hasDebt`; в generic и custom плане. Готово, когда время каждого подзапроса (баланс, `unpaid_sessions`, абонементы, группы, контакты) и `BAL_CTE` записано в `design.md` («Замер»)

## 2. Схема и запись баланса

- [x] 2.1 Миграция `server/migrations/0003_client_balance.sql`: `clients.balance numeric(18,2) NOT NULL DEFAULT 0`, `COMMENT ON COLUMN` «только для чтения, пишет только `Ledger::record`», заполнение из проводок `advance`/`receivable`. Проверка: `cargo nextest run -p athletica-core` (шаблон тестовой базы пересоздаётся) и `SELECT` на dev-базе: колонка равна `-SUM` проводок у всех клиентов
- [x] 2.2 `Ledger::record` после вставки проводок обновляет `clients.balance` по `client_id` счетов `advance`/`receivable` транзакции (в порядке `client_id`), с doc-комментарием о единственной точке записи. Проверка: DB-тест в `domain::ledger` — продажа, оплата авансом, зачисление, сторно; после каждого шага `clients.balance` равен `-SUM` проводок клиента
- [x] 2.3 DB-тест: отклонённая транзакция (повторное сторно) и откат транзакции команды не меняют `clients.balance`
- [x] 2.4 Убедиться, что агрегат `Client`, импорт клиентов и демо-данные не пишут `balance` (явные списки колонок в `INSERT`/`UPDATE`). Проверка: DB-тест — у клиента с ненулевым балансом сохранение после переименования оставляет баланс прежним

## 3. Единственная точка записи

- [x] 3.1 Перевести тестовые помощники `advance` из `read::clients` и `read::groups` на домен: тесты баланса и долга переезжают в `server` и готовят данные через `Ledger::record` / `FinanceFixture`. Проверка: `grep -rn "INSERT INTO ledger_" server/crates/read` пуст, перенесённые тесты зелёные
- [x] 3.2 Задача `mise run check-ledger-writes` в `mise.toml` (входит в `check`): запрет `INSERT`/`UPDATE`/`DELETE` по `ledger_postings`, `ledger_transactions`, `ledger_accounts` и записи `clients.balance` вне `server/crates/domain/src/ledger/` и `server/migrations/`. Проверка: задача проходит на чистом дереве и падает на временно добавленном `UPDATE clients SET balance` в другом модуле
- [x] 3.3 Описать правило в `CLAUDE.md` (обязательные проверки; исключение из «материализованных проекций нет»: `clients.balance` только для чтения, пишет только главная книга) и в `docs/ledger.md`. Проверка: ревью текста

## 4. Чтение хранимого баланса

- [x] 4.1 `read::clients`: список читает `c.balance`; удалить `BAL_CTE`, `CLIENT_BALANCE_SQL`, `needs_all_balances`, `balance_cte`; фильтр «должники» — `c.balance < 0`, сортировка — по `c.balance`. Проверка: существующие тесты списка (`has_debt`, сортировка по балансу) зелёные
- [x] 4.2 Карточка клиента (`read::clients`), состав группы (`read::groups`), кабинет (`read::clientapp`) читают `c.balance` вместо суммы проводок. Проверка: их DB-тесты зелёные; `grep -n "kind IN ('advance', 'receivable')" server/crates/read` остаётся только там, где нужен баланс на дату или история
- [x] 4.3 Индекс `(org_id, balance)` — только если замер (1.1, повтор после 4.1) покажет, что он нужен `hasDebt` или сортировке; иначе записать в `design.md`, что не нужен

## 5. Generic plan списка

- [x] 5.1 Основной SQL страницы списка выполняется без кэширования подготовленного выражения (`.persistent(false)`) либо собирается без условий `$x IS NULL OR …` — по замеру из 1.1. Проверка: `EXPLAIN` в режиме `force_generic_plan` больше не отличается от custom, тесты списка зелёные

## 6. Проверка целиком

- [ ] 6.1 Повторить замер из 1.1 и смешанное чтение k6 при 50/200 VU; результаты «до/после» записать в `design.md` и в issue #419. Цель — база перестаёт быть узким местом на ~160 RPS; если основное время теперь `unpaid_sessions`, завести отдельную задачу
- [ ] 6.2 `mise run check` с `TEST_DATABASE_URL` зелёный; e2e-сценарии денег (`e2e/scenarios/money/`) проходят в `mise run e2e`
