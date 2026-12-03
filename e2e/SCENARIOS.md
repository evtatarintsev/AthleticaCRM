# Каталог API-сценариев

Мера покрытия регрессионного набора `e2e/scenarios/` (openspec-изменение `regression-suite`, design, решение 8).
Порядок разделов — приоритет: деньги → права и видимость → абонементы со временем → посещаемость и расписание →
кабинет → остальное. Как писать сценарии — `e2e/README.md`, раздел «API-сценарии».

Колонки: **use case** — шаги → ожидаемый эффект; **негатив** — хотя бы один отказ со статусом и кодом ошибки;
**источник** — Kotlin-тесты сервера и пункты `docs/USECASES_CORE.md` (`UC-…`); **спека** — файл сценария;
**статус** — `нет`, `есть`, `баг, исправлен (<коммит>)` или `баг, не исправлен`. Найденный баг чинится отдельным
коммитом до записи снимка, ссылка на коммит — в статусе.

Новый или изменённый use case появляется вместе со строкой здесь и сценарием в `e2e/scenarios/`.

## 1. Деньги

Сценарии — `e2e/scenarios/money/`.

| id  | use case                                                                                                                | негатив                                                                           | источник                                                       | спека                                 | статус                                                             |
| --- | ----------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------- | ------------------------------------------------------------------ |
| M01 | Продажа абонемента без оплаты → долг в балансе клиента, продажа в истории клиента и журнале                             | продажа без права на финансы; клиент другой организации                           | FinanceTest, LedgerTest, UC-2.5                                | `scenarios/money/sales.spec.ts`       | есть                                                               |
| M02 | Продажа с оплатой при создании → баланс 0, приход в кассе                                                               | оплата в архивную кассу                                                           | FinanceTest, UC-2.5                                            | `scenarios/money/sales.spec.ts`       | есть                                                               |
| M03 | Частичная оплата продажи `sales/pay` → долг уменьшился ровно на сумму                                                   | оплата больше долга; нулевая сумма                                                | FinanceTest                                                    | `scenarios/money/sales.spec.ts`       | есть                                                               |
| M04 | Отмена продажи `sales/cancel` → проводки сторнированы, абонемент отозван                                                | повторная отмена                                                                  | FinanceTest, LedgerTest                                        | `scenarios/money/sales.spec.ts`       | есть                                                               |
| M05 | Возврат по продаже `sales/return` → возврат денег, баланс клиента                                                       | возврат больше оплаченного                                                        | FinanceTest                                                    | `scenarios/money/sales.spec.ts`       | есть                                                               |
| M06 | Сторно оплаты `finance/payments/reverse` → долг вернулся                                                                | повторное сторно; оплата другой организации                                       | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M07 | Сторно кассовой операции `finance/operations/reverse` → остаток кассы восстановлен                                      | повторное сторно                                                                  | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M08 | Аванс клиента: пополнение, выплата, корректировка `finance/advance/*` → аванс в балансе                                 | выплата больше остатка; сумма ≤ 0                                                 | FinanceTest, LedgerTest                                        | `scenarios/money/advance.spec.ts`     | есть                                                               |
| M09 | Варианты оплаты клиента `finance/client-payment-options` и история `finance/client-ledger`                              | клиент другой организации                                                         | FinanceTest, FinanceRoutesTest                                 | `scenarios/money/advance.spec.ts`     | есть                                                               |
| M10 | Приход и расход по статье `finance/income`, `finance/expense` → остаток кассы, строка ДДС                               | архивная статья или касса                                                         | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M11 | Перевод между кассами `finance/transfer` → остатки обеих касс                                                           | перевод в ту же кассу                                                             | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M12 | Кассы: создание, переименование, архив, остатки `finance/cash-accounts*`                                                | без права на финансы                                                              | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M13 | Статьи ДДС: создание, архив `finance/cash-articles*`                                                                    | без права на финансы                                                              | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M14 | Журнал операций `finance/journal`: состав, фильтры, порядок                                                             | без права на финансы                                                              | FinanceTest, FinanceRoutesTest                                 | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M15 | ДДС `finance/cash-flow`: суммы по статьям и периодам                                                                    | без права на финансы                                                              | FinanceTest                                                    | `scenarios/money/cash.spec.ts`        | есть                                                               |
| M16 | Неоплаченные занятия и погашение долга `clients/unpaid-sessions`, `memberships/repay-debt` → долг закрыт                | погашение больше остатка; пустой набор; уже погашенное; клиент другой организации | DebtRepaymentTest, DbClientUnpaidSessionsViewTest              | `scenarios/money/debts.spec.ts`       | есть                                                               |
| M17 | Баланс организации `org-balance/detail`, `auth/me`: зачисление пополнения; списание за код входа — в сценариях кабинета | без права `CAN_MANAGE_ORG_BALANCE`                                                | OrgBalanceChargeTest, AuthMePermissionsTest                    | `scenarios/money/org-balance.spec.ts` | баг, исправлен (5a8d999e: баланс видел и пополнял любой сотрудник) |
| M18 | Пополнение баланса организации `payments/initiate` → платёж в ожидании, баланс не изменился                             | сумма ≤ 0; без права `CAN_MANAGE_ORG_BALANCE`                                     | InitiatePaymentTest                                            | `scenarios/money/org-balance.spec.ts` | баг, исправлен (5a8d999e)                                          |
| M19 | Вебхук ЮKassa: неверная подпись — не проведён; верная — проведён; повтор — не задвоен                                   | неверная подпись; неизвестный платёж                                              | CheckoutRouteTest, ConfirmPaymentTest, OrgBalanceReplenishTest | `scenarios/money/org-balance.spec.ts` | есть                                                               |
| M20 | Выгрузка журнала `finance/journal/export` → строки файла                                                                | без права на финансы                                                              | TableExportTest                                                | `scenarios/money/exports.spec.ts`     | есть                                                               |
| M21 | Выгрузка ДДС `finance/cash-flow/export` → строки файла                                                                  | без права на финансы                                                              | TableExportTest                                                | `scenarios/money/exports.spec.ts`     | есть                                                               |
| M22 | Табличный отчёт `reports/table` и выгрузка `reports/table/export`                                                       | неверный период                                                                   | ReportsRoutesTest, ReportPeriodsTest, ReportChangeTest         | `scenarios/money/exports.spec.ts`     | есть (источников показателей пока нет)                             |
| M23 | Выгрузка клиентов `clients/export` CSV и XLSX → строки файла                                                            | без сессии; баланс без права `CAN_VIEW_CLIENT_BALANCE`                            | ClientExportRoutesTest, UC-1.1.5                               | `scenarios/money/exports.spec.ts`     | баг, исправлен (403fb3a4: баланс выгружался без права)             |

## 2. Права и видимость

Сценарии — `e2e/scenarios/access/`.

