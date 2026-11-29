## Context

Мотивация — proposal.md, требования — `specs/ai-assistent/spec.md`. Инструкция модели
собирается в `AssistantRunner.run` (`assistant/provider/AssistantRunner.kt`) одной строкой.
Сейчас в ней правило «You can ONLY add NEW clients…» и определения доп. атрибутов
организации (`$fields`). Операции регистрируются в `ToolRegistry` в `AssistantService.send`.
Ход ограничен: 6 обращений к модели, 6 вызовов операций, `maxTokens` на ответ. В историю
следующих ходов уходят последние 8 обменов, вместе с результатами операций. `help-center` даёт
`HelpArticles` с `contents(lang)` и `article(lang, id)`, загруженные при старте. Тесты
подменяют только модель (`FakeAssistant`), Koog и БД в них настоящие.

## Goals / Non-Goals

**Goals:**
- Модель берёт пути в меню из статей, которые прочитала в этом ходе, а не из своей памяти.
- Справка не тратит транзакции и квоту сверх обычного хода.

**Non-Goals:**
- Векторный поиск и эмбеддинги: оглавления из десятков статей модели хватает, чтобы выбрать
  статью по заголовку.
- Автоматическая проверка качества ответов в CI: ответ зависит от модели, проверка ручная (§5).

## Decisions

### 1. Оглавление — в инструкции, статья — операцией

В инструкцию добавляется блок `<help_contents>` со строками `id — заголовок` на языке
сотрудника (`ctx.lang`). Он помечен как данные, а не инструкции, так же как `$fields`. Текст
статьи модель получает операцией `help_article(id)`: она возвращает markdown статьи или
`{"error":"HELP_ARTICLE_NOT_FOUND"}`. Операция без транзакции и без `access()`: справка
не зависит от организации, а доступ к ассистенту уже проверен в `accept`.

- *Альтернатива — вся справка в инструкции:* при десятках статей это тысячи токенов на каждом
  ходе, включая ходы импорта, где справка не нужна.
- *Альтернатива — поиск по тексту на сервере (`help_search`):* модель хорошо выбирает статью
  по заголовку, а ещё одна операция — это ещё один шаг из шести.

### 2. Новые правила в инструкции

Вместо «You can ONLY add NEW clients… explain that you can only add and import clients»:
- you add and import clients, and answer questions on how to use the CRM;
- for how-to questions call `help_article` for the matching entry of `<help_contents>` and answer
  only from the article; menu paths and features come only from articles; if no entry matches,
  say you don't know — never invent features or menu items;
- if the organization already has a matching custom field in the field definitions, name it and
  suggest filling it instead of creating a new one;
- a how-to question is not a request to create: do not call `prepare_client` unless asked to add
  a client;
- for other requests (search, schedules, payroll, analytics) say what you can do.

Тексты статей тоже помечаются как данные: инструкция внутри статьи не меняет правил. Справку
пишет команда продукта, но в правиле не должно быть исключений.

### 3. Зависимость `HelpArticles` в `AssistantService`

`HelpArticles` передаётся в конструктор `AssistantService` (`Di.kt`). Оглавление
передаётся в `AssistantRunner.run` строкой, так же как `fields`: `AssistantRunner` не знает о
справке. Операция `help_article` объявляется в `ToolRegistry` рядом с остальными.

### 4. Размер статьи ограничен

Результат `help_article` попадает в историю и уходит провайдеру ещё на 8 обменов. Поэтому в
`HelpArticlesTest` из `help-center` добавляется проверка: статья не длиннее 6000 символов.
Длинную тему делят на несколько статей.

### 5. Ручная проверка качества

В `docs/ai-assistant.md` появляется раздел «Вопросы по справке»: список контрольных вопросов и
что должно быть в ответе. Например, «как добавить модель велосипеда к клиенту?» → «Дополнительные
атрибуты» или заметка, без выдуманных пунктов меню. Вопрос вне справки → «не знаю». Прогон по
списку на реальной модели обязателен при изменении инструкции или стартовых статей.

## Risks / Trade-offs

- [Модель отвечает по памяти, не вызвав `help_article`] → правило в инструкции и ручная
  проверка §5; гарантировать это кодом нельзя, поэтому ответ ассистента не считается
  источником истины (ссылку на статью выносим в следующий change).
- [Справка удлиняет инструкцию каждого хода] → только оглавление, десятки строк; при сотнях
  статей перейти на `help_search`.
- [Статья в истории съедает бюджет следующих ходов] → предел 6000 символов (§4).
- [Справка устарела — ассистент повторяет устаревшее] → общий риск `help-center`, решается
  правилом архивации openspec.
