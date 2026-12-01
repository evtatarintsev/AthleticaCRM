## 1. Статьи и загрузка на сервере

- [ ] 1.1 `help/HelpArticles` (design §1–2): чтение `help/<lang>/index.json` (kotlinx.serialization) и статей для каждого `Lang`, заголовок — первая строка `# …`, исключение при неполном наборе или разном составе `id` на языках; создать в `Di.kt`. Тест `HelpArticlesTest`: на каждом языке каждая статья из оглавления читается с заголовком, каждый файл `src/main/resources/help/<lang>/*.md` есть в `index.json`, состав `id` на `ru` и `en` совпадает, каждая ссылка `/help/<id>` в статьях ведёт на существующую статью, неизвестный `id` → `null`
- [ ] 1.2 Схемы `HelpListResponse`, `HelpArticleRequest`, `HelpArticleResponse` в `shared/.../api/schemas/help/` и `routes/HelpRoutes.kt` (`/api/help/list`, `/api/help/article`, ошибка `HELP_ARTICLE_NOT_FOUND`), регистрация в `Application.kt`. Тест маршрутов: оглавление и статья с сессией, 401 без сессии, неизвестный `id` → `HELP_ARTICLE_NOT_FOUND`
- [ ] 1.3 Перегенерировать контракты `cd web && npm run contracts`, закоммитить `web/src/api/generated/`

## 2. Стартовые статьи

- [ ] 2.1 `help/ru/index.json` и статьи из design §5. Ссылки между статьями — путём `/help/<id>`. Для каждой статьи сверить пункты меню и кнопки с `web/src/i18n/ru.ts` и маршрутами, поведение — со спеками `openspec/specs/*` и кодом; указать, кому доступно действие; в `client-extra-info` — что встроенного поля нет, доп. атрибуты (Настройки → Дополнительные атрибуты) и заметки клиента. Проверка: `HelpArticlesTest` проходит, текст каждой статьи прочитан по свежему интерфейсу на `mise run server`
- [ ] 2.2 `help/en/index.json` и перевод каждой статьи из 2.1; названия пунктов меню и кнопок — из `web/src/i18n/en.ts`. Проверка: `HelpArticlesTest` проходит, статьи прочитаны в английском интерфейсе

## 3. Раздел «Справка» в web

- [ ] 3.1 Добавить `react-markdown` в `web/package.json`; `web/src/help/HelpPage.tsx` (оглавление по разделам, поиск по заголовку без учёта регистра, пустые разделы скрыты) и `HelpArticlePage.tsx` (markdown без HTML, ссылки `/help/<id>` — `Link` роутера через `components.a`, «Статья не найдена» со ссылкой на оглавление), lazy-маршруты `/help` и `/help/$articleId` в `app/router.tsx`, пункт «Справка» в `AccountMenu`, строки в `ru.ts`/`en.ts`. Vitest: поиск «атрибут» оставляет нужную статью и скрывает пустые разделы, `<script>` в markdown не попадает в DOM, ссылка `/help/<id>` в статье ведёт на `/help/<id>`, неизвестный `id` показывает «Статья не найдена»
- [ ] 3.2 Проверить в браузере на `mise run server` и dev-сервере web: открыть справку из меню аккаунта, найти статью, открыть её по прямой ссылке

## 4. Правило для openspec

- [ ] 4.1 Добавить в `openspec/config.yaml` `operations.archive.guidance` из design §6; проверка: `openspec context --json` и `openspec validate --all` проходят без ошибок конфигурации

## 5. Проверка

- [ ] 5.1 `./gradlew build`, `./gradlew ktlintFormat`, в `web/` — `npm run format` и `npm run check` проходят