| id  | use case                                                                                                    | негатив                                                                         | источник                                                               | спека                                 | статус                                                                                                                 |
| --- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- | ---------------------------------------------------------------------- | ------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| P01 | Защищённый эндпоинт без сессии → 401 `text/plain` без тела ошибки                                           | —                                                                               | HttpAuthHeaderTest, JwtCookiesTest                                     | `scenarios/access/no-session.spec.ts` | есть                                                                                                                   |
| P02 | Регистрация организации `auth/sign-up` → владелец, филиал, валюта, письмо подтверждения                     | занятый логин; слабый пароль                                                    | SignUpTest, DbAuthTest                                                 | `scenarios/access/account.spec.ts`    | есть                                                                                                                   |
| P03 | Вход и выход `auth/login`, `auth/logout` → сессия работает, после выхода 401                                | неверный пароль                                                                 | DbAuthTest, AuthSessionsRoutesTest                                     | `scenarios/access/account.spec.ts`    | баг, исправлен (6b0c060f: пустой код ошибки refresh)                                                                   |
| P04 | Обновление токена `auth/refresh-token`                                                                      | завершённая сессия → отказ                                                      | AuthSessionsTest, JwtCookiesTest                                       | `scenarios/access/account.spec.ts`    | баг, исправлен (6b0c060f)                                                                                              |
| P05 | Свои сессии: список, завершение, завершить остальные `auth/sessions*`                                       | завершение чужой сессии                                                         | AuthSessionsRoutesTest, DbSessionListViewTest, UserAgentInfoTest       | `scenarios/access/account.spec.ts`    | есть                                                                                                                   |
| P06 | Подтверждение email `auth/confirm-email`, повторная отправка                                                | неверный или использованный токен                                               | EmailVerificationsTest, EmailConfirmationRoutesTest                    | `scenarios/access/account.spec.ts`    | есть                                                                                                                   |
| P07 | Сброс пароля `auth/forgot-password`, `auth/reset-password` → старый пароль не работает                      | повторное использование токена                                                  | PasswordResetsTest, PasswordResetRoutesTest                            | `scenarios/access/account.spec.ts`    | есть                                                                                                                   |
| P08 | Профиль и смена пароля `auth/me*`                                                                           | неверный текущий пароль                                                         | ProfileTest, ChangePasswordTest, AuthMePermissionsTest                 | `scenarios/access/account.spec.ts`    | есть                                                                                                                   |
| P09 | Роли: список, создание, изменение `employees/roles*`                                                        | без права на сотрудников                                                        | DbRolesTest, EmployeePermissionTest                                    | `scenarios/access/employees.spec.ts`  | баг, исправлен (a1b29300: роли менял любой сотрудник)                                                                  |
| P10 | Сотрудник: создание, правка, выдача доступа письмом, вход `employees/*`                                     | занятый логин при выдаче доступа; создание и права себе без прав на сотрудников | DbEmployeesTest, AuditEmployeesTest, EmployeeAccessRoutesTest          | `scenarios/access/employees.spec.ts`  | баг, исправлен (a1b29300: права себе выдавал любой сотрудник; 9c4e8500, 4b9babf5: контакты в ответах)                  |
| P11 | Выдача и отзыв права: без права — `PERMISSION_DENIED`, после выдачи — доступ, после отзыва — снова отказ    | операция без права                                                              | EmployeePermissionTest, AuthMePermissionsTest                          | `scenarios/access/employees.spec.ts`  | есть                                                                                                                   |
| P12 | Ограничение филиалами: сотрудник видит группы и занятия только своих филиалов; клиенты общие на организацию | группа чужого филиала по id                                                     | EmployeeBranchAccessTest, DbClientListViewTest                         | `scenarios/access/employees.spec.ts`  | баг, исправлен (cc5cbb65: карточка группы чужого филиала); вопрос: клиенты общие на организацию, у клиента нет филиала |
| P13 | Филиалы входа и переключение `auth/branches`, `auth/my-branches`, `auth/switch-branch`                      | филиал без доступа                                                              | DbAuthTest                                                             | `scenarios/access/employees.spec.ts`  | есть                                                                                                                   |
| P14 | Чужая организация: id сущности другой организации в чтении и записи → отказ, данные не раскрыты             | —                                                                               | DbClientsTest, AuditClientsTest                                        | `scenarios/access/employees.spec.ts`  | есть                                                                                                                   |
| P15 | Блокировка и разблокировка сотрудника `employees/block` → текущая сессия 401, вход отклонён                 | блокировка самого себя; блокировка без прав на сотрудников                      | DbEmployeesTest, AuditEmployeesTest                                    | `scenarios/access/employees.spec.ts`  | баг, исправлен (a1b29300: блокировал любой сотрудник)                                                                  |
| P16 | Сессии сотрудника глазами администратора `employees/sessions*`                                              | без права на сотрудников                                                        | AuthSessionsRoutesTest                                                 | `scenarios/access/employees.spec.ts`  | баг, исправлен (a1b29300: чужие сессии видел любой сотрудник)                                                          |
| P17 | Присутствие сотрудника в сети (`lastSeen`) в списке сотрудников                                             | —                                                                               | EmployeePresenceTest, DbEmployeeListViewTest, DbEmployeeDetailViewTest | `scenarios/access/employees.spec.ts`  | есть                                                                                                                   |

## 3. Абонементы со временем

Сценарии — `e2e/scenarios/time/`.

| id  | use case                                                                                                                                                                                           | негатив                                                                                                   | источник                                                                             | спека                                                    | статус                                                                 |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------- | ---------------------------------------------------------------------- |
| T01 | Выдача абонемента `memberships/issue`: сразу, «с даты» и по крайней дате первого посещения → до даты не активен, проходом `memberships` активен с даты (конец месяца → 28 февраля)                 | тариф другой организации; крайняя дата раньше выдачи                                                      | DbMembershipsTest, MembershipRulesTest, ValidityTest, UC-2.3                         | `scenarios/time/memberships.time.spec.ts`                | баг, исправлен (95ee7a2c: абонемент принимал тариф другой организации) |
| T02 | Окончание срока: в последний день активен, на следующий — истёк (конец месяца, 29 февраля)                                                                                                         | —                                                                                                         | ActiveStatusTest, ValidityTest                                                       | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T03 | Заморозка и разморозка `memberships/freeze`, `unfreeze` → окончание сдвинуто на срок заморозки                                                                                                     | заморозка в прошлом; конец раньше начала; вторая заморозка; заморозка истёкшего; разморозка без заморозки | MembershipFreezeTest                                                                 | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T04 | Продление `memberships/extend` → новая дата окончания                                                                                                                                              | дата не позже текущей; продление закрытого                                                                | MembershipExtensionTest                                                              | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T05 | «Заканчивается» по дате (за 7 дней) и по занятиям (остаток 1), «к закрытию» после срока — в `memberships/list`, списке клиентов и составе группы                                                   | —                                                                                                         | ActiveStatusTest, ClientListMembershipsTest, GroupRosterViewTest                     | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T06 | Проход `memberships`: «по истечении срока» закрыт на следующий день после окончания; «вручную» — уведомление выдавшему «к закрытию», повторный проход его не дублирует                             | —                                                                                                         | MembershipSchedulerTest, SystemTasksTest, NotificationsTest                          | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T07 | Ручное закрытие и отзыв `memberships/close`, `memberships/revoke`                                                                                                                                  | повторное закрытие и отзыв; закрытие неактивированного; абонемент другой организации                      | DbMembershipsTest                                                                    | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T08 | Долги за занятия: занятия до активации «с даты» → долг; активация проходом → задача «Проверить клиента»; занятие после активации списано; долг погашен `memberships/repay-debt`                    | —                                                                                                         | DebitReconciliationTest, DebitCandidateScenariosTest, DbClientUnpaidSessionsViewTest | `scenarios/time/memberships.time.spec.ts`                | есть                                                                   |
| T09 | Список и история абонементов `memberships/list`, `memberships/history`                                                                                                                             | абонемент другой организации                                                                              | DbMembershipHistoryViewTest                                                          | `scenarios/time/memberships.time.spec.ts` (вместе с T07) | есть                                                                   |
| T10 | Просроченный журнал: проход `overdue-journals` → задача «Закрыть журнал» одна на занятие; закрытое вовремя, давнее и ещё не просроченное задачу не получают; выключенный контроль задач не создаёт | окно короче 15 минут                                                                                      | OverdueJournalSchedulerTest, SystemTasksTest                                         | `scenarios/time/journals.time.spec.ts`                   | есть                                                                   |
| T11 | Расписание «на сегодня» `home/today-sessions` при установленной дате                                                                                                                               | —                                                                                                         | DbTodayScheduleViewTest                                                              | `scenarios/time/home.time.spec.ts`                       | есть                                                                   |
| T12 | Незакрытые занятия `home/unclosed-sessions`                                                                                                                                                        | —                                                                                                         | DbUnclosedSessionsViewTest                                                           | `scenarios/time/home.time.spec.ts`                       | есть                                                                   |

