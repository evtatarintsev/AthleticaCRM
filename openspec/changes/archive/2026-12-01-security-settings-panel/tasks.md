# Tasks

## 1. Общие компоненты

- [x] 1.1 `EditSheetForm` (`web/src/ui/EditSheet.tsx`): необязательный `secondaryAction` слева в футере (`justify-between`, без него — прежний `justify-end`); остальные формы выглядят как раньше — `npm run check` зелёный
- [x] 1.2 Вынести `SessionsList` в `web/src/account/SessionsList.tsx` без собственного `EditSheetBody`, кнопки `type="button"`; удалить `SessionsSheet.tsx` — проект компилируется (`npm run check`)

## 2. Панель «Безопасность»

- [x] 2.1 `ChangePasswordSheet.tsx` → `SecuritySheet.tsx`: заголовок `security.title`, под формой пароля `SessionsList`, `submitLabel` «Сменить пароль»; после успеха `form.reset()`, toast «Пароль изменён», инвалидация `auth/sessions`, панель не закрывается — тест в `account.test.tsx`: панель открыта, поля пусты, в списке только текущий сеанс
- [x] 2.2 Ошибка сервера при смене пароля: алерт над формой, поля не очищаются — тест в `account.test.tsx`
- [x] 2.3 Enter в поле пароля отправляет только форму пароля, кнопки сеансов форму не отправляют — тест в `account.test.tsx`

## 3. Профиль

- [x] 3.1 `ProfileSheet.tsx`: убрать ссылки «Сменить пароль» и «Активные сеансы», `secondaryAction` — `ghost`-кнопка «Сменить пароль», открывает вложенный `SecuritySheet`; удалить `sessionsOpen` — тест: кнопка в футере открывает панель «Безопасность», ссылки «Активные сеансы» нет, после закрытия вложенной панели профиль открыт
- [x] 3.2 Перенести тесты сеансов (`account.test.tsx`, блок `sessionsServer`) на панель «Безопасность»: завершение сеанса, единственный сеанс, подтверждение и отмена «Завершить все другие» — `npm run check`

## 4. Настройки и маршруты

- [x] 4.1 Ключ панели `change-password` → `security` в `settingsSearch.ts`, `SettingsPage.tsx` (пункт «Безопасность», иконка `ShieldIcon`), `router.tsx` (`/settings/security`) — тесты `SettingsPage.test.tsx` и `account.test.tsx` на `?panel=security` и `/settings/security`
- [x] 4.2 i18n `ru.ts`/`en.ts`: `settings.itemChangePassword*` → `settings.itemSecurity*` («Безопасность» / «Пароль и активные сеансы», «Security» / «Password and active sessions»), `password.title` → `security.title` — проверка типов словарей проходит

## 5. Проверка

- [x] 5.1 В `web/`: `npm run format` и `npm run check` зелёные
- [x] 5.2 В браузере: профиль на ширине 360 px — три кнопки футера помещаются без горизонтальной прокрутки; панель «Безопасность» из настроек и из профиля
