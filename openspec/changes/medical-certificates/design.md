# Design

## Context

- Документы клиента — `client_docs` (`ClientDoc`), меняются через агрегат `Client`
  (`attachDoc`/`deleteDoc` + `save()` разницей). Удаление документа удаляет строку `client_docs`,
  объект в MinIO и строка `uploads` остаются.
- Раздел карточки «Документы» включаемый (`client_card_sections.documents`, по умолчанию выключен).
- Образец настройки организации — `attendance_control_settings` + `AttendanceControls.current()`,
  маршруты `OrgRoutes` (`/attendance-control`, `/attendance-control/update`) без проверки права.
- Образец системной задачи из кабинета — «Это не я»: `SystemContexts.forOrg`, `tasks.new(...)`,
  ссылка `client_app_access.not_me_task_id` (`ON DELETE SET NULL`) как резерв «одна открытая».
- `uploads.uploaded_by` — `NOT NULL REFERENCES users(id)`; `uploadFile` требует
  `EmployeeRequestContext`. Клиент кабинета — `client_app_accounts`, не `users`.
- Маршруты кабинета — `profileGet`/`profilePost` в `ClientAppRoutes` с `ClientProfileContext`;
  multipart-маршрута нет.
- Отдельного права на правку клиента в `UserPermission` нет — карточку правит любой сотрудник.

## Goals / Non-Goals

**Goals:**
- Одно место правила состояния справки, общее для домена и проекций.
- Фильтр списка в SQL с теми же границами, что у состояния в строке.