## 4. Посещаемость

Сценарии — `e2e/scenarios/attendance/`.

| id  | use case                                                                                     | негатив                                         | источник                                                               | спека | статус |
| --- | -------------------------------------------------------------------------------------------- | ----------------------------------------------- | ---------------------------------------------------------------------- | ----- | ------ |
| A01 | Отметка в журнале `sessions/journal/mark` → присутствие в журнале и истории клиента          | занятие другой организации; клиент не в журнале | AttendanceMarkTest, DbSessionJournalTest, AttendanceRoutesTest, UC-3.1 |       | нет    |
| A02 | Отметить оставшихся отсутствующими `sessions/journal/mark-remaining-absent`                  | закрытый журнал                                 | DbSessionJournalTest                                                   |       | нет    |
| A03 | Добавить и убрать участника журнала `sessions/journal/add-participant`, `remove-participant` | клиент другой организации                       | DbSessionJournalTest, DbSessionJournalViewTest                         |       | нет    |
| A04 | Завершение занятия `sessions/complete` → списания с абонементов по `sessions/debit-preview`  | повторное завершение                            | DbSessionDebitPreviewViewTest, DebitReconciliationTest, UC-2.4         |       | нет    |
| A05 | Метки посещения: создание, правка, архив, восстановление `attendance-labels/*`               | дубль названия                                  | DbAttendanceLabelsTest                                                 |       | нет    |
| A06 | Посещаемость группы за период `attendance/group`                                             | конец периода раньше начала                     | DbGroupAttendanceViewTest, UC-3.3                                      |       | нет    |
| A07 | История посещений клиента `attendance/client`                                                | клиент другой организации                       | DbClientAttendanceViewTest, UC-1.3.1                                   |       | нет    |
| A08 | Контроль посещаемости организации `org/attendance-control*`                                  | без права на настройки                          | DbAttendanceControlsTest, AttendanceControlRoutesTest                  |       | нет    |

## 5. Расписание

Сценарии — `e2e/scenarios/schedule/`.

| id  | use case                                                                                            | негатив                            | источник                                                                                    | спека | статус |
| --- | --------------------------------------------------------------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------------------------------- | ----- | ------ |
| S01 | Группы: создание, правка, дисциплины, преподаватели, список, выбор `groups/*`                       | дубль названия группы              | AddClientsToGroupTest, DbGroupListViewTest, DbGroupDetailViewTest                           |       | нет    |
| S02 | Расписание группы `groups/set-schedule` → экземпляры занятий на горизонте                           | пересечение слотов; неверное время | DbGroupScheduleTest, GroupScheduleRouteTest, UC-4.1                                         |       | нет    |
| S03 | Разовое занятие `sessions/create`, детали `sessions/detail`, занятия группы `groups/sessions`       | зал другой организации             | CreateSessionTest, DbSessionDetailViewTest, DbGroupSessionsViewTest, GroupSessionsRouteTest |       | нет    |
| S04 | Перенос занятия `sessions/{id}/reschedule` → новое время, уведомление                               | перенос отменённого                | GroupScheduleChangedTest, UC-4.2                                                            |       | нет    |
| S05 | Отмена занятия `sessions/{id}/cancel`                                                               | отмена проведённого                | UC-4.2                                                                                      |       | нет    |
| S06 | Преподаватели занятия `sessions/set-employees`                                                      | сотрудник другой организации       | DbGroupScheduleTest                                                                         |       | нет    |
| S07 | Залы: создание, правка, удаление `halls/*`                                                          | удаление зала с занятиями          | UC-4.3                                                                                      |       | нет    |
| S08 | Сетка расписания `schedule/list` с фильтрами и цветами                                              | —                                  | DbScheduleViewTest, ScheduleColorTest, ScheduleListRouteTest                                |       | нет    |
| S09 | Виджеты расписания: создание, правка, ключ, удаление `schedule-widgets/*`                           | чужой виджет                       | DbScheduleWidgetsTest, DbWidgetListViewTest, GroupShownInWidgetsTest                        |       | нет    |
| S10 | Публичное расписание `public/schedule-widget` по ключу                                              | неверный или перевыпущенный ключ   | DbPublicScheduleViewTest, PublicScheduleRoutesTest, WidgetHorizonTest                       |       | нет    |
| S11 | Синхронизация расписания проходом `schedule-sync` → занятия продлены на горизонт, отметки сохранены | —                                  | DbScheduleSyncTest, ScheduleSyncAttendanceTest, GroupWithoutScheduleTest                    |       | нет    |

## 6. Кабинет клиента

Сценарии — `e2e/scenarios/cabinet/`.

| id  | use case                                                                                                    | негатив                           | источник                                                                                             | спека | статус |
| --- | ----------------------------------------------------------------------------------------------------------- | --------------------------------- | ---------------------------------------------------------------------------------------------------- | ----- | ------ |
| C01 | Включение кабинета и настройки `client-app-admin/set-enabled`, `settings`                                   | без права на настройки            | ClientAppAdminTest                                                                                   |       | нет    |
| C02 | Приглашение клиента `client-app-admin/invite`, `bulk-invite`, `invite-preview`, `remind` → вызов провайдера | клиент без телефона               | ClientAppAdminTest                                                                                   |       | нет    |
| C03 | Вход по коду `client-app/auth/request-code` + `login` с кодом из перехваченного вызова                      | неверный код; исчерпаны попытки   | ClientAppSignInTest, DbClientAppCodesTest, VerificationCodeDeliveryTest, GatewayCodeTest             |       | нет    |
| C04 | Вход по звонку `client-app/auth/request-call` через заглушку sms.ru                                         | звонок не подтверждён             | ClientAppCallSignInTest, ClientAppAuthRoutesTest                                                     |       | нет    |
| C05 | Приглашения и подключение профилей `client-app/invitations`, `connect`, `profiles`, `not-me`                | чужое приглашение                 | ClientAppConnectionsTest, DbClientAppAccessesTest                                                    |       | нет    |
| C06 | Главная, расписание, посещения, абонементы, баланс клиента `client-app/*`                                   | профиль без подключённого доступа | ClientAppViewsTest, ClientAppScheduleViewTest, ClientAppVisitsViewTest, ClientAppMembershipsViewTest |       | нет    |
| C07 | Уведомление об отсутствии `client-app/absence-notices/*`                                                    | прошедшее занятие                 | DbClientAppAbsenceNoticesTest                                                                        |       | нет    |
| C08 | Медсправка в кабинете `client-app/medical-certificate*`                                                     | неверный тип файла                | ClientAppMedicalCertificateViewTest                                                                  |       | нет    |
| C09 | Сессии кабинета, обновление токена, выход, мобильный вход `client-app/auth/*`, `client-app/sessions*`       | отозванная сессия                 | ClientAppAuthRoutesTest, JwtCookiesTest                                                              |       | нет    |
| C10 | Удаление аккаунта `client-app/account/delete` → вход по номеру начинается заново                            | —                                 | ClientAppAuthRoutesTest                                                                              |       | нет    |
| C11 | Согласие с условиями: новая версия условий требует принять заново, `client-app/privacy-policy`              | вход без согласия                 | ClientAppSignInTest                                                                                  |       | нет    |
| C12 | Отключение доступа клиента `client-app-admin/disable`, состояние `client-app-admin/client`                  | —                                 | ClientAppAdminTest                                                                                   |       | нет    |
| C13 | Оплата подтверждения входа с баланса организации; долг выше порога → вход приостановлен                     | долг выше порога                  | VerificationBillingTest, ClientAppLoginSuspendedTest                                                 |       | нет    |

