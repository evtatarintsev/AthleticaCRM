# Design

## Context

Мотивация описана в proposal.md. Здесь собраны текущие связи между путями, которые ломаются при переносе:

- Корневой `build.gradle.kts` задаёт ktlint и opt-in для всех подпроектов. Подпроект `:server` берёт версии
  из корневого `gradle/libs.versions.toml`, а Android-classpath подключается только для `mobile`.
- `Dockerfile.server` собирается с контекстом корня (`COPY . .`, `./gradlew :server:shadowJar`). Корневой
  `.dockerignore` исключает `e2e`, `openspec` и `nginx`, чтобы правки в них не пересобирали серверный образ.
- `bin/athletica` вызывает `$root/gradlew :server:shadowJar` и запускает `server/build/libs/athletica.jar`.
  `mise.toml` кладёт `bin/` в `PATH`.
- typespec: `tspconfig.yaml` пишет модели в `server/...`, а zod-контракты в `web/...` и `cabinet/...`.
  `package.json` (`generate:server`) удаляет `../server/.../api/generated`. `contracts.yml` сверяет те же три каталога.
- e2e: `tsconfig.json` расширяет `../web/tsconfig.base.json`, а `support/*.ts` импортирует из
  `../../web/src` и `../../cabinet/src`. `stand/run.sh` накладывает оверлей `stand/docker-compose.e2e.yaml`
  на `docker-compose.prod.yaml` (`-p athletica-e2e`), поэтому относительные пути оверлея (`./web`, `./e2e`,
  `context: .`) считаются от каталога первого compose-файла, то есть сейчас от корня.
- Деплой: `docker.yml` копирует на сервер `docker-compose.prod.yaml`, `nginx/prod.conf.template` и
  `scripts/renew-certificates.sh` и вызывает их по этим же относительным путям. На сервере cron запускает
  `bash scripts/renew-certificates.sh`. `setup-server.sh` требует запуска из каталога, где лежит
  `docker-compose.prod.yaml`, и копирует файлы по тем же относительным путям.

## Goals / Non-Goals

**Goals:**
- Итоговая раскладка — как в proposal.md. Каждый проект (`server`, `crm/web`, `cabinet/web`) собирается и
  проверяется из своего каталога, без корневой обвязки.
- Раскладка на сервере `/opt/athletica-crm` и cron-задача остаются прежними: на стенде не нужно ничего
  переносить руками.
- `git log --follow` работает для перенесённых файлов.

**Non-Goals:**
- Переписывание сервера на Rust, перенос миграций и смена их формата.
- Нативные приложения и заготовки каталогов под них.
- Разделение `CLAUDE.md` на вложенные файлы. Меняются только пути, и удаляется раздел «Mobile App».
- Изменения в коде приложений, кроме путей импортов в e2e.

## Decisions

### 1. `server/` — самостоятельная Gradle-сборка без корневого проекта

В `server/` переезжают `settings.gradle.kts` (только `rootProject.name`, foojay-резолвер и
`mavenCentral`, без логики `athletica.mobile`), wrapper (`gradlew`, `gradlew.bat`, `gradle/wrapper`),
`gradle/libs.versions.toml` (без Android-, Compose- и KMP-записей) и `gradle.properties`. Настройки ktlint и
opt-in из корневого `subprojects {}` переносятся прямо в `server/build.gradle.kts`.

Альтернатива: оставить корневой `settings.gradle.kts` с `include(":server")`. Её отвергли, потому что
корень снова стал бы Gradle-проектом, а будущий `cabinet/android` получит собственный wrapper и каталог
версий: композитная сборка или общий каталог не нужны, общий контракт задаёт typespec.

`bin/athletica` переезжает в `server/bin/athletica` и вызывает `gradlew shadowJar` из своего проекта;
`_.path` в `mise.toml` указывает на `server/bin`. Изменения `deploy_to_stand.sh` описаны в решении 3.

### 2. Docker-контекст сервера — `server/`

