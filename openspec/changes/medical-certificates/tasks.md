# Tasks

## 1. Схема и правило состояния

- [ ] 1.1 Liquibase-миграция: `medical_certificate_settings`, `client_medical_certificates` (FK `ON DELETE SET NULL` на `client_docs` и `tasks`, `pending_upload_id` на `uploads`), `uploads.uploaded_by` → `NULL` + `uploaded_by_client_account` + `CHECK` одного автора; сервер стартует, существующие тесты загрузки проходят
- [ ] 1.2 `core/medicalcertificates/MedicalCertificateRule.kt`: `EXPIRING_SOON_DAYS = 14`, `state(validUntil, today)`, SQL-фрагменты фильтров из той же константы; unit-тест сценариев «Последний день», «Вчера», «Граница «скоро»»

## 2. Домен

- [ ] 2.1 `domain/medicalcertificates`: `MedicalCertificateSettings`/`DbMedicalCertificateSettings` (по умолчанию выключено); DB-тест «новая организация — выключено», «сохранение и чтение»
- [ ] 2.2 Агрегат `MedicalCertificate` + `DbMedicalCertificates.byClient`: `withValidUntil`, `withPending(uploadId)`, `confirm(date, docId)`, `reject`, `cleared`, каждая возвращает заменённые документы; domain-тесты: новая справка с документом заменяет старый, без документа — оставляет, ручное удаление документа обнуляет ссылку и сохраняет срок

## 3. Команды

- [ ] 3.1 `usecases/medicalcertificates`: установка/снятие срока сотрудником с документом (документ «Медицинская справка» в `client_docs`, удаление заменённого), аудит; ошибка `MEDICAL_CERTIFICATES_DISABLED` при выключенной настройке; usecase-тесты сценариев требования «Сотрудник задаёт срок справки»
- [ ] 3.2 Подтверждение и отклонение: подтверждение создаёт документ «Медицинская справка» из файла на проверке и заменяет текущую справку, отклонение только сбрасывает файл на проверке; завершение задачи системой, `NO_PENDING_MEDICAL_CERTIFICATE`; usecase-тесты «Подтверждение», «Отклонение», подтверждение тренером без `CAN_MANAGE_TASKS`
- [ ] 3.3 Загрузка от имени аккаунта кабинета: разделить `uploadFile` на сохранение объекта и запись метаданных с автором-сотрудником или аккаунтом; тест, что CRM-загрузка не изменилась, а загрузка аккаунтом пишет `uploaded_by_client_account`
- [ ] 3.4 Загрузка справки клиентом: файл на проверке в `pending_upload_id` без записи в `client_docs` и в журнал действий, замена при повторной загрузке, задача «Подтвердите медицинскую справку» под `SystemContexts.forOrg` не больше одной открытой; тесты «Первая загрузка», «Повторная загрузка», «Задачу закрыли вручную», выключенная настройка
- [ ] 3.5 Выключение настройки: отказ `MEDICAL_CERTIFICATES_HAS_OPEN_TASKS` с числом открытых задач на подтверждение; тесты «Выключение при открытой задаче», выключение при справке на проверке без открытой задачи проходит

## 4. Чтение и маршруты

- [ ] 4.1 Схемы в `shared` (`MedicalCertificateStateSchema`, `MedicalCertificateSchema`, запросы set/clear/confirm/reject, настройка); поле справки в ответе карточки клиента (`null` при выключенной настройке), ссылки подписывает MinIO в routes; тест маршрута карточки
- [ ] 4.2 `DbClientListView`: справка в строке, фильтр `medicalCertificate` (missing/expiring/expired/pending) и сортировка `valid_until NULLS LAST` в обоих направлениях, игнор при выключенной настройке; DB-тест граничных дат из спецификации `client-list` и согласованности фильтра со строкой
- [ ] 4.3 Маршруты CRM: `/org/medical-certificates` (+ `/update`) в `OrgRoutes`, `/clients/medical-certificate/{set,clear,confirm,reject}` в `ClientsRoutes`; нормализация запроса списка в routes
- [ ] 4.4 Кабинет: `read/clientapp/ClientAppMedicalCertificateView` с `CONNECTED_ACCESS_IDS`, `GET /medical-certificate` и multipart `POST /medical-certificate/upload` (≤ 10 МБ лимитом чтения multipart, jpeg/png/heic/pdf по сигнатуре файла, иначе `INVALID_FILE`); DB-тест «Чужой клиент» → `CLIENT_NOT_FOUND`, тест маршрута на `.zip` и 11 МБ
- [ ] 4.5 Перегенерировать контракты: `cd web && npm run contracts` и контракт кабинета; закоммитить `generated/`

## 5. Web (CRM)

- [ ] 5.1 Настройки «Клиенты» → «Медицинские справки» (переключатель, пояснение, поиск по «справка»/«медицинская», сообщение об открытых задачах при отказе выключения); строки в `ru.ts`/`en.ts`; vitest
- [ ] 5.2 Карточка клиента: блок «Медицинская справка» (метки состояний, ссылка на документ, «Указать срок» с датой и файлом и предупреждением о замене), справка на проверке с «Подтвердить»/«Отклонить»; vitest сценариев `web-client/medical-certificates`
- [ ] 5.3 Строка справки в «Требует внимания» (просрочена / заканчивается / нет / на проверке) с действием в панель; vitest «Просроченная справка», «Настройка выключена»
- [ ] 5.4 Список клиентов: фильтр «Справка» (чип, бейдж, search-параметр через zod) и колонка «Справка» с сортировкой, не по умолчанию; vitest

## 6. Кабинет

- [ ] 6.1 Блок справки: состояние, дата, скачивание документа, «на проверке», загрузка фото/PDF с телефона (камера через `accept="image/*,application/pdf"`), ошибки из словаря; работает на 360 px; vitest

## 7. Проверка

- [ ] 7.1 `./gradlew build`, `./gradlew ktlintFormat`; в `web/` и `cabinet/` — `npm run format` и `npm run check` проходят
- [ ] 7.2 `mise run e2e` проходит (изменена загрузка файлов); добавить e2e-сценарий «клиент загрузил справку → менеджер подтвердил» в `e2e/tests/`
