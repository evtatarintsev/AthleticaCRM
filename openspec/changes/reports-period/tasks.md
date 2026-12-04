# Tasks

## 1. Спека API

- [ ] 1.1 В `typespec/main.tsp` оставить в `ReportFilter` только `from?`, `to?` (`LocalDate | null`) и `branchId?`; удалить `ReportPeriodKind` и `ReportCompareMode` (design §1). Проверка: `mise run generate` проходит, в `server/.../api/generated/` и `crm/web/src/api/generated/` нет `ReportPeriodKind`/`ReportCompareMode`.

## 2. Сервер: период и прошлый период

- [ ] 2.1 В `core/reports/ReportPeriods.kt` переименовать `CustomPeriod` в `ReportPeriod`, заменить `ReportPeriods.of(filter, today)` на `of(from, to, today)` с прошлым периодом «те же числа месяцем раньше» и `LocalDate.monthBefore()` (последний день → последний день прошлого месяца, design §2); обновить вызов в `ReportsRoutes.kt`. Проверка: `./gradlew compileKotlin` в `server/`.
- [ ] 2.2 Переписать `ReportPeriodsTest` под сценарии спеки `reports` («Те же числа», «Весь месяц — со всем прошлым», «Весь март — со всем февралём», високосный февраль, «Числа нет в прошлом месяце», «Граница года», «Период длиннее месяца», один день 30 сентября → 31 августа) и проверки `REPORT_PERIOD_INVALID` (нет даты, начало позже конца, будущее, 366/367 дней). Проверка: `./gradlew test --tests "*ReportPeriodsTest"`.
- [ ] 2.3 Обновить `ReportsRoutesTest` под новый `ReportFilter` (запрос без дат → `REPORT_PERIOD_INVALID`, даты периода и прошлого периода в ответе). Проверка: `./gradlew test --tests "*ReportsRoutesTest"`, затем `./gradlew build ktlintFormat` и `mise run check-clock` из корня.

## 3. Веб: адрес страницы и период по умолчанию

- [ ] 3.1 В `crm/web/src/reports/reportSearch.ts` убрать `period` и `compare`; добавить `reportPeriod(search, today)` (валидные даты адреса или 1-е число … today) и `reportFilter(search, today)`; переименовать `isCustomPeriodValid` в `isPeriodValid` с проверкой `to <= today` (design §3). Передать `today` (`todayLocalDate(orgInfo.timezone)`) в `ReportsPage`, `ReportPage`/`ReportScreen`, `ReportsTable`. Проверка: `reportSearch.test.ts` покрывает сценарии «Испорченный адрес», «Дата в будущем в адресе», адрес без дат, 1-е число месяца (один день).
- [ ] 3.2 Заменить ручной `formatRange` в `reportFormat.ts` на `Intl.DateTimeFormat#formatRange` с годом (design §5). Проверка: `reportFormat.test.ts` — «1–27 октября 2026 г.», диапазон через месяц и через год, `en`.

## 4. Веб: календарь

- [ ] 4.1 Добавить `@radix-ui/react-popover` и обёртку `components/ui/popover.tsx` в стиле соседних компонентов. Проверка: `npm install` и `npm run check` в `crm/web/`.
- [ ] 4.2 Сделать `reports/PeriodCalendar.tsx`: кнопка с датами периода, поповер с сеткой месяца (понедельник первым), стрелки ‹ ›, списки месяца и года (текущий и пять предыдущих), выбор двумя нажатиями с перестановкой, недоступные будущие дни, подсказка и выключенная «Показать» при > 366 днях, «Показать» вызывает `onApply`, Esc и клик мимо закрывают без изменений, ширина `min(20rem, 100vw - 2rem)` (design §4). Проверка: `PeriodCalendar.test.tsx` — сценарии «Выбор периода», «Один день», «Закрытие без изменений», «Будущий день», «Слишком длинный период».
- [ ] 4.3 В `ReportFilters.tsx` заменить список периода, поля дат и «Сравнить с» на `PeriodCalendar`; удалить строки `reports.period.*` (кроме `label`, если нужен как `aria-label`), `reports.compare.*`, `reports.from`/`to` из `ru.ts`/`en.ts`. Проверка: `ReportsPage.test.tsx` — выбор дат в календаре пишет `from`/`to` в адрес и перестраивает запрос; переход на отчёт и «← Все отчёты» сохраняют даты.

## 5. Веб: подписи сравнения

- [ ] 5.1 Добавить в `ru.ts`/`en.ts` строки `reports.base.was` («за {range} было {value}») и `reports.change.toBase` («к прошлому периоду»); использовать их в шапке отчёта и плитках `ReportScreen`/`ReportCard`, где показывается прошлый период. Проверка: `ReportScreen.test.tsx`/`ReportCard.test.tsx` — подпись с датами прошлого периода, нет «к <месяцу>».
- [ ] 5.2 Прогнать `npm run format` и `npm run check` в `crm/web/`; открыть `/reports` в превью (десктоп и 375 px) и сверить календарь с `mockups/reports.html`. Проверка: `check` зелёный, на 375 px календарь без горизонтальной прокрутки.

## 6. Справка

- [ ] 6.1 Добавить статью об отчётах `server/src/main/resources/help/ru/reports.md` и `help/en/reports.md` (выбор периода в календаре, период по умолчанию, правило «те же числа месяцем раньше» с примерами конца месяца) и её место в `index.json` обоих языков. Проверка: `./gradlew build` в `server/` (тесты справки) и статья открывается в разделе помощи.

## 7. E2E

- [ ] 7.1 В `e2e/scenarios/money/exports.spec.ts` (`M22`) отправлять фильтр `{ from, to }` без `period`; добавить негативный путь «запрос без даты конца → `REPORT_PERIOD_INVALID`»; обновить строку `M22` в `e2e/SCENARIOS.md`. Проверка: `npm run format` и `npm run check` в `e2e/`.
- [ ] 7.2 Перезаписать снимки `M22` (прошлый период 1–28 февраля стал 1 декабря – 31 января): `mise run e2e -- --only-scenarios --update-snapshots`, причину указать в коммите. Проверка: повторный `mise run e2e -- --only-scenarios` зелёный.

## Workflow follow-up

- В PR 332–340 (`reports-revenue`, `reports-sales` и др.) заменить «к сентябрю», «в сентябре было» на `reports.base.was` / `reports.change.toBase` и перейти на новый `ReportFilter` — в том PR, который сливается позже этого.
- Архивировать изменение после ревью и проверить, что `reports` и `web-client/reports` в `openspec/specs/` обновились.