## 7. Каналы и сообщения

Сценарии — `e2e/scenarios/messaging/`.

| id  | use case                                                                                             | негатив                               | источник                                                                                  | спека | статус |
| --- | ---------------------------------------------------------------------------------------------------- | ------------------------------------- | ----------------------------------------------------------------------------------------- | ----- | ------ |
| N01 | Подключение канала Telegram или SMS `channels/create` → проверка токена у провайдера                 | неверный токен; бот уже подключён     | ProviderChannelConfigVerifierTest, TelegramBotUniquenessTest                              |       | нет    |
| N02 | Изменение, включение, отключение и удаление канала `channels/*`                                      | изменение чужого канала               | UpdateChannelTest, ChannelEnabledTest, DbChannelListViewTest                              |       | нет    |
| N03 | Отправка сообщения клиенту `messaging/send` → после `drain()` вызов провайдера с текстом и адресатом | канал отключён                        | SendMessageTest, MessageDispatcherTest, TelegramBotTransportTest, SmsAeroSmsTransportTest |       | нет    |
| N04 | Входящие: список, счётчик, переписка, прочтение `messaging/inbox/*`, `conversation*`                 | переписка другой организации          | InboundTest, DbInboxViewTest, ConversationReadTest, ReadStateTest                         |       | нет    |
| N05 | Триаж: входящее из незнакомого чата → привязка к клиенту `messaging/triage/*`                        | привязка к клиенту другой организации | InboundTest, DbTriageChatViewTest, DbChannelBindingsTest, DbChannelChatsTest              |       | нет    |
| N06 | Каналы клиента `messaging/channels`                                                                  | клиент другой организации             | DbClientChannelsViewTest, ClientContactsNormalizedTest                                    |       | нет    |
| N07 | Уведомления сотрудника `notifications`, `mark-as-read`, `mark-all-read`                              | чужое уведомление                     | NotificationsTest                                                                         |       | нет    |

## 8. Справочники и настройки

Сценарии — `e2e/scenarios/reference/`.

| id  | use case                                                                                            | негатив                                           | источник                                                                                                                                             | спека | статус |
| --- | --------------------------------------------------------------------------------------------------- | ------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | ----- | ------ |
| R01 | Дисциплины: создание, правка, удаление, каталог видов спорта `disciplines/*`, `sport-catalog/list`  | дубль названия                                    | DbDisciplinesTest, SportCatalogTest, SportCatalogRoutesTest                                                                                          |       | нет    |
| R02 | Филиалы: создание, правка, удаление `branches/*`                                                    | удаление последнего филиала                       | —                                                                                                                                                    |       | нет    |
| R03 | Лид-источники `lead-sources/*`                                                                      | дубль названия                                    | DbLeadSourcesTest, LeadSourceDescriptionTest, LeadSourcesRoutesTest                                                                                  |       | нет    |
| R04 | Тарифы: создание, правка, архив `tariffs/*`                                                         | нулевая цена или срок                             | DbTariffPlansTest                                                                                                                                    |       | нет    |
| R05 | Кастомные поля `custom-fields/*` и их значения в карточке клиента                                   | неверный ключ поля                                | CustomFieldKeyTest, CustomFieldsTest, DbCustomFieldDefinitionsTest, AuditCustomFieldDefinitionsTest                                                  |       | нет    |
| R06 | Клиенты: создание, правка, контакты, архив, восстановление, список с поиском и фильтрами            | невалидный телефон; клиент другой организации     | DbClientsTest, AuditClientsTest, DbClientListViewTest, ClientListRoutesTest, DbClientContactsTest, PhoneDigitsTest, UC-1.1, UC-1.2, UC-1.5           |       | нет    |
| R07 | Клиент в группах: добавить в группу и в группы, убрать `clients/add-to-group*`, `remove-from-group` | группа другой организации                         | AddClientsToGroupTest, UC-1.4                                                                                                                        |       | нет    |
| R08 | Документы клиента: прикрепить, переименовать, удалить `clients/docs/*`                              | недопустимое имя файла                            | AuditDbClientsDocsTest, ClientDocNameTest                                                                                                            |       | нет    |
| R09 | Медсправки сотрудником `clients/medical-certificate/*` и правила `org/medical-certificates*`        | подтверждение без файла                           | MedicalCertificateActionsTest, DbMedicalCertificatesTest, MedicalCertificateRuleTest, MedicalCertificateRoutesTest, ClientListMedicalCertificateTest |       | нет    |
| R10 | Заметки клиента `clients/notes/*`                                                                   | правка чужой заметки                              | DbClientNotesTest, UC-1.2.4                                                                                                                          |       | нет    |
| R11 | Импорт клиентов `clients/import/parse`, `commit`                                                    | битый CSV; неверные значения строк                | ImportClientsCommitTest, ValueParsersTest, CsvReaderTest                                                                                             |       | нет    |
| R12 | Загрузка файла `upload`, `upload/info` → ссылка отдаёт тот же файл                                  | превышен размер                                   | MinioServicePresignTest                                                                                                                              |       | нет    |
| R13 | Настройки организации и карточки клиента `org/settings*`, `org/client-card*`                        | без права на настройки                            | DbClientCardSectionsTest, OrgCalendarTest                                                                                                            |       | нет    |
| R14 | Настройки отображения `display-settings*`                                                           | неизвестная колонка                               | —                                                                                                                                                    |       | нет    |
| R15 | Журнал аудита `audit/log`, `audit/log/users` с фильтрами                                            | без права на аудит                                | PostgresAuditLogTest, AuditClientsTest                                                                                                               |       | нет    |
| R16 | Задачи: создание, правка, назначение, статус, вложения, видимость `tasks/*`                         | задача чужого сотрудника без `CAN_VIEW_ALL_TASKS` | DbTasksTest, TaskOperationsTest, DbTaskListViewTest, DbTaskDetailViewTest                                                                            |       | нет    |
| R17 | Демо-режим: регистрация наполняет организацию                                                       | —                                                 | DemoDataTest, DemoModeRoutesTest, DemoPeopleTest                                                                                                     |       | нет    |

## 9. AI-помощник

Сценарии — `e2e/scenarios/assistant/`.

