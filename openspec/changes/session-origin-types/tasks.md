# Tasks

## 1. Согласованность происхождения в БД

- [ ] 1.1 Добавить миграцию `0097-sessions-origin-consistent.sql` с `CHECK ((origin_slot_id IS NULL) = (origin_date IS NULL))` (имя `sessions_origin_consistent`) (подхватывается `includeAll`); проверить — сервер поднимает схему в тестах
- [ ] 1.2 Добавить в `ScheduleSchemaTest` тесты: вставка слота без даты и даты без слота падает с `ConstraintViolation("sessions_origin_consistent")`; удаление версии слота с тронутым занятием оставляет его с обеими колонками `NULL`; проверить — `./gradlew test --tests "*ScheduleSchemaTest"` зелёный

## 2. Поля происхождения уходят из домена

- [ ] 2.1 Удалить `originSlotId`, `originDate`, `isManual` из `SessionData`, `DbSession`, `SessionRow` и SELECT-ов `DbSessions`; проверить — `./gradlew compileKotlin compileTestKotlin` проходит, grep `originSlotId|originDate|isManual` по `Session.kt`, `DbSession.kt`, `DbSessions.kt` пуст (поле `isManual` в снимке аудита `AuditSessions` остаётся)
- [ ] 2.2 Поправить тесты, если какие-то из них читали эти поля у доменного `Session`; проверить — `./gradlew test` зелёный

## 3. Статус в `SessionDetailResponse`

- [ ] 3.1 Убедиться grep-ом по `crm/web`, `cabinet/web`, `e2e`, что ответ `/sessions/detail` нигде не сравнивается со статусом в нижнем регистре
- [ ] 3.2 В `typespec/main.tsp` заменить `SessionDetailResponse.status: string` на `SessionStatus`, выполнить `mise run generate` и закоммитить сгенерированные `server/.../api/generated/`, `crm/web/src/api/generated/`, `cabinet/web/src/api/generated/`; проверить — `git diff` сгенерированного затрагивает только это поле
- [ ] 3.3 В `DbSessionDetailView` маппить статус через `SessionStatus.valueOf(row.asString("status").uppercase())` и проверить в тесте детали занятия, что статус возвращается как `SessionStatus.SCHEDULED` / `CANCELLED`; проверить — тест зелёный

## 4. Проверки

- [ ] 4.1 В `server/` выполнить `./gradlew build` и `./gradlew ktlintFormat` — без ошибок и изменений
- [ ] 4.2 В `crm/web/` и `cabinet/web/` выполнить `npm run format` и `npm run check` — зелёные
- [ ] 4.3 `mise run typespec-test` и повторный `mise run generate` не дают диффа

## Workflow follow-up

- Архивировать change после ревью и мержа реализации.
