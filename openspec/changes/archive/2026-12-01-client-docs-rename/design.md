# Design

## Context

Документы клиента — часть агрегата клиента. Есть `ActiveClient.attachDoc` и `deleteDoc`, у них есть обёртка аудита `AuditActiveClient`. `DbClient.save()` сравнивает текущие документы с `loadedDocIds`, удаляет и вставляет строки `client_docs`, но существующие строки не обновляет. Маршрут `attach` передаёт `request.name: String` в `clientDoc(...)` без проверки, а колонка — `VARCHAR(255)`: слишком длинное имя падает в БД ошибкой 500.

В вебе плитку рисует общий `AttachmentTile` из `AttachmentList`, подпись — это `<span class="truncate">` вне кнопки плитки. Удаление уже сделано по схеме «необязательный колбэк» (`onRemove`).

## Goals / Non-Goals

**Goals:**
- Переименование сделать операцией агрегата клиента, по тому же образцу, что attach и delete, с аудитом.
- Одна проверка названия для attach и rename.
- Инлайн-редактирование в общем `AttachmentList`, включаемое колбэком.

**Non-Goals:**
- Новые права (`CAN_MANAGE_CLIENT_DOCS` и т.п.): сейчас права на документы не проверяются, это отдельная тема.
- Переименование вложений задач и кабинета клиента.
- Отдельный компонент `Textarea` в `components/ui`.

## Decisions

**1. Value class `ClientDocName` в `domain/clients`, разбор в маршруте, не в сериализаторе.**
Smart constructor `ClientDocName.from(value)`: обрезает пробелы, `ensure` на непустое (`DOC_NAME_REQUIRED`) и на длину ≤ 255 (`DOC_NAME_TOO_LONG`), ошибки — `CommonDomainError` с текстом из `Messages`. В `AttachClientDocRequest` и `RenameClientDocRequest` поле `name` остаётся `String`, маршрут вызывает `ClientDocName.from(request.name)` внутри своего `Raise`.
*Почему не кастомный `KSerializer`, как у `NonBlankName`:* ошибка десериализации тела в Ktor не превращается в `DomainError`. `StatusPages` ловит её как `Throwable` и отвечает 500 без кода, а спека требует HTTP 400 с `DOC_NAME_REQUIRED` / `DOC_NAME_TOO_LONG`. Тип живёт на сервере: вебу достаточно константы 255 для обрезки имени файла.
`ClientDoc.name` в домене становится `ClientDocName`. Из БД название читается через `ClientDocName.fromDb` без повторной проверки (как `LeadSourceDescription.fromDb`): туда оно попадает только через `from`.

**2. `ActiveClient.renameDoc(docId, name): ActiveClient` + запись изменённых названий в `save()`.**
`DbClient` хранит не `loadedDocIds: Set`, а `loadedDocNames: Map<ClientDocId, ClientDocName>`. `save()` дополнительно выполняет `UPDATE client_docs SET name = :name WHERE id = :id AND client_id = :clientId` для документов, у которых название отличается от загруженного. Отдельный метод репозитория вроде `clientDocs.rename()` отвергнут: он обошёл бы агрегат и его обёртку аудита.
`AuditActiveClient.renameDoc`: документа нет у клиента → `DOC_NOT_FOUND`, как в `deleteDoc`. Название не изменилось → возвращается тот же клиент без события. Иначе — `AuditEvent(UPDATE, "client_doc", docId, {uploadId, name})`. Журнал действий уже показывает `client_doc` по `cd.name`, поэтому событие отобразится без правок проекции.

**3. Маршрут `POST /clients/docs/rename`** — `RenameClientDocRequest(clientId, docId, name)`, тело такое же, как у attach и delete: `clients.activeById(...).renameDoc(...).save()` в транзакции. Архивный клиент отклоняется в `activeById`.

**4. Веб: `onRename` в `AttachmentList`, состояние редактирования в `AttachmentTile`.**
`AttachmentList` получает `onRename?: (item, name) => Promise<string | null>`: результат — текст ошибки или `null` при успехе. `renameLabel?: (name) => string` — по аналогии с `removeLabel`. Без `onRename` подпись — обычный текст, как в задачах.
В плитке локальное состояние `editing | saving | error`. Подпись — `<button>` с названием и иконкой `PencilIcon` (`text-muted-foreground/60`, при hover и focus-visible — `text-foreground`). В режиме редактирования — нативный `<textarea>`: высота = `scrollHeight` на каждый ввод (работает во всех браузерах, в отличие от `field-sizing: content`), `select()` при открытии. Enter без Shift и blur сохраняют, Esc отменяет. Если результат после `trim()` пустой или совпадает с текущим названием, поле просто закрывается. На время запроса `disabled`. Ошибка показывается под полем, поле остаётся открытым.
`ClientDocumentsSection` реализует `onRename` через `api.call("clients/docs/rename", …)` + `onChanged()`, ошибку переводит в текст через `apiErrorMessage`. При загрузке название — `file.name.slice(0, 255)`.

**5. Подпись целиком.** В `AttachmentTile` `truncate` заменяется на `break-words` (`overflow-wrap: anywhere` — чтобы переносились и длинные имена без пробелов). `title` у подписи больше не нужен: текст и так виден целиком.

## Risks / Trade-offs

- [Высокие подписи растягивают ряд сетки] → Это допустимо: сетка `auto-fill` выравнивает плитки по верху, а длинные названия встречаются редко.
- [Blur сохраняет случайную правку] → Так ведут себя Finder и Drive; Esc отменяет, а неизменённый текст не отправляется.
- [`slice(0, 255)` режет по UTF-16, а не по символам Postgres] → Postgres считает символы, и 255 единиц UTF-16 никогда не дают больше 255 символов. Разрыв суррогатной пары у эмодзи теоретически возможен, но на практике в именах файлов это почти не встречается.
- [Ошибка десериализации тела — 500] → Это проблема всего API, здесь мы её обходим (решение 1), а не исправляем.
