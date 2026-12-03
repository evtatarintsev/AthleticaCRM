## 1. Статьи и загрузка на сервере

- [x] 1.1 `help/HelpArticles` (design §1–2): чтение `help/<lang>/index.json` (kotlinx.serialization) и статей для каждого `Lang`, заголовок — первая строка `# …`, исключение при неполном наборе или разном составе `id` на языках; создать в `Di.kt`. Тест `HelpArticlesTest`: на каждом языке каждая статья из оглавления читается с заголовком, каждый файл `src/main/resources/help/<lang>/*.md` есть в `index.json`, состав `id` на `ru` и `en` совпадает, каждая ссылка `/help/<id>` в статьях ведёт на существующую статью, неизвестный `id` → `null`
- [x] 1.2 Модели `HelpListResponse`, `HelpArticleResponse` и интерфейс `Help` (`/help/list`, `/help/article` с `@query id`) в `typespec/main.tsp` (design §3), `mise run generate`; реализация `helpApi(helpArticles): HelpApi` в `routes/HelpRoutes.kt` (ошибка `HELP_ARTICLE_NOT_FOUND`), регистрация `helpRoutes(...)` в `Application.kt` под сессией сотрудника. Тест маршрутов: оглавление и статья с сессией, 401 без сессии, неизвестный `id` → `HELP_ARTICLE_NOT_FOUND`
- [x] 1.3 `mise run generate`, закоммитить `server/.../api/generated/`, `crm/web/src/api/generated/` и `cabinet/web/src/api/generated/`

## 2. Стартовые статьи

- [x] 2.1 `help/ru/index.json` и статьи из design §5. Ссылки между статьями — путём `/help/<id>`. Для каждой статьи сверить пункты меню и кнопки с `crm/web/src/i18n/ru.ts` и маршрутами, поведение — со спеками `openspec/specs/*` и кодом; указать, кому доступно действие; в `client-extra-info` — что встроенного поля нет, доп. атрибуты (Настройки → Дополнительные атрибуты) и заметки клиента. Проверка: `HelpArticlesTest` проходит, текст каждой статьи прочитан по свежему интерфейсу на `mise run server`
- [x] 2.2 `help/en/index.json` и перевод каждой статьи из 2.1; названия пунктов меню и кнопок — из `crm/web/src/i18n/en.ts`. Проверка: `HelpArticlesTest` проходит, статьи прочитаны в английском интерфейсе

## 3. Раздел «Справка» в web

- [x] 3.1 Добавить `react-markdown` в `crm/web/package.json`; `crm/web/src/help/HelpPage.tsx` (оглавление по разделам, поиск по заголовку без учёта регистра, пустые разделы скрыты) и `HelpArticlePage.tsx` (markdown без HTML, ссылки `/help/<id>` — `Link` роутера через `components.a`, «Статья не найдена» со ссылкой на оглавление), lazy-маршруты `/help` и `/help/$articleId` (`lazyRouteComponent`) в `crm/web/src/app/router.tsx`, пункт «Справка» в `AccountMenu`, строки в `ru.ts`/`en.ts`. Vitest: поиск «атрибут» оставляет нужную статью и скрывает пустые разделы, `<script>` в markdown не попадает в DOM, ссылка `/help/<id>` в статье ведёт на `/help/<id>`, неизвестный `id` показывает «Статья не найдена»
- [x] 3.2 Проверить в браузере на `mise run server` и dev-сервере `crm/web`: открыть справку из меню аккаунта, найти статью, открыть её по прямой ссылке

## 4. Правило для openspec

- [x] 4.1 Добавить в `openspec/config.yaml` `operations.archive.guidance` из design §6; проверка: `openspec context --json` и `openspec validate --all` проходят без ошибок конфигурации

## 5. Проверка

- [x] 5.1 В `server/` — `./gradlew build`, `./gradlew ktlintFormat`; в `crm/web/` — `npm run format` и `npm run check`; из корня — `mise run typespec-test` и `mise run generate` без расхождений в сгенерированном коде