| id   | use case                                                                                              | негатив                                        | источник                                                                        | спека | статус |
| ---- | ----------------------------------------------------------------------------------------------------- | ---------------------------------------------- | ------------------------------------------------------------------------------- | ----- | ------ |
| AI01 | Статус и настройки помощника `assistant/status`, `assistant/settings*`                                | без права на настройки                         | AssistantConnectionTest, AssistantRoutesTest                                    |       | нет    |
| AI02 | Диалог: создать, текущий, отправка сообщения `assistant/dialogs/*`, `messages/send` → диалог сохранён | сообщение в чужой диалог                       | AssistantServiceTest, AssistantStorageTest                                      |       | нет    |
| AI03 | Вызов инструмента сценарной моделью → черновик, `assistant/drafts/confirm` → клиент создан            | инструмент без права → отказ, клиент не создан | AssistantGuardTest, AssistantServiceTest, ProviderProtocolTest                  |       | нет    |
| AI04 | Импорт клиентов через помощника `assistant/imports/confirm`                                           | битый файл                                     | AssistantImportTest, ImportFilesTest, ImportRowsTest, AssistantImportBlocksTest |       | нет    |

## 10. Тестовые хуки стенда

Сценарии — `e2e/scenarios/stand/`.

| id  | use case                                                               | негатив                               | источник                                                          | спека                           | статус |
| --- | ---------------------------------------------------------------------- | ------------------------------------- | ----------------------------------------------------------------- | ------------------------------- | ------ |
| H01 | `drain()` дожимает письмо: оно в Mailpit без ожидания фоновой рассылки | без токена → 404 (route-тест сервера) | TestHooksRoutesTest, DbEmailDispatcherTest, DomainEventWorkerTest | `scenarios/stand/drain.spec.ts` | есть   |
| H02 | `setClock()` двигает «сейчас» только вперёд                            | время назад → отказ                   | —                                                                 |                                 | нет    |
| H03 | `runJob()` выполняет проход задачи                                     | неизвестная задача → ошибка           | —                                                                 |                                 | нет    |

## Группы операций спеки

Каждая группа операций `typespec/main.tsp` (интерфейс в `namespace Crm` и кабинета) покрыта хотя бы одной строкой.

| группа                   | строки                      |
| ------------------------ | --------------------------- |
| Assistant                | AI01–AI04                   |
| Attendance               | A01–A04, A06, A07           |
| AttendanceLabels         | A05                         |
| Audit                    | R15                         |
| Auth                     | P02–P07, P13                |
| Branches                 | R02                         |
| CashAccounts             | M12                         |
| CashArticles             | M13                         |
| Channels                 | N01, N02                    |
| ClientAppAdmin           | C01, C02, C12               |
| ClientImport             | R11                         |
| ClientNotes              | R10                         |
| Clients                  | R06–R09, M16, M23           |
| CustomFields             | R05                         |
| Disciplines              | R01                         |
| UserDisplaySettings      | R14                         |
| Employees                | P10, P15, P16, P17          |
| Finance                  | M06–M11, M14, M15, M20, M21 |
| Groups                   | S01–S03                     |
| Halls                    | S07                         |
| Home                     | T11, T12                    |
| LeadSources              | R03                         |
| Memberships              | T01–T09, M16                |
| Messaging                | N03–N06                     |
| Notifications            | N07                         |
| Org                      | A08, R09, R13               |
| OrgBalance               | M17                         |
| Payments                 | M18                         |
| Profile                  | P08                         |
| PublicSchedule           | S10                         |
| Reports                  | M22                         |
| Roles                    | P09                         |
| Sales                    | M01–M05                     |
| Schedule                 | S08                         |
| ScheduleWidgets          | S09                         |
| Sessions                 | S03–S06                     |
| SportCatalog             | R01                         |
| Tariffs                  | R04                         |
| Tasks                    | R16                         |
| Uploads                  | R12                         |
| ClientApp                | C05–C08, C11                |
| ClientAppAuth            | C03, C04, C09, C10          |
| вне спеки: вебхук ЮKassa | M19                         |
| вне спеки: тестовые хуки | H01–H03                     |

## Kotlin-тесты

Каждый файл `server/src/test/**/*Test.kt` (210) сопоставлен строкам каталога или помечен как не наблюдаемый
через API с причиной. При добавлении или удалении теста раздел обновляется; число строк таблицы совпадает с
`find server/src/test -name '*Test.kt' | wc -l`.

