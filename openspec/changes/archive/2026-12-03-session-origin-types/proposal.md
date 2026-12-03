# Proposal

## Why

Issue #111: инварианты занятия не выражены в типах. Статусная часть уже решена (sealed `Session` →
`ScheduledSession` / `CompletedSession` / `CancelledSession`). Осталось происхождение: в домене три
взаимозависимых поля `originSlotId` / `originDate` / `isManual`, представимо «слот без даты» и наоборот,
а в БД согласованность пары колонок ничем не защищена. Кроме того, `SessionDetailResponse.status`
в спеке API остался строкой, хотя остальные модели занятий уже используют `SessionStatus`.

## What Changes

- Ограничение БД: `origin_slot_id` и `origin_date` у занятия либо обе заданы, либо обе пусты.
- Из доменной модели занятия удаляются `originSlotId`, `originDate`, `isManual`: в `main` их никто не
  читает, read-слой берёт происхождение прямо из SQL. Отдельный тип `SessionOrigin` не вводится —
  появится вместе с первым доменным потребителем.
- `SessionDetailResponse.status`: `string` → `SessionStatus`; перегенерация моделей сервера и
  zod-контрактов `crm/web` (в контрактах `cabinet/web` этой модели нет).

Сознательно не меняется (решения по открытым вопросам issue):
- `isRescheduled` у ручного занятия остаётся как есть: флаг безвреден, оба потребителя
  (`UntouchedSessions`, «перенесено с») смотрят только на занятия из расписания.
- `completedAt` / `cancelledAt` в домен не выносятся: колонки пишутся, но читателя нет.
- `UntouchedSessions.predicate` остаётся единственным определением «нетронутости»; парного
  Kotlin-правила нет, тест согласованности не нужен.

## Capabilities

### New Capabilities

### Modified Capabilities
- `session-generation`: добавляется требование согласованности происхождения занятия (слот и дата
  происхождения существуют только вместе).

## Impact

- `server/src/main/resources/db/changelog/` — новая миграция с CHECK.
- `server/.../domain/sessions/` — `Session.kt` (`SessionData`), `DbSession.kt`, `DbSessions.kt`.
- `typespec/main.tsp` — `SessionDetailResponse.status`; сгенерированные `server/.../api/generated/`,
  `crm/web/src/api/generated/`.
- `server/.../read/sessions/DbSessionDetailView.kt` — маппинг статуса в enum.
- Тесты: `ScheduleSchemaTest` (новый CHECK), `DbSessionDetailViewTest` (статус); фикстуры уже пишут слот и дату парой.
- Продакшена нет — чистка существующих строк не требуется.