**Non-Goals:**
- Включение по группам (только организация целиком).
- Напоминания клиенту об окончании справки.
- Очистка файлов в MinIO при удалении документа — как и сейчас для «Документов».
- Мобильные приложения (#351).

## Decisions

### Модуль `domain/medicalcertificates`

```
 medical_certificate_settings (org_id PK, enabled BOOL)
 client_medical_certificates
   client_id PK -> clients, org_id
   valid_until DATE NULL
   doc_id            NULL -> client_docs ON DELETE SET NULL
   pending_upload_id NULL -> uploads
   pending_task_id NULL -> tasks ON DELETE SET NULL
```

- `MedicalCertificateSettings` — по образцу `AttendanceControl` (`enabled`, `withNew`, `save`).
- `MedicalCertificate` — агрегат по `clientId`: `withValidUntil(date, docId?)`,
  `withPending(uploadId)`, `confirm(date, docId)`, `reject()`, `cleared()`; каждая операция возвращает
  новый экземпляр и список заменённых `ClientDocId`, которые нужно удалить.
- Ссылки только по id (`ClientDocId`, `UploadId`, `TaskId`), агрегат `Client` не импортируется.
- Справка на проверке — только `pending_upload_id`, в «Документах» её нет: документом клиента она
  становится при подтверждении. Поэтому её нельзя удалить из «Документов» мимо справки, а
  отклонение и повторная загрузка не трогают `client_docs`.
- Строки нет — справки нет («отсутствует»); строка создаётся при первом изменении.

Альтернатива — колонки в `clients`: отклонена, функция включаемая и не нужна большинству
организаций, а `DbClient` и так тяжёлый.

### Оркестрация — `usecases/medicalcertificates`

Usecase держит в одной транзакции два агрегата: `Client` (документы) и `MedicalCertificate`.
Например, `confirm`: проверить настройку → `client.attachDoc(...)` из `pending_upload_id` с
названием «Медицинская справка» → `certificate.confirm(date, docId)` → удалить заменённые документы
через `client.deleteDoc(...)` → `save()` обоих → завершить задачу. Загрузка клиентом: `uploadFile` →
`withPending(uploadId)` → задача под `SystemContexts.forOrg`, если `pending_task_id` пуст или задача
завершена. Загрузку из кабинета журнал действий не пишет; задачу создаёт и завершает системный актор.

### Выключение настройки

Выключить настройку нельзя, пока есть открытые задачи «Подтвердите медицинскую справку»
(`pending_task_id` со статусом не `COMPLETED`): `POST /org/medical-certificates/update` отвечает
`MEDICAL_CERTIFICATES_HAS_OPEN_TASKS` с их числом. Иначе после выключения задачи висели бы без
возможности подтвердить справку. Справка на проверке без открытой задачи выключению не мешает и
после повторного включения остаётся на проверке.

Задачу при подтверждении/отклонении завершает система (`SystemContexts.forOrg`), а не сотрудник:
у тренера без `CAN_MANAGE_TASKS` нет права завершить чужую задачу без исполнителя, а
подтверждать справку ему можно.

### Правило состояния — на сервере, вне `shared`

`core/medicalcertificates/MedicalCertificateRule.kt`: константа `EXPIRING_SOON_DAYS = 14`,
функция `state(validUntil: LocalDate?, today: LocalDate): MedicalCertificateState` и
SQL-фрагменты фильтров (`EXPIRED`, `EXPIRING_SOON`, `MISSING`, `PENDING`), собранные из той же
константы с параметром `:today`. `core/` можно использовать и из `domain/`, и из `read/`.

В `shared` — только форма ответа:

```kotlin
sealed interface MedicalCertificateStateSchema {
    data object Missing
    data class Valid(val until: LocalDate, val expiringSoon: Boolean)
    data class Expired(val until: LocalDate)
}
data class MedicalCertificateSchema(
    val state: MedicalCertificateStateSchema,
    val document: UploadLinkSchema?, val pendingDocument: UploadLinkSchema?,
)
```

Альтернатива — правило в `shared`, как `ActiveStatus`: отклонена по решению владельца — состояние
приходит готовым, клиентам (web, cabinet, mobile) не нужно повторять расчёт.

«Сегодня» — из запроса (`OrgCalendar` в routes), а не `now()` базы, как у остальных проекций.

### Чтение

- Карточка клиента: справка — поле ответа карточки (`null` при выключенной настройке),
  ссылки подписывает MinIO в routes.
- Список: `DbClientListView` — `LEFT JOIN client_medical_certificates` и
  `medical_certificate_settings`, фильтр `ClientListQuery.medicalCertificate`, колонка сортировки
  `MEDICAL_CERTIFICATE` (`valid_until NULLS LAST` в обоих направлениях).
- Кабинет: `read/clientapp/ClientAppMedicalCertificateView` с проверкой подключённого доступа в
  том же SQL (`CONNECTED_ACCESS_IDS`).

### Загрузка от имени клиента

Миграция: `uploads.uploaded_by` становится `NULL`, добавляется
`uploaded_by_client_account UUID NULL REFERENCES client_app_accounts`, `CHECK` — ровно один автор.
`uploadFile` делится на сохранение байтов с ключом объекта и запись метаданных с автором;
CRM-вариант пишет сотрудника, кабинет — аккаунт. Маршрут кабинета `POST /medical-certificate/upload`
— multipart с `orgId`/`clientId` в полях формы; проверка подключённого доступа — как в `profilePost`.
Ограничения на границе: до 10 МБ — лимитом чтения multipart, а не после чтения файла целиком;
`image/jpeg`, `image/png`, `image/heic`, `application/pdf` — по сигнатуре файла, а не по
`Content-Type` клиента.

### Маршруты CRM

- `GET /org/medical-certificates`, `POST /org/medical-certificates/update` — настройка.
- `POST /clients/medical-certificate/set` (`clientId`, `validUntil`, `uploadId?`),
  `/clear`, `/confirm` (`clientId`, `validUntil`), `/reject` (`clientId`).

## Risks / Trade-offs

- [Фильтр и состояние в строке разойдутся] → оба строятся из `MedicalCertificateRule`; DB-тест на
  граничных датах проверяет, что каждый клиент из фильтра имеет в строке ожидаемое состояние.
- [Файлы удалённых справок остаются в MinIO] → то же поведение, что у «Документов»; очистка
  сиротских `uploads` — отдельная задача.
- [Изменение `uploads` затрагивает все загрузки] → миграция только ослабляет ограничение;
  прогнать `mise run e2e`.
- [Change `client-app-chat` тоже загружает файлы от клиента через `uploads`, но автора не решает]
  → загрузка от имени аккаунта кабинета делается здесь общей; кто влит вторым, переиспользует её.
- [HEIC браузеры не показывают] → в CRM такой документ открывается скачиванием; конвертация —
  отдельная задача, если понадобится.
- [Клиент спамит загрузками] → одна ожидающая справка и одна открытая задача на клиента;
  повторная загрузка заменяет файл.

## Migration Plan

Одна Liquibase-миграция: две новые таблицы и изменение `uploads`. Настройка по умолчанию
выключена — существующие организации ничего не замечают. Откат — выключить настройку; схема
обратно совместима.
