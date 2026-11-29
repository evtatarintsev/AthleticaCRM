## 1. Статьи и загрузка на сервере

- [ ] 1.1 `help/HelpArticles` (design §1–2): чтение `help/<lang>/index.yaml` и статей, заголовок — первая строка `# …`, запасной язык `ru`, исключение при неполном наборе; создать в `Di.kt`. Тест `HelpArticlesTest`: каждая статья из оглавления читается с заголовком, каждый файл `src/main/resources/help/ru/*.md` есть в `index.yaml`, для `en` без перевода отдаётся русская статья, неизвестный `id` → `null`
- [ ] 1.2 Схемы `HelpListResponse`, `HelpArticleRequest`, `HelpArticleResponse` в `shared/.../api/schemas/help/` и `routes/HelpRoutes.kt` (`/api/help/list`, `/api/help/article`, ошибка `HELP_ARTICLE_NOT_FOUND`), регистрация в `Application.kt`. Тест маршрутов: оглавление и статья с сессией, 401 без сессии, неизвестный `id` → `HELP_ARTICLE_NOT_FOUND`
- [ ] 1.3 Перегенерировать контракты `cd web && npm run contracts`, закоммитить `web/src/api/generated/`

## 2. Стартовые статьи

- [ ] 2.1 `help/ru/index.yaml` и статьи из design §5. Для каждой статьи сверить пункты меню и кнопки с `web/src/i18n/ru.ts` и маршрутами, поведение — со спеками `openspec/specs/*` и кодом; указать, кому доступно действие; в `client-extra-info` — что встроенного поля нет, доп. атрибуты (Настройки → Дополнительные атрибуты) и заметки клиента. Проверка: `HelpArticlesTest` проходит, текст каждой статьи прочитан по свежему интерфейсу на `mise run server`

## 3. Раздел «Справка» в web

- [ ] 3.1 Добавить `react-markdown` в `web/package.json`; `web/src/help/HelpPage.tsx` (оглавление по разделам, поиск по заголовку без учёта регистра, пустые разделы скрыты) и `HelpArticlePage.tsx` (markdown без HTML, ссылки `help:<id>` → `/help/<id>`, «Статья не найдена» со ссылкой на оглавление), lazy-маршруты `/help` и `/help/$articleId` в `app/router.tsx`, пункт «Справка» в `AccountMenu`, строки в `ru.ts`/`en.ts`. Vitest: поиск «атрибут» оставляет нужную статью и скрывает пустые разделы, `<script>` в markdown не попадает в DOM, неизвестный `id` показывает «Статья не найдена»
- [ ] 3.2 Проверить в браузере на `mise run server` и dev-сервере web: открыть справку из меню аккаунта, найти статью, открыть её по прямой ссылке

## 4. Правило для openspec

- [ ] 4.1 Добавить в `openspec/config.yaml` `operations.archive.guidance` из design §6; проверка: `openspec context --json` и `openspec validate --all` проходят без ошибок конфигурации

## 5. Проверка

- [ ] 5.1 `./gradlew build`, `./gradlew ktlintFormat`, в `web/` — `npm run format` и `npm run check` проходят
