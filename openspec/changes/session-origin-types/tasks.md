# Tasks

## 1. Согласованность происхождения в БД

- [x] 1.1 Добавить миграцию `0097-sessions-origin-consistent.sql` с `CHECK ((origin_slot_id IS NULL) = (origin_date IS NULL))` (имя `sessions_origin_consistent`) (подхватывается `includeAll`); проверить — сервер поднимает схему в тестах
- [x] 1.2 Добавить в `ScheduleSchemaTest` тесты: вставка слота без даты и даты без слота падает с `ConstraintViolation("sessions_origin_consistent")`; удаление версии слота с тронутым занятием оставляет его с обеими колонками `NULL` (уже покрыто `DbScheduleSyncTest` «удаление ещё не вступившей в силу версии с ручной правкой проходит» — с CHECK открепление одной колонки уронило бы его); проверить — `./gradlew test --tests "*ScheduleSchemaTest"` зелёный

## 2. Поля происхождения уходят из домена

- [x] 2.1 Удалить `originSlotId`, `originDate`, `isManual` из `SessionData`, `DbSession`, `SessionRow` и SELECT-ов `DbSessions`; проверить — `./gradlew compileKotlin compileTestKotlin` проходит, grep `originSlotId|originDate|isManual` по `Session.kt`, `DbSession.kt`, `DbSessions.kt` пуст (поле `isManual` в снимке аудита `AuditSessions` остаётся)
- [x] 2.2 Поправить тесты, если какие-то из них читали эти поля у доменного `Session`; проверить — `./gradlew test` зелёный

## 3. Статус в `SessionDetailResponse`

- [x] 3.1 Убедиться grep-ом по `crm/web`, `cabinet/web`, `e2e`, что ответ `/sessions/detail` нигде не сравнивается со статусом в нижнем регистре
- [x] 3.2 В `typespec/main.tsp` заменить `SessionDetailResponse.status: string` на `SessionStatus`, выполнить `mise run generate` и закоммитить сгенерированные `server/.../api/generated/`, `crm/web/src/api/generated/` (в контрактах `cabinet/web` модели нет, они не меняются); проверить — `git diff` сгенерированного затрагивает только это поле
- [x] 3.3 В `DbSessionDetailView` маппить статус через `SessionStatus.valueOf(row.asString("status").uppercase())` и проверить в `read/sessions/DbSessionDetailViewTest`, что статус возвращается как `SessionStatus.SCHEDULED` / `CANCELLED`; проверить — тест зелёный

## 4. Проверки

- [x] 4.1 В `server/` выполнить `./gradlew build` и `./gradlew ktlintFormat` — без ошибок и изменений
- [x] 4.2 В `crm/web/` и `cabinet/web/` выполнить `npm run format` и `npm run check` — зелёные
- [x] 4.3 `mise run typespec-test` и повторный `mise run generate` не дают диффа

## Workflow follow-up

- Архивировать change после ревью и мержа реализации.
