## Context

Мотивация — proposal.md, требования — `specs/help-center/spec.md`. В проекте нет ни
справки, ни библиотеки markdown (ни в `crm/web/`, ни на сервере). Ответы, не зависящие от
организации и не читающие БД, уже есть: `/api/sport-catalog/list`
(`routes/SportCatalogRoutes.kt`) отдаёт каталог из кода. Операция описывается в
`typespec/main.tsp`, а `mise run generate` даёт интерфейс `XxxApi`, маршрут `Route.xxxRoutes()`
и zod-контракты для `crm/web` и `cabinet/web`; образец — интерфейс `SportCatalog` в спеке и
`sportCatalogApi()`. Языки — `Lang` (`ru`, `en`), язык сотрудника — `ctx.lang`.

## Goals / Non-Goals

**Goals:**
- Один набор статей и один загрузчик. `assistant-help` берёт их же, ничего не копируя.
- Ошибка в наборе статей (нет файла, нет заголовка) обнаруживается на сборке.

**Non-Goals:**
- Фильтрация статей по правам сотрудника: кому что доступно, статья говорит текстом.
- Хранение статей в БД и редактирование из интерфейса.

## Decisions

### 1. Статьи — ресурсы сервера, оглавление — отдельный файл

```
server/src/main/resources/help/
  ru/
    index.json             # разделы по порядку: title + список id статей
    client-extra-info.md   # «# Заголовок» первой строкой, дальше текст
    ...
  en/                      # тот же набор id, переведённый
```

```json
[{"title": "Клиенты", "articles": ["client-create", "client-extra-info", "client-import"]}]
```

Список ресурсов в jar перечислить нельзя, поэтому порядок и состав задаёт `index.json`,
а файл берётся по `id`. JSON читается уже подключённым kotlinx.serialization, новой
зависимости на сервере нет. Заголовок — первая строка `# …` статьи: так он виден и в самом
файле, и у ассистента.

Набор полный на каждом языке из `Lang` (`ru`, `en`): те же разделы и `id`. Запасного языка
нет — неполный перевод ловит проверка целостности (§2), а не сотрудник.

- *Альтернатива — frontmatter в каждой статье:* порядок разделов всё равно нужно где-то
  задавать, и тогда метаданные лежат в двух местах.
- *Альтернатива — статьи в бандле `crm/web/`:* ассистенту на сервере пришлось бы получать их
  копию из другого модуля.

### 2. `HelpArticles` загружается один раз при старте

`org.athletica.crm.help.HelpArticles`: читает ресурсы в конструкторе (создаётся в `Di.kt`)
и отдаёт `contents(lang)` и `article(lang, id): HelpArticle?`. Это не агрегат и не
проекция: БД не участвует, поэтому пакет отдельный, `help/`, а не `domain/` или `read/`.
Если набор не целостный (id из `index.json` без файла, файл без заголовка, на одном из
языков нет `index.json`, состав `id` на языках различается), конструктор бросает исключение,
и сервер не стартует. Тест `HelpArticlesTest` создаёт `HelpArticles` и дополнительно сверяет
файлы каталога `src/main/resources/help/<lang>` (относительно `server/`, Gradle-проекта) с `index.json`: это ловит файл, забытый в
оглавлении. Ещё он проверяет, что каждая ссылка `/help/<id>` в статьях ведёт на существующую
статью. Так сборка падает раньше, чем деплой.

### 3. Маршруты

В `typespec/main.tsp` — интерфейс по образцу `SportCatalog`:

```
interface Help {
  @route("/help/list") @get list(): HelpListResponse | BadRequest | Unauthorized;
  @route("/help/article") @get article(@query id: string): HelpArticleResponse | BadRequest | Unauthorized;
}
```

- `HelpListResponse` — разделы `{title, articles: [{id, title}]}`;
- `HelpArticleResponse` — `{id, title, section, markdown}`.

`mise run generate` даёт `HelpApi` и `helpRoutes()`. Реализация — `helpApi(helpArticles): HelpApi`
в `routes/HelpRoutes.kt`, регистрация в `Application.kt` под сессией сотрудника, как
`sportCatalogRoutes(sportCatalogApi(), employee)`. Если статьи нет —
`CommonDomainError("HELP_ARTICLE_NOT_FOUND")`, т.е. HTTP 400 по общим правилам. Язык — `ctx.lang`.

### 4. Web: `react-markdown` без HTML

Маршруты `/help` и `/help/$articleId` в `crm/web/src/app/router.tsx` (lazy через
`lazyRouteComponent`, как `ReportsPage`), код — в `crm/web/src/help/`. Пункт
«Справка» — в `AccountMenu`, а не в основной навигации: это не рабочий раздел. Поиск
фильтрует уже загруженное оглавление на клиенте. Статья показывается через `react-markdown`
без `rehype-raw`: встроенный HTML не исполняется, этого достаточно для требования о
безопасном показе, отдельный sanitizer не нужен. Ссылки между статьями пишутся обычным
путём `/help/<id>`: его пропускает `defaultUrlTransform` `react-markdown`, своя схема
(`help:`) была бы вырезана. `components.a` показывает такие ссылки как `Link` роутера,
остальные — обычной ссылкой.

- *Альтернатива — HTML с сервера:* пришлось бы добавить markdown-библиотеку и sanitizer на
  JVM, а `dangerouslySetInnerHTML` противоречит строгим правилам `crm/web/`.

### 5. Статьи пишутся по коду и openspec, названия — из `ru.ts`

Для каждой статьи автор сверяет пункты меню, кнопки и поля со словарём `crm/web/src/i18n/ru.ts`
и с маршрутами, а поведение — со спеками `openspec/specs/*` и кодом. Стартовый набор:

| id | о чём |
|---|---|
| `client-create` | добавить клиента, контакты, дубли |
| `client-extra-info` | своя информация о клиенте: доп. атрибуты и заметки |
| `client-import` | импорт клиентов из таблицы |
| `groups-schedule` | группы, расписание, занятия |
| `memberships` | тарифы и абонементы, списание за посещения |
| `payments` | приём оплаты, баланс клиента |
| `employees-roles` | сотрудники, роли и права |

### 6. Правило для архивации в openspec

```yaml
operations:
  archive:
    guidance:
      - Если изменение меняет то, что видит или делает сотрудник в CRM, обнови или добавь статью в server/src/main/resources/help/ru/ и help/en/ и её место в index.json обоих языков
```

Архивация — момент, когда поведение уже закреплено в спеке. Отдельное правило в CLAUDE.md
легко пропустить.

## Risks / Trade-offs

- [Статьи устаревают при изменении интерфейса] → правило архивации openspec; изменения вне
  openspec остаются риском. Проверку «названия в статье есть в `ru.ts`» не делаем: в тексте
  статьи их не отличить от обычных слов.
- [Новая зависимость `react-markdown` в бандле] → она подгружается только на страницах
  `/help` (lazy route), основной бандл не растёт.
- [Сотрудник без нужного права читает статью о недоступном действии] → статья называет,
  кому доступно действие (требование «Содержание статей»).
