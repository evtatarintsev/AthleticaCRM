# Design

## Context

- `ChangePasswordSheet` — `EditSheet` с `EditSheetForm`; после успеха вызывает `close()`.
- `SessionsSheet` — `EditSheet`, внутри `SessionsList`, который сам оборачивает разметку в
  `EditSheetBody` (скелетон, ошибка, список), держит запрос `auth/sessions` и `ConfirmDialog`.
- `EditSheetForm` рендерит футер только с «Отмена» / «Сохранить» (`justify-end`); вложенные
  панели передаются через `nested` и рендерятся вне `<form>`.
- Панели настроек открываются по `?panel=<key>` (`settingsSearch.ts`), короткий адрес
  `/settings/<key>` перенаправляет на него (`router.tsx`, `settingsPanelRedirect`).
- Сервер при смене пароля уже завершает остальные сеансы (`sessions.deleteOthers`).

## Goals / Non-Goals

**Goals:** одна панель «Безопасность» из двух существующих без нового кода списка сеансов.

**Non-Goals:** изменения API и сервера; сеансы в карточке сотрудника (`EmployeeCardSheet`
использует только `SessionRow`); редирект со старых адресов `change-password` (продакшена нет).

## Decisions

- **`SecuritySheet` вместо `ChangePasswordSheet`** (файл переименовывается): форма пароля как
  была, в теле `EditSheetForm` под полями — `SessionsList`. `submitLabel = t("profile.changePassword")`
  («Сменить пароль»). Альтернатива — две отдельные области с разными футерами — сложнее и
  не нужна.
- **`SessionsList` выносится в `account/SessionsList.tsx`** и больше не оборачивает себя в
  `EditSheetBody`: возвращает фрагмент/`section`, потому что тело уже даёт `EditSheetForm`.
  Кнопки внутри — `type="button"`, чтобы не отправлять форму пароля. `ConfirmDialog` рендерится
  порталом, вложенность в `<form>` ему не мешает. `SessionsSheet.tsx` удаляется.
- **После успеха**: `form.reset()`, `toast.success`, `queryClient.invalidateQueries` по ключу
  `auth/sessions` (тот же `apiQuery(api, branchId, "auth/sessions")`). `close()` больше не
  вызывается. После `reset` форма не «грязная» — закрытие без подтверждения.
- **Слот слева в футере**: `EditSheetForm` получает необязательный `secondaryAction?: ReactNode`.
  Если он задан, футер — `justify-between`, слева слот, справа группа «Отмена»/«Сохранить»; без
  него разметка прежняя (`justify-end`), остальные формы не меняются. Альтернатива — передавать
  весь футер — ломает единообразие кнопок.
- **Профиль**: две `variant="link"` кнопки удаляются; `secondaryAction` — `Button`
  `type="button" variant="ghost"` «Сменить пароль», открывает `SecuritySheet` через `nested`.
  Состояние `sessionsOpen` удаляется.
- **Настройки**: ключ панели `change-password` → `security` в `settingsSearch.ts`,
  `SettingsPage.tsx` (иконка `ShieldIcon`) и маршрут `/settings/security` в `router.tsx`.
- **i18n**: `settings.itemChangePassword*` → `settings.itemSecurity*` («Безопасность» /
  «Пароль и активные сеансы», «Security» / «Password and active sessions»);
  `password.title` → `security.title`; `sessions.title` остаётся (заголовок раздела в карточке
  сотрудника); `profile.changePassword` («Сменить пароль») — подпись и кнопки в профиле, и
  кнопки отправки в панели, нового ключа не нужно.

## Risks / Trade-offs

- [Enter в поле пароля отправляет форму, пока фокус в списке сеансов нет] → кнопки списка
  `type="button"`, Enter на них не отправляет форму; проверяется тестом.
- [Футер в узкой панели на телефоне: три кнопки в строку] → кнопки короткие; при нехватке места
  `flex-wrap`, проверить на 360 px.
- [Пользователь ждёт, что после смены пароля панель закроется] → toast и пустые поля явно
  показывают результат; закрыть — «Отмена» или крестик.
