## 1. Блок «Группы» в карточке клиента

- [x] 1.1 Убрать из строки группы в `ClientGroupsSection.tsx` расписание (день, время, зал) и ближайшее занятие вместе с запросом `clientUpcomingQuery`
- [x] 1.2 Удалить неиспользуемые строки i18n (`clientOverview.noUpcoming`, `clientOverview.nearest` и прочие, если больше нигде не нужны) из `ru.ts` и `en.ts`
- [x] 1.3 Заменить тест расписания в `ClientGroupsSection.test.tsx` тестом: в строке название-ссылка и дисциплина, нет расписания и ближайшего занятия, `schedule/list` не запрашивается
- [x] 1.4 Прогнать `npm run format` и `npm run check` в `web/`