`Dockerfile.server` становится `server/Dockerfile` с контекстом `server/`: `./gradlew shadowJar`, артефакт
`build/libs/athletica.jar`. Рядом появляется `server/.dockerignore` (`build`, `.gradle`, `.kotlin`).
Корневой `.dockerignore` больше не нужен: каждый контекст содержит только свой проект, поэтому правки e2e
и nginx в образ попасть не могут. Корневой файл удаляется.

Альтернатива: оставить контекст корня. Её отвергли: тогда в контекст сервера попадали бы клиенты и всё
остальное, и пришлось бы держать список исключений.

### 3. `deploy/` повторяет раскладку `/opt/athletica-crm`

`deploy/docker-compose.prod.yaml`, `deploy/nginx/prod.conf.template` и
`deploy/scripts/{renew-certificates,setup-server,test-renew-certificates}.sh` лежат так же, как на сервере. Поэтому:
- в `docker.yml` копирование идёт из `deploy/...` с `strip_components: 1`, и на сервер файлы попадают по
  прежним путям; ssh-скрипт не меняется;
- `setup-server.sh` и `deploy_to_stand.sh` запускаются из `deploy/` (проверка «запускать из корня» становится
  «запускать из `deploy/`»), и их `scp` пути менять не нужно. Исключение — сборка jar и образов в
  `deploy_to_stand.sh`: она ссылается на `../server` и `../crm/web`;
- cron на сервере (`bash scripts/renew-certificates.sh`) остаётся прежним.

Имя `docker-compose.prod.yaml` сохраняется, хотя каталог уже называется `deploy/`: на сервере файл
называется так же, как в репо, а все команды в `DEPLOY.md` и на стенде остаются в силе. `.env.prod.example`
становится `deploy/.env.prod.example`; строка `.env.prod` в `.gitignore` остаётся без каталога, чтобы файл
с прод-секретами не стал отслеживаемым ни в старом месте, ни в новом.

Альтернатива: переименовать в `deploy/docker-compose.yaml`. Её отвергли, потому что пришлось бы разово
мигрировать сервер (старый файл остался бы рядом с новым) и переписать все команды в `DEPLOY.md`.

Скрипты деплоя переезжают в `deploy/scripts/`, и корневой `scripts/` исчезает. Это уточнение
согласованной раскладки: так `deploy/` целиком отражает то, что лежит на сервере.

### 4. `dev/` — локальное окружение

`docker-compose.dev.yaml` становится `dev/docker-compose.yaml` (тогда `docker compose up -d` работает из
`dev/` без `-f`). `nginx/dev.conf` переезжает в `dev/nginx/dev.conf`, `nginx/certs/` в `dev/nginx/certs/`,
`nginx/gen-dev-cert.sh` в `dev/nginx/gen-dev-cert.sh`. Том лендинга `./web/landing` превращается в
`../crm/web/landing`. Задача `mise run compose` выполняется с `dir = "dev"`.

Каталог проекта compose меняется, и имя проекта по умолчанию стало бы `dev` — общим для всех worktree
и для любого чужого проекта с каталогом `dev/`. Поэтому имя задаёт mise: `COMPOSE_PROJECT_NAME` в `[env]`
равен имени каталога чекаута в нижнем регистре, как было до переезда, — тома сохраняются, а у каждого
worktree своё окружение. Явный `name:` в compose-файле отвергнут: фиксированное имя заставило бы все
worktree делить одни тома.

Переменные dev-окружения (`POSTGRES_*`, `MINIO_*` и настройки сервера) берутся из окружения шелла. Compose
читает `.env` только из каталога проекта, то есть теперь из `dev/`, поэтому на корневой `.env` больше не
полагаемся. Значения хранятся в `[env]` файла `mise.local.toml` (в `.gitignore`): mise передаёт их в
`mise run compose` и `mise run server` при любом `dir`, а в обычном шелле — после `mise activate`.
Direnv продолжает работать, но в README описывается только mise.

### 5. Оверлей e2e считает пути от `deploy/`

