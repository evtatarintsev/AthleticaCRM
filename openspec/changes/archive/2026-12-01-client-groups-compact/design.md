# Design

## Context

Блок «Группы» — `web/src/clients/ClientGroupsSection.tsx`. Сейчас он грузит `groups/detail` на каждую
группу (дисциплины и расписание) и `schedule/list` через `clientUpcomingQuery` (ближайшее занятие).
`ClientGroup` в `clients/detail` содержит только `id` и `name`.

## Goals / Non-Goals

**Goals:** строка группы — название-ссылка, дисциплины, крестик.

**Non-Goals:** менять API; трогать панель «Занятия» и `clientUpcomingQuery`, которыми она пользуется.

## Decisions

- Дисциплины по-прежнему берутся из `groups/detail`: в `ClientGroup` их нет, а proposal исключает
  изменения сервера и API. Альтернатива — добавить дисциплины в `ClientGroup` и убрать запросы деталей —
  отложена: это изменение контракта ради экономии N запросов на карточку.
- Запрос `schedule/list` из блока убирается целиком: ближайшее занятие больше не показывается.

## Risks / Trade-offs

- [По-прежнему N запросов `groups/detail` на карточку] → у клиента обычно 1–3 группы; при росте —
  дисциплины в `ClientGroup`.