| тест                                                                              | строки каталога                                                                                   |
| --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| `org/athletica/crm/ApplicationTest.kt`                                            | не наблюдаемо через API: сборка Di и маршрутов в тестовом приложении                              |
| `org/athletica/crm/AuthMePermissionsTest.kt`                                      | P08, P11                                                                                          |
| `org/athletica/crm/AuthSessionsRoutesTest.kt`                                     | P03, P05, P16                                                                                     |
| `org/athletica/crm/CheckoutRouteTest.kt`                                          | M19                                                                                               |
| `org/athletica/crm/EmailConfirmationRoutesTest.kt`                                | P06                                                                                               |
| `org/athletica/crm/EmployeeAccessRoutesTest.kt`                                   | P10                                                                                               |
| `org/athletica/crm/HttpAuthHeaderTest.kt`                                         | P01                                                                                               |
| `org/athletica/crm/PasswordResetRoutesTest.kt`                                    | P07                                                                                               |
| `org/athletica/crm/ServerJsonTest.kt`                                             | не наблюдаемо через API: настройки сериализатора; формат ответа покрывают снимки всех строк       |
| `org/athletica/crm/StatusPagesTest.kt`                                            | не наблюдаемо через API: отображение исключений в HTTP; коды ошибок проверяют негативы всех строк |
| `org/athletica/crm/admin/AthleticaCliTest.kt`                                     | не наблюдаемо через API: CLI администратора, не HTTP API                                          |
| `org/athletica/crm/api/AssistantImportBlocksTest.kt`                              | AI04                                                                                              |
| `org/athletica/crm/api/ReportChangeTest.kt`                                       | M22                                                                                               |
| `org/athletica/crm/assistant/AssistantGuardTest.kt`                               | AI03                                                                                              |
| `org/athletica/crm/assistant/AssistantMigrationTest.kt`                           | не наблюдаемо через API: миграция схемы БД                                                        |
| `org/athletica/crm/assistant/AssistantRoutesTest.kt`                              | AI01                                                                                              |
| `org/athletica/crm/assistant/AssistantServiceTest.kt`                             | AI02, AI03                                                                                        |
| `org/athletica/crm/assistant/AssistantStorageTest.kt`                             | AI02                                                                                              |
| `org/athletica/crm/assistant/imports/AssistantImportTest.kt`                      | AI04                                                                                              |
| `org/athletica/crm/assistant/imports/ImportFilesTest.kt`                          | AI04                                                                                              |
| `org/athletica/crm/assistant/imports/ImportRowsTest.kt`                           | AI04                                                                                              |
| `org/athletica/crm/assistant/provider/AssistantConnectionTest.kt`                 | AI01                                                                                              |
| `org/athletica/crm/assistant/provider/KoogCompatibilityTest.kt`                   | не наблюдаемо через API: совместимость с библиотекой Koog                                         |
| `org/athletica/crm/assistant/provider/ProviderProtocolTest.kt`                    | AI03                                                                                              |
| `org/athletica/crm/attendance/AttendanceRoutesTest.kt`                            | A01                                                                                               |
| `org/athletica/crm/core/WriteValuesTest.kt`                                       | не наблюдаемо через API: внутренний тип ядра                                                      |
| `org/athletica/crm/core/customfields/CustomFieldKeyTest.kt`                       | R05                                                                                               |
| `org/athletica/crm/core/customfields/CustomFieldsTest.kt`                         | R05                                                                                               |
| `org/athletica/crm/core/entityids/SlotIdTest.kt`                                  | не наблюдаемо через API: формат внутреннего идентификатора                                        |
| `org/athletica/crm/core/errors/EnsureTest.kt`                                     | не наблюдаемо через API: служебные функции ошибок                                                 |
| `org/athletica/crm/core/medicalcertificates/MedicalCertificateRuleTest.kt`        | R09                                                                                               |
| `org/athletica/crm/core/money/CurrencyTest.kt`                                    | не наблюдаемо через API: внутренний тип денег; суммы в ответах покрывают M01–M23                  |
| `org/athletica/crm/core/money/MoneyFormatTest.kt`                                 | не наблюдаемо через API: форматирование денег; видимые суммы покрывают снимки M01–M23             |
| `org/athletica/crm/core/money/MoneyTest.kt`                                       | не наблюдаемо через API: арифметика денег; итоговые суммы покрывают M01–M23                       |
| `org/athletica/crm/core/reports/ReportPeriodsTest.kt`                             | M22                                                                                               |
| `org/athletica/crm/core/sportcatalog/SportCatalogTest.kt`                         | R01                                                                                               |
| `org/athletica/crm/core/subscription/ActiveStatusTest.kt`                         | T02, T05                                                                                          |
| `org/athletica/crm/core/time/ValidityTest.kt`                                     | T01, T02                                                                                          |
| `org/athletica/crm/core/widgets/WidgetHorizonTest.kt`                             | S10                                                                                               |
| `org/athletica/crm/demo/DemoDataTest.kt`                                          | R17                                                                                               |
| `org/athletica/crm/demo/DemoModeRoutesTest.kt`                                    | R17                                                                                               |
| `org/athletica/crm/demo/DemoPeopleTest.kt`                                        | R17                                                                                               |
| `org/athletica/crm/domain/AddClientsToGroupTest.kt`                               | S01, R07                                                                                          |
| `org/athletica/crm/domain/DbClientsTest.kt`                                       | P14, R06                                                                                          |
| `org/athletica/crm/domain/DbCustomFieldDefinitionsTest.kt`                        | R05                                                                                               |
| `org/athletica/crm/domain/DbDisciplinesTest.kt`                                   | R01                                                                                               |
| `org/athletica/crm/domain/DbEmployeesTest.kt`                                     | P10, P15                                                                                          |
| `org/athletica/crm/domain/DbTariffPlansTest.kt`                                   | R04                                                                                               |
| `org/athletica/crm/domain/GroupShownInWidgetsTest.kt`                             | S09                                                                                               |
| `org/athletica/crm/domain/attendance/AttendanceMarkTest.kt`                       | A01                                                                                               |
| `org/athletica/crm/domain/attendance/AttendanceSchemaTest.kt`                     | не наблюдаемо через API: ограничения схемы БД                                                     |
| `org/athletica/crm/domain/attendance/DbAttendanceLabelsTest.kt`                   | A05                                                                                               |
| `org/athletica/crm/domain/attendance/DbSessionJournalTest.kt`                     | A01, A02, A03                                                                                     |
| `org/athletica/crm/domain/attendancecontrol/DbAttendanceControlsTest.kt`          | A08                                                                                               |
| `org/athletica/crm/domain/audit/PostgresAuditLogTest.kt`                          | R15                                                                                               |
| `org/athletica/crm/domain/auth/AuthSessionsTest.kt`                               | P04                                                                                               |
| `org/athletica/crm/domain/auth/DbAuthTest.kt`                                     | P02, P03, P13                                                                                     |
| `org/athletica/crm/domain/auth/EmailVerificationConfigTest.kt`                    | не наблюдаемо через API: разбор конфигурации                                                      |
| `org/athletica/crm/domain/auth/EmailVerificationMigrationTest.kt`                 | не наблюдаемо через API: миграция схемы БД                                                        |
| `org/athletica/crm/domain/auth/EmailVerificationsTest.kt`                         | P06                                                                                               |
| `org/athletica/crm/domain/auth/PasswordResetsTest.kt`                             | P07                                                                                               |
| `org/athletica/crm/domain/auth/SignUpTest.kt`                                     | P02                                                                                               |
| `org/athletica/crm/domain/channels/ChannelEnabledTest.kt`                         | N02                                                                                               |
| `org/athletica/crm/domain/channels/DbChannelBindingsTest.kt`                      | N05                                                                                               |
| `org/athletica/crm/domain/channels/DbChannelChatsTest.kt`                         | N05                                                                                               |
| `org/athletica/crm/domain/channels/TelegramBotUniquenessTest.kt`                  | N01                                                                                               |
| `org/athletica/crm/domain/clientapp/DbClientAppAbsenceNoticesTest.kt`             | C07                                                                                               |
| `org/athletica/crm/domain/clientapp/DbClientAppAccessesTest.kt`                   | C05                                                                                               |
| `org/athletica/crm/domain/clientapp/auth/DbClientAppCodesTest.kt`                 | C03                                                                                               |
| `org/athletica/crm/domain/clientapp/codes/FakeCallCheckTest.kt`                   | не наблюдаемо через API: подделка звонка, удаляется в задаче 7.2                                  |
| `org/athletica/crm/domain/clientcard/DbClientCardSectionsTest.kt`                 | R13                                                                                               |
| `org/athletica/crm/domain/clientcontacts/ClientContactsNormalizedTest.kt`         | N06                                                                                               |
| `org/athletica/crm/domain/clientcontacts/DbClientContactsTest.kt`                 | R06                                                                                               |
| `org/athletica/crm/domain/clientcontacts/PhoneDigitsTest.kt`                      | R06                                                                                               |
| `org/athletica/crm/domain/clientnotes/DbClientNotesTest.kt`                       | R10                                                                                               |
| `org/athletica/crm/domain/clients/AuditClientsTest.kt`                            | P14, R06, R15                                                                                     |
| `org/athletica/crm/domain/clients/AuditDbClientsDocsTest.kt`                      | R08                                                                                               |
| `org/athletica/crm/domain/clients/ClientDocNameTest.kt`                           | R08                                                                                               |
| `org/athletica/crm/domain/conversations/MessageDispatcherTest.kt`                 | N03                                                                                               |
| `org/athletica/crm/domain/conversations/ReadStateTest.kt`                         | N04                                                                                               |
| `org/athletica/crm/domain/customfields/AuditCustomFieldDefinitionsTest.kt`        | R05                                                                                               |
| `org/athletica/crm/domain/employees/AuditEmployeesTest.kt`                        | P10, P15                                                                                          |
| `org/athletica/crm/domain/employees/DbRolesTest.kt`                               | P09                                                                                               |
| `org/athletica/crm/domain/employees/EmployeeBranchAccessTest.kt`                  | P12                                                                                               |
| `org/athletica/crm/domain/employees/EmployeePermissionTest.kt`                    | P09, P11                                                                                          |
| `org/athletica/crm/domain/employees/EmployeePresenceTest.kt`                      | P17                                                                                               |
| `org/athletica/crm/domain/events/DomainEventWorkerTest.kt`                        | H01                                                                                               |
| `org/athletica/crm/domain/leadSource/DbLeadSourcesTest.kt`                        | R03                                                                                               |
| `org/athletica/crm/domain/leadSource/LeadSourceDescriptionTest.kt`                | R03                                                                                               |
| `org/athletica/crm/domain/ledger/FinanceRoutesTest.kt`                            | M09, M14                                                                                          |
| `org/athletica/crm/domain/ledger/FinanceTest.kt`                                  | M01, M02, M03, M04, M05, M06, M07, M08, M09, M10, M11, M12, M13, M14, M15                         |
| `org/athletica/crm/domain/ledger/LedgerEntryTest.kt`                              | не наблюдаемо через API: внутренняя модель проводки; результат проводок покрывают M01–M15         |
| `org/athletica/crm/domain/ledger/LedgerSchemaTest.kt`                             | не наблюдаемо через API: ограничения схемы БД                                                     |
| `org/athletica/crm/domain/ledger/LedgerTest.kt`                                   | M01, M04, M08                                                                                     |
| `org/athletica/crm/domain/mail/DbEmailDispatcherTest.kt`                          | H01                                                                                               |
| `org/athletica/crm/domain/mail/OrgEmailsTest.kt`                                  | не наблюдаемо через API: очередь писем; доставку покрывает H01                                    |
| `org/athletica/crm/domain/mail/SystemEmailTemplateTest.kt`                        | не наблюдаемо через API: вёрстка шаблонов писем                                                   |
| `org/athletica/crm/domain/medicalcertificates/DbMedicalCertificatesTest.kt`       | R09                                                                                               |
| `org/athletica/crm/domain/memberships/DbMembershipsTest.kt`                       | T01, T07                                                                                          |
| `org/athletica/crm/domain/memberships/MembershipRulesTest.kt`                     | T01                                                                                               |
| `org/athletica/crm/domain/notifications/ClientAppLoginSuspendedTest.kt`           | C13                                                                                               |
| `org/athletica/crm/domain/notifications/GroupScheduleChangedTest.kt`              | S04                                                                                               |
| `org/athletica/crm/domain/notifications/NotificationsTest.kt`                     | T06, N07                                                                                          |
| `org/athletica/crm/domain/org/OrgCalendarTest.kt`                                 | R13                                                                                               |
| `org/athletica/crm/domain/orgbalance/OrgBalanceChargeTest.kt`                     | M17                                                                                               |
| `org/athletica/crm/domain/payment/DbPaymentsTest.kt`                              | не наблюдаемо через API: хранилище платежей; эффект покрывают M18, M19                            |
| `org/athletica/crm/domain/payment/OrgBalanceReplenishTest.kt`                     | M19                                                                                               |
| `org/athletica/crm/domain/settings/ResetClientListColumnsMigrationTest.kt`        | не наблюдаемо через API: миграция схемы БД                                                        |
| `org/athletica/crm/domain/tasks/DbTasksTest.kt`                                   | R16                                                                                               |
| `org/athletica/crm/domain/tasks/SystemTasksTest.kt`                               | T06, T10                                                                                          |
| `org/athletica/crm/domain/tasks/TaskOperationsTest.kt`                            | R16                                                                                               |
| `org/athletica/crm/domain/telegramgateway/GatewayCodeTest.kt`                     | C03                                                                                               |
| `org/athletica/crm/domain/widgets/DbScheduleWidgetsTest.kt`                       | S09                                                                                               |
| `org/athletica/crm/leadsources/LeadSourcesRoutesTest.kt`                          | R03                                                                                               |
| `org/athletica/crm/read/attendance/DbClientAttendanceViewTest.kt`                 | A07                                                                                               |
| `org/athletica/crm/read/attendance/DbGroupAttendanceViewTest.kt`                  | A06                                                                                               |
| `org/athletica/crm/read/attendance/DbSessionJournalViewTest.kt`                   | A03                                                                                               |
| `org/athletica/crm/read/auth/DbSessionListViewTest.kt`                            | P05                                                                                               |
| `org/athletica/crm/read/auth/UserAgentInfoTest.kt`                                | P05                                                                                               |
| `org/athletica/crm/read/channels/DbChannelListViewTest.kt`                        | N02                                                                                               |
| `org/athletica/crm/read/clientapp/ClientAppMedicalCertificateViewTest.kt`         | C08                                                                                               |
| `org/athletica/crm/read/clientapp/ClientAppMembershipsViewTest.kt`                | C06                                                                                               |
| `org/athletica/crm/read/clientapp/ClientAppScheduleViewTest.kt`                   | C06                                                                                               |
| `org/athletica/crm/read/clientapp/ClientAppViewsTest.kt`                          | C06                                                                                               |
| `org/athletica/crm/read/clientapp/ClientAppVisitsViewTest.kt`                     | C06                                                                                               |
| `org/athletica/crm/read/clients/ClientListMedicalCertificateTest.kt`              | R09                                                                                               |
| `org/athletica/crm/read/clients/ClientListMembershipsTest.kt`                     | T05                                                                                               |
| `org/athletica/crm/read/clients/DbClientListViewTest.kt`                          | P12, R06                                                                                          |
| `org/athletica/crm/read/clients/import/CsvReaderTest.kt`                          | R11                                                                                               |
| `org/athletica/crm/read/employees/DbEmployeeDetailViewTest.kt`                    | P17                                                                                               |
| `org/athletica/crm/read/employees/DbEmployeeListViewTest.kt`                      | P17                                                                                               |
| `org/athletica/crm/read/groups/DbGroupDetailViewTest.kt`                          | S01                                                                                               |
| `org/athletica/crm/read/groups/DbGroupListViewTest.kt`                            | S01                                                                                               |
| `org/athletica/crm/read/groups/DbGroupSessionsViewTest.kt`                        | S03                                                                                               |
| `org/athletica/crm/read/groups/GroupRosterViewTest.kt`                            | T05                                                                                               |
| `org/athletica/crm/read/home/DbTodayScheduleViewTest.kt`                          | T11                                                                                               |
| `org/athletica/crm/read/home/DbUnclosedSessionsViewTest.kt`                       | T12                                                                                               |
| `org/athletica/crm/read/memberships/DbClientUnpaidSessionsViewTest.kt`            | M16, T08                                                                                          |
| `org/athletica/crm/read/memberships/DbMembershipHistoryViewTest.kt`               | T09                                                                                               |
| `org/athletica/crm/read/messaging/DbClientChannelsViewTest.kt`                    | N06                                                                                               |
| `org/athletica/crm/read/messaging/DbInboxViewTest.kt`                             | N04                                                                                               |
| `org/athletica/crm/read/messaging/DbTriageChatViewTest.kt`                        | N05                                                                                               |
| `org/athletica/crm/read/schedule/DbScheduleViewTest.kt`                           | S08                                                                                               |
| `org/athletica/crm/read/schedule/ScheduleColorTest.kt`                            | S08                                                                                               |
| `org/athletica/crm/read/sessions/DbSessionDebitPreviewViewTest.kt`                | A04                                                                                               |
| `org/athletica/crm/read/sessions/DbSessionDetailViewTest.kt`                      | S03                                                                                               |
| `org/athletica/crm/read/tasks/DbTaskDetailViewTest.kt`                            | R16                                                                                               |
| `org/athletica/crm/read/tasks/DbTaskListViewTest.kt`                              | R16                                                                                               |
| `org/athletica/crm/read/widgets/DbPublicScheduleViewTest.kt`                      | S10                                                                                               |
| `org/athletica/crm/read/widgets/DbWidgetListViewTest.kt`                          | S09                                                                                               |
| `org/athletica/crm/routes/AttendanceControlRoutesTest.kt`                         | A08                                                                                               |
| `org/athletica/crm/routes/ClientAppAuthRoutesTest.kt`                             | C04, C09, C10                                                                                     |
| `org/athletica/crm/routes/ClientExportRoutesTest.kt`                              | M23                                                                                               |
| `org/athletica/crm/routes/ClientListRoutesTest.kt`                                | R06                                                                                               |
| `org/athletica/crm/routes/JwtCookiesTest.kt`                                      | P01, P04, C09                                                                                     |
| `org/athletica/crm/routes/MedicalCertificateRoutesTest.kt`                        | R09                                                                                               |
| `org/athletica/crm/routes/PublicScheduleRoutesTest.kt`                            | S10                                                                                               |
| `org/athletica/crm/routes/ReportsRoutesTest.kt`                                   | M22                                                                                               |
| `org/athletica/crm/routes/TestHooksRoutesTest.kt`                                 | H01                                                                                               |
| `org/athletica/crm/routes/export/TableExportTest.kt`                              | M20, M21                                                                                          |
| `org/athletica/crm/schedule/DbGroupScheduleTest.kt`                               | S02, S06                                                                                          |
| `org/athletica/crm/schedule/DbScheduleSyncTest.kt`                                | S11                                                                                               |
| `org/athletica/crm/schedule/GroupScheduleRouteTest.kt`                            | S02                                                                                               |
| `org/athletica/crm/schedule/GroupSessionsRouteTest.kt`                            | S03                                                                                               |
| `org/athletica/crm/schedule/GroupWithoutScheduleTest.kt`                          | S11                                                                                               |
| `org/athletica/crm/schedule/ScheduleListRouteTest.kt`                             | S08                                                                                               |
| `org/athletica/crm/schedule/ScheduleSchemaTest.kt`                                | не наблюдаемо через API: ограничения схемы БД                                                     |
| `org/athletica/crm/schedule/ScheduleSyncAttendanceTest.kt`                        | S11                                                                                               |
| `org/athletica/crm/security/PasswordHasherTest.kt`                                | не наблюдаемо через API: хеширование пароля                                                       |
| `org/athletica/crm/sportcatalog/SportCatalogRoutesTest.kt`                        | R01                                                                                               |
| `org/athletica/crm/storage/MinioServicePresignTest.kt`                            | R12                                                                                               |
| `org/athletica/crm/storage/QueryBuilderViolationTest.kt`                          | не наблюдаемо через API: перевод нарушений ограничений БД в ошибки                                |
| `org/athletica/crm/usecases/ChangePasswordTest.kt`                                | P08                                                                                               |
| `org/athletica/crm/usecases/ProfileTest.kt`                                       | P08                                                                                               |
| `org/athletica/crm/usecases/channels/UpdateChannelTest.kt`                        | N02                                                                                               |
| `org/athletica/crm/usecases/clientapp/ClientAppAdminTest.kt`                      | C01, C02, C12                                                                                     |
| `org/athletica/crm/usecases/clientapp/ClientAppCallSignInTest.kt`                 | C04                                                                                               |
| `org/athletica/crm/usecases/clientapp/ClientAppConnectionsTest.kt`                | C05                                                                                               |
| `org/athletica/crm/usecases/clientapp/ClientAppSignInTest.kt`                     | C03, C11                                                                                          |
| `org/athletica/crm/usecases/clientapp/VerificationBillingTest.kt`                 | C13                                                                                               |
| `org/athletica/crm/usecases/clientapp/VerificationCodeDeliveryTest.kt`            | C03                                                                                               |
| `org/athletica/crm/usecases/clients/import/ImportClientsCommitTest.kt`            | R11                                                                                               |
| `org/athletica/crm/usecases/clients/import/ValueParsersTest.kt`                   | R11                                                                                               |
| `org/athletica/crm/usecases/medicalcertificates/MedicalCertificateActionsTest.kt` | R09                                                                                               |
| `org/athletica/crm/usecases/memberships/DebitCandidateScenariosTest.kt`           | T08                                                                                               |
| `org/athletica/crm/usecases/memberships/DebitReconciliationTest.kt`               | T08, A04                                                                                          |
| `org/athletica/crm/usecases/memberships/DebtRepaymentTest.kt`                     | M16                                                                                               |
| `org/athletica/crm/usecases/memberships/MembershipExtensionTest.kt`               | T04                                                                                               |
| `org/athletica/crm/usecases/memberships/MembershipFreezeTest.kt`                  | T03                                                                                               |
| `org/athletica/crm/usecases/memberships/MembershipSchedulerTest.kt`               | T06                                                                                               |
| `org/athletica/crm/usecases/messaging/ConversationReadTest.kt`                    | N04                                                                                               |
| `org/athletica/crm/usecases/messaging/InboundTest.kt`                             | N04, N05                                                                                          |
| `org/athletica/crm/usecases/messaging/SendMessageTest.kt`                         | N03                                                                                               |
| `org/athletica/crm/usecases/payments/ConfirmPaymentTest.kt`                       | M19                                                                                               |
| `org/athletica/crm/usecases/payments/InitiatePaymentTest.kt`                      | M18                                                                                               |
| `org/athletica/crm/usecases/sessions/CreateSessionTest.kt`                        | S03                                                                                               |
| `org/athletica/crm/usecases/sessions/OverdueJournalSchedulerTest.kt`              | T10                                                                                               |
| `org/athletica/infra/messaging/ProviderChannelConfigVerifierTest.kt`              | N01                                                                                               |
| `org/athletica/infra/messaging/smsaero/SmsAeroApiTest.kt`                         | не наблюдаемо через API: протокол провайдера; наш вызов проверяет N03 по журналу заглушки         |
| `org/athletica/infra/messaging/smsaero/SmsAeroSmsTransportTest.kt`                | N03                                                                                               |
| `org/athletica/infra/messaging/telegram/InboundEventTest.kt`                      | не наблюдаемо через API: разбор обновлений Telegram; входящие покрывают N04, N05                  |
| `org/athletica/infra/messaging/telegram/TelegramBotApiTest.kt`                    | не наблюдаемо через API: протокол провайдера; наш вызов проверяет N03 по журналу заглушки         |
| `org/athletica/infra/messaging/telegram/TelegramBotTransportTest.kt`              | N03                                                                                               |
| `org/athletica/infra/messaging/telegram/TelegramPollStateTest.kt`                 | не наблюдаемо через API: аренда опроса Telegram между экземплярами сервера                        |
| `org/athletica/infra/messaging/telegram/TelegramPollerTest.kt`                    | не наблюдаемо через API: опрос `getUpdates`; входящие в N04, N05 приходят через тот же разбор     |
| `org/athletica/infra/messaging/telegram/TelegramPollingSupervisorTest.kt`         | не наблюдаемо через API: жизненный цикл фонового опроса                                           |
| `org/athletica/infra/messaging/telegram/TelegramProxyTest.kt`                     | не наблюдаемо через API: разбор настройки прокси                                                  |
| `org/athletica/infra/smsru/SmsRuApiTest.kt`                                       | не наблюдаемо через API: протокол провайдера; наш вызов проверяет C04 по журналу заглушки         |
| `org/athletica/infra/telegram/gateway/ProviderTelegramGatewayTest.kt`             | не наблюдаемо через API: адаптер провайдера; наш вызов проверяет C03 по журналу заглушки          |
| `org/athletica/infra/telegram/gateway/TelegramGatewayApiTest.kt`                  | не наблюдаемо через API: протокол провайдера; наш вызов проверяет C03 по журналу заглушки         |