`e2e/stand/run.sh` передаёт `-f deploy/docker-compose.prod.yaml -f e2e/stand/docker-compose.e2e.yaml`.
Каталог проекта compose — это каталог первого файла, то есть `deploy/`, поэтому в оверлее пути получают
префикс `../`: `context: ../server` (dockerfile по умолчанию), `../crm/web`, `../cabinet/web`, `../e2e`,
`../crm/web/src`, `../cabinet/web/src/i18n`. Относительный том nginx в prod-compose (`./nginx/...`) на
стенде продолжает разрешаться внутри `deploy/`. Имя проекта задано явно (`-p athletica-e2e`), поэтому
смена каталога его не затрагивает. Импорты в `e2e/support/*.ts` и `extends` в `e2e/tsconfig.json`
получают пути `../../crm/web/...`, `../../cabinet/web/...` и `../crm/web/tsconfig.base.json`.

### 6. `mise.toml` — единая точка входа

Задачи `build`, `test`, `format` и `server` запускают Gradle в `server/` (`dir = "server"` или
`./server/gradlew -p server`). `web` и `cabinet` работают с `dir = "crm/web"` и `dir = "cabinet/web"`.
Задача `deploy-android` удаляется вместе с `mobile/`. Имена остальных задач не меняются.

### 7. typespec пишет в новые пути

В `tspconfig.yaml` `models-dir: server/...` не меняется, а пути контрактов становятся
`Crm: crm/web/src/api/generated/contracts.ts` и `Cabinet: cabinet/web/src/api/generated/contracts.ts`.
Golden-тесты эмиттеров пути не содержат, поэтому проверка — это `mise run generate` без диффа в
сгенерированных файлах.

## Risks / Trade-offs

- [`git mv` каталога в его же подкаталог (`cabinet` → `cabinet/web`) нельзя сделать одной командой] →
  сначала `git mv cabinet cabinet-tmp`, затем `mkdir cabinet && git mv cabinet-tmp cabinet/web`.
- [Неотслеживаемые артефакты (`node_modules`, `dist`, `build`, `.gradle`, `nginx/certs`) остаются по старым
  путям, и в чекауте разработчика появляются «призрачные» каталоги] → в README описан разовый `git clean -fdX`
  для старых путей, а сертификат перегенерируется командой из `dev/`. Правила `.gitignore` для секретов
  (`.env.prod`, `**/nginx/certs/`) не привязаны к каталогу: иначе оставшиеся по старым путям файлы стали бы
  видны git и `git add -A` закоммитил бы их, а `git clean -fdX` их не удалил бы.
- [CI-фильтры `paths` пропустят изменения по новым путям, и проверки не запустятся] → в первом PR правятся
  все workflow'ы; PR трогает все проекты, поэтому прогоняются все проверки.
- [`appleboy/scp-action` с `strip_components` поведёт себя не так, как ожидается] → первый деплой после
  мержа проверить по `ls` на сервере; откат — revert PR (раскладка на сервере не менялась).
- [Dev-compose, запущенный из `dev/`, не видит корневой `.env`, и переменные окажутся пустыми] → значения
  переезжают в `mise.local.toml` (решение 4); проверка задачи 5.1 включает вход в базу.
- [Перенос трогает все проекты, и открытые ветки получат конфликты (`mise.toml`, `CLAUDE.md`, workflow'ы)] →
  мержить, когда открытых веток мало; git распознаёт переименования при rebase, конфликты остаются в
  изменённых файлах.
- [Внешние ссылки на пути (закладки, документация вне репо) устареют] → принимаем: прода нет, документация лежит в репо.

## Migration Plan

1. Дождаться мержа `feat/typespec-emitters` и сделать rebase ветки `chore/restructure-repo-layout` на `master`.
2. Выполнить перенос одним PR (tasks.md): все проверки из CLAUDE.md и `mise run e2e` должны проходить.
3. После мержа проверить автодеплой: на сервере лежат те же файлы по тем же путям, сервисы перезапущены.
4. Откат: revert PR. Состояние сервера не меняется, поэтому дополнительных шагов не нужно.

## Open Questions

- Что делать с незавершёнными изменениями `client-mobile-android` и `client-mobile-ios` (KMP): архивировать
  как отменённые или переписать под нативные приложения. На этот перенос ответ не влияет: они живут в
  `openspec/changes` и кода не содержат.
