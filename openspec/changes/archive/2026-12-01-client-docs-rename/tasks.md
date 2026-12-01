# Tasks

## 1. Название документа и переименование на сервере

- [x] 1.1 Добавить `ClientDocName` (smart constructor: trim, `DOC_NAME_REQUIRED`, `DOC_NAME_TOO_LONG` при > 255, сообщения в `Messages` ru/en) в `domain/clients`, перевести `ClientDoc.name` на этот тип и читать значения из БД через `ClientDocName.fromDb`; проверить тестом на граничные значения (пусто, пробелы, 255 и 256 символов)
- [x] 1.2 В маршруте `/clients/docs/attach` разбирать `request.name` через `ClientDocName.from`; проверить тестом в `DbClientsTest` или тестом маршрута, что `  Договор  ` сохраняется как `Договор`, а 256 символов отклоняются без вставки
- [x] 1.3 Добавить `ActiveClient.renameDoc(docId, name)` в `Client.kt`, `DbClient` (замена `loadedDocIds` на `loadedDocNames`, `UPDATE client_docs` для изменённых названий в `save()`) и `AuditActiveClient` (`DOC_NOT_FOUND`; событие `UPDATE client_doc` только при изменении); проверить тестами в `DbClientsTest`: переименование сохраняется, файл и `createdAt` не меняются, чужой `docId` → `DOC_NOT_FOUND`, одно и то же название не пишет событие аудита
- [x] 1.4 Добавить `RenameClientDocRequest` в `shared` и маршрут `POST /clients/docs/rename` в `ClientsRoutes.kt`; проверить, что `./gradlew build` и `./gradlew ktlintFormat` проходят

## 2. Веб-клиент

- [x] 2.1 Перегенерировать контракты (`cd web && npm run contracts`) и проверить, что в `web/src/api/generated/contracts.ts` появился `clients/docs/rename`
- [x] 2.2 В `AttachmentTile` заменить `truncate` подписи на перенос (`break-words`, `overflow-wrap: anywhere`) и убрать `title`; проверить тестом в `AttachmentList.test.tsx`, что у подписи нет класса `truncate`
- [x] 2.3 Добавить в `AttachmentList`/`AttachmentTile` необязательные `onRename` и `renameLabel`: подпись-кнопка с приглушённым карандашом, `textarea` с автовысотой и выделением, Enter/blur — сохранение, Esc — отмена, пустое или неизменённое название — закрытие без вызова, `disabled` во время сохранения, ошибка под полем; строки в `ru.ts`/`en.ts`; проверить тестами в `AttachmentList.test.tsx` все сценарии «Сохранение и отмена редактирования названия» и отсутствие карандаша без `onRename`
- [x] 2.4 В `ClientDocumentsSection` передать `onRename` (вызов `clients/docs/rename`, `onChanged`, текст ошибки через `apiErrorMessage`) и обрезать название по умолчанию до 255 символов (`file.name.slice(0, 255)`); проверить, что `npm run format` и `npm run check` в `web/` проходят

## 3. Проверка целиком

- [ ] 3.1 Запустить сервер и веб, в карточке клиента загрузить изображение, переименовать его в «Справка от врача», проверить подпись целиком, событие в журнале действий и отсутствие карандаша у вложений задачи
