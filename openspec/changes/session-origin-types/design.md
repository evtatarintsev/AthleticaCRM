# Design

## Context

См. proposal.md — Why. Состояние кода на момент change:

- `SessionData` (`domain/sessions/Session.kt`) содержит `originSlotId: SlotId?`, `originDate: LocalDate?`
  и выводимый `isManual`. Заполняет их только `DbSessions` (`SessionRow`), в `main` их не читает никто:
  read-слой берёт происхождение из SQL (`SessionSql.IS_MANUAL`, `RESCHEDULED_FROM`,
  `DbClientAppScheduleView`), аудит создания пишет `isManual = true` константой.
- Пара колонок `origin_slot_id` / `origin_date` пишется согласованно в двух местах: вставка сверкой
  (`DbScheduleSync`) и открепление при удалении версии слота (`DbGroupSchedule.dropVersion`,
  обнуляет обе). Ограничения в БД нет.
- `SessionDetailResponse.status: string`; `DbSessionDetailView` отдаёт `s.status::text` как есть —
  то есть в нижнем регистре (`scheduled`), тогда как `SessionStatus` в спеке — `SCHEDULED` и т. д.
  Остальные проекции приводят значение через `SessionStatus.valueOf(asString("status").uppercase())`.

## Goals / Non-Goals

**Goals:**
- Несогласованная пара колонок происхождения непредставима в БД.
- В доменной модели занятия нет полей, которые допускают недопустимые комбинации и никем не читаются.
- `SessionDetailResponse.status` типизирован тем же enum, что и прочие модели занятий.

**Non-Goals:**
- Тип `SessionOrigin` в домене.
- Изменение семантики `is_rescheduled`, вынос `completedAt` / `cancelledAt` в состояния.
- Изменения `UntouchedSessions.predicate`.

## Decisions

### Удалить поля происхождения из домена, а не вводить `SessionOrigin`
Альтернатива из issue — `sealed interface SessionOrigin { Manual; Schedule(slotId, date) }`. Отклонена:
у типа нет ни одного доменного потребителя, это модель «на будущее». Удаление делает недопустимое
состояние непредставимым так же надёжно — поля просто нет. Когда домену понадобится происхождение
(например, правило переноса), `SessionOrigin` вводится вместе с этим правилом; маппинг строки в одном
месте `DbSessions` остаётся тривиальным.

### Согласованность — CHECK в БД
`CHECK ((origin_slot_id IS NULL) = (origin_date IS NULL))` новой Liquibase-миграцией. Имя
ограничения — `sessions_origin_consistent`. Перемапливать его в доменную ошибку не нужно: оба
пишущих места уже согласованы, нарушение — программная ошибка (500). Чистка данных не нужна —
продакшена нет.

### Статус в `SessionDetailResponse` — через enum с `uppercase()`
В спеке `status: SessionStatus`; в `DbSessionDetailView` — тот же приём, что в соседних проекциях:
`SessionStatus.valueOf(row.asString("status").uppercase())`. Значение в ответе меняется с
`scheduled` на `SCHEDULED`. Веб-клиент CRM получает `SessionDetailResponse` только как ответ
`/sessions/create` и поле `status` не читает (карточка занятия строится из журнала); после
перегенерации zod-схема отклоняет нижний регистр, поэтому мок в `SchedulePage.test.tsx` переведён
на `SCHEDULED`.

## Risks / Trade-offs

- [Тест или фикстура вставляет только одну из колонок] → `ScheduleFixture.insertSession` выводит
  `originDate` из `originSlotId`; прогон `./gradlew build` выявит остальные места.
- [Внешний потребитель `/sessions/detail` сравнивает статус с нижним регистром] → в репозитории
  таких нет (CRM, кабинет, e2e); проверяется grep-ом перед сменой.

## Migration Plan

Одна миграция, применяется Liquibase при старте. Откат — `DROP CONSTRAINT sessions_origin_consistent`.
