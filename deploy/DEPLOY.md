# Развёртывание AthleticaCRM

Разворачивание сервера автоматизировано скриптом [`scripts/setup-server.sh`](scripts/setup-server.sh).
Он запускается **на локальной машине**, спрашивает недостающие данные и доводит сервер
до рабочего состояния: Docker, пользователь деплоя, TLS-сертификат, запущенный стек
и секреты GitHub Actions для последующего автодеплоя.

## Содержание

1. [Что нужно подготовить](#1-что-нужно-подготовить)
2. [Запуск скрипта](#2-запуск-скрипта)
3. [Что получилось на сервере](#3-что-получилось-на-сервере)
4. [Автодеплой](#4-автодеплой)
5. [Переезд на другой сервер](#5-переезд-на-другой-сервер)
   - [Смена основного домена](#смена-основного-домена)
6. [Обслуживание](#6-обслуживание)
7. [Диагностика](#7-диагностика)
8. [Ручная установка без скрипта](#8-ручная-установка-без-скрипта)
9. [Схема базы и миграции](#9-схема-базы-и-миграции)

---

## 1. Что нужно подготовить

### Сервер

| Компонент | Минимум |
|-----------|---------|
| ОС | Ubuntu 22.04 LTS / Debian 12 |
| RAM | 2 GB |
| CPU | 2 vCPU |
| Диск | 20 GB |
| Порты | 22 (SSH), 80 (HTTP), 443 (HTTPS) |

### SSH-ключ на сервере

Единственное действие, которое выполняется руками. Публичный ключ вашей машины должен
лежать в `authorized_keys` пользователя `root`:

```bash
ssh-copy-id -i ~/.ssh/id_ed25519.pub root@<IP сервера>
```

Скрипт начинается с проверки этого доступа и, если ключа нет, печатает команду и ждёт.

Когда вход по ключу проверен и у `root`, и у пользователя деплоя, скрипт отключает вход по SSH
с паролем: пишет `/etc/ssh/sshd_config.d/10-athletica-hardening.conf` (`PasswordAuthentication no`,
`KbdInteractiveAuthentication no`, `PermitRootLogin prohibit-password`), проверяет `sshd -t`
и перечитывает sshd. `root` по ключу входить может — повторный запуск скрипта заходит под ним.
Имя `10-…` выбрано, чтобы файл читался раньше `50-cloud-init.conf`: sshd берёт первое значение.

### DNS

A-записи на IP сервера. Все имена нужны для одного общего TLS-сертификата:

| Запись | Тип | Что там |
|--------|-----|---------|
| `yourdomain.com` | A | публичный лендинг |
| `www.yourdomain.com` | A | перенаправление на `yourdomain.com` |
| `app.yourdomain.com` | A | CRM: веб-клиент и API |
| `clients.yourdomain.com` | A | кабинет клиента |
| `minio.yourdomain.com` | A | S3 API хранилища (ссылки на файлы) |

Прочие домены продукта (например, прежний основной) можно направить на тот же сервер:
nginx перенаправляет любой незнакомый хост на тот же путь в `app.yourdomain.com`.
Скрипт спросит их список и добавит в сертификат — без этого браузер покажет ошибку TLS
до перенаправления.

Распространение занимает 5–30 минут. Скрипт проверит записи через `dig` и предупредит о расхождениях.

### Токен GitHub для скачивания образов

Docker-образы приватные, серверу нужен PAT с правом `read:packages`:

1. Открыть <https://github.com/settings/tokens/new?scopes=read:packages&description=athletica-server-pull>
2. Тип — **classic** (fine-grained токены с ghcr.io работают ненадёжно), срок — `No expiration`
3. Единственный скоуп — `read:packages`
4. Скопировать значение: скрипт спросит его, и оно же уйдёт в секрет `GHCR_READ_TOKEN`

### Данные SMTP и ЮKassa

Ссылки подтверждения email используют `CRM_PUBLIC_URL`: в production compose по умолчанию
это `https://app.${DOMAIN}`. Для установки web-клиента в подпуть задайте полный базовый
адрес, например `https://app.example.com/web/`. Сервер принимает HTTPS; HTTP разрешён
только для localhost при разработке (по умолчанию `http://localhost:5173`). Адрес не должен
содержать логин, пароль, query или fragment. После изменения переменной пересоздайте
контейнер сервера. Существующие пользователи не получают массовую рассылку;
письма новых регистраций идут через ту же SMTP-очередь, что приглашения сотрудников.

Скрипт спросит хост, логин, пароль и адрес отправителя SMTP (панель почтового провайдера)
и `shopId` с секретным ключом ЮKassa (панель ЮKassa → Настройки → Магазин). Секретный ключ обязателен:
с пустым `YOOKASSA_SECRET_KEY` сервер вне режима разработки не стартует. Приём платежей можно отложить,
указав ключ тестового магазина и включив тестовый режим.

В панели ЮKassa (Интеграция → HTTP-уведомления) указать адрес уведомлений
`https://app.yourdomain.com/api/checkout/yookassa` и событие `payment.succeeded`.
Без этого платёж проходит, но баланс организации не пополняется.
ЮKassa уведомления не подписывает, поэтому сервер содержимому уведомления не доверяет: по идентификатору
из уведомления он запрашивает платёж в API ЮKassa (`GET /v3/payments/{id}` с ключом магазина) и зачисляет его,
только если ЮKassa подтверждает статус `succeeded`, а сумма и валюта совпадают с ожидающим платежом.
Если API ЮKassa недоступно, сервер отвечает ошибкой, и ЮKassa повторяет уведомление. Адрес возврата после оплаты
(`YOOKASSA_RETURN_URL`) скрипт задаёт сам: `https://app.yourdomain.com/settings/org-balance/complete`.

Пароли PostgreSQL, S3-хранилища и JWT-секрет скрипт генерирует сам — вводить их не нужно.

---

## 2. Запуск скрипта

Из каталога `deploy/` репозитория:

```bash
cd deploy
./scripts/setup-server.sh
```

Скрипт идемпотентен — повторный запуск безопасен: существующие пользователь, ключ,
`.env` не перезаписывается, cron-задача обновляется без дубликатов. Сертификат перевыпускается,
если изменился список имён или наступил срок обновления (`certbot --expand --keep-until-expiring`), —
так повторный запуск добавляет в него новые имена. `scripts/renew-certificates.sh` (cron) выпускает
сертификат на фиксированный список хостов из `nginx/prod.conf.template`, поэтому A-запись
`clients.yourdomain.com` должна появиться до выкатки кабинета клиента — иначе продление упадёт.

Порядок шагов:

| Шаг | Что происходит |
|-----|----------------|
| 1 | Проверка SSH-доступа к серверу под root |
| 2 | Основной домен, e-mail для Let's Encrypt, репозиторий, пользователь и каталог деплоя |
| 3 | Проверка A-записей через `dig` |
| 4 | Генерация паролей, вопросы про SMTP/ЮKassa, GitHub PAT |
| 5 | Создание `~/.ssh/athletica_deploy` и алиаса в `~/.ssh/config` |
| 6 | Установка Docker, пользователь `deploy`, каталоги, порты в ufw; после проверки входа ключом деплоя — запрет входа по SSH с паролем |
| 7 | Копирование `docker-compose.prod.yaml`, `nginx/prod.conf.template`, `nginx/security-headers.conf`, `postgres/init/`, `.env` |
| 8 | Логин в ghcr.io, выпуск сертификата, файлы TLS, `pull` + `up -d`, cron автопродления |
| 9 | Запись секретов в GitHub (через `gh`, либо инструкция для ручного ввода) |
| 10 | Проверка `https://домен/`, `https://app.домен/` и `https://app.домен/api/` |

Копия `.env` с сгенерированными паролями сохраняется локально в `~/.athletica-crm/<домен>.env`
с правами 600. **Не теряйте этот файл** — восстановить пароль к базе иначе неоткуда.

---

## 3. Что получилось на сервере

```
/opt/athletica-crm/
├── .env                        секреты и параметры (600, владелец deploy)
├── docker-compose.prod.yaml    обновляется автодеплоем
├── nginx/prod.conf.template    обновляется автодеплоем
├── nginx/security-headers.conf защитные заголовки HTTPS-хостов, обновляется автодеплоем
├── scripts/renew-certificates.sh  автопродление TLS, обновляется автодеплоем
├── postgres/init/              init-скрипты БД, копируются только скриптом
└── ssl/options-ssl-nginx.conf  исходник для тома letsencrypt
```

Тома Docker (имена начинаются с имени каталога проекта):

| Том | Содержимое |
|-----|------------|
| `athletica-crm_postgres_data` | база данных |
| `athletica-crm_rustfs_data` | загруженные файлы (RustFS) |
| `athletica-crm_letsencrypt` | сертификаты, `options-ssl-nginx.conf`, `ssl-dhparams.pem` |
| `athletica-crm_certbot_www` | ACME-challenge для продления |

Сервисы: `postgres`, `rustfs` (S3-хранилище файлов), `storage-init`, `server` (сервер API на Rust, `server/`;
на старте применяет миграции базы и запускает фоновые воркеры), `frontend` (React-клиент, `/`), `cabinet`, `nginx`.

Хранилище: root-ключи RustFS (`RUSTFS_ROOT_ACCESS_KEY/SECRET_KEY`) знает только одноразовый сервис
`storage-init`. При каждом `up` он идемпотентно создаёт бакет `STORAGE_BUCKET` и пользователя
`STORAGE_ACCESS_KEY` с политикой `athletica-server` (чтение, запись, удаление и список только этого бакета);
сервер стартует после него и работает этим пользователем. Веб-консоль RustFS выключена
(`RUSTFS_CONSOLE_ENABLE=false`) и наружу не публикуется; администрировать хранилище — CLI `rc`
из образа `rustfs/rc` внутри сети compose с root-ключами.

На сервере, настроенном до разделения ключей (в `.env` ещё переменные `MINIO_*`):
1. добавить `RUSTFS_ROOT_ACCESS_KEY` и `RUSTFS_ROOT_SECRET_KEY` со **старыми** значениями
   `MINIO_ACCESS_KEY/SECRET_KEY` (ими создан том хранилища);
2. переименовать `MINIO_BUCKET` и `MINIO_PUBLIC_ENDPOINT` в `STORAGE_BUCKET` и `STORAGE_PUBLIC_ENDPOINT`;
3. вместо `MINIO_ACCESS_KEY/SECRET_KEY` задать новые `STORAGE_ACCESS_KEY=athletica-server` и
   `STORAGE_SECRET_KEY` (`openssl rand -hex 20`).
Сервис `certbot` в профиле `tools` — на `up` не стартует. Его запускают скрипт первичной
настройки и cron-задача через `scripts/renew-certificates.sh`.

> `docker-compose.prod.yaml` и `nginx/prod.conf.template` на сервере править нельзя —
> следующий push в `master` их перезапишет. Единственный источник правды — репозиторий.

---

## 4. Автодеплой

Workflow [`.github/workflows/docker.yml`](../.github/workflows/docker.yml) на каждый push в `master`:

1. `server` — собирает `server/Dockerfile`, пушит в `ghcr.io/<repo>/server:latest`
2. `frontend` — собирает `crm/web/Dockerfile` (проверки + сборка Vite), пушит в `ghcr.io/<repo>/frontend:latest`
3. `deploy` — после сборки всех образов (`server`, `frontend`, `cabinet`): копирует compose, nginx-шаблон и скрипт автопродления на сервер,
   делает `pull`, `up -d --remove-orphans` (снимает контейнеры убранных сервисов), перезапускает nginx, устанавливает cron и проверяет сертификат
   (при необходимости добавляет `app.`). То же делает `deploy/deploy_to_stand.sh`.

Push образов идёт под встроенным `secrets.GITHUB_TOKEN`, отдельный токен для этого не нужен.
`deploy` тянет образы анонимно (`docker logout ghcr.io`), поэтому новый пакет ghcr.io — например
`server` после первой публикации — нужно сделать публичным (страница пакета → Package settings →
Change visibility), иначе `pull` получит `denied` и деплой упадёт.

Секреты репозитория (Settings → Secrets and variables → Actions):

| Секрет | Значение |
|--------|----------|
| `DEPLOY_HOST` | IP или hostname сервера |
| `DEPLOY_USER` | `deploy` |
| `DEPLOY_PATH` | `/opt/athletica-crm` |
| `DEPLOY_SSH_KEY` | приватный ключ `~/.ssh/athletica_deploy` целиком, вместе со строками `-----BEGIN/END-----` |
| `GHCR_READ_TOKEN` | PAT с `read:packages` |

Скрипт заполняет их сам, если установлен и авторизован `gh` (`gh auth login`).
Иначе он печатает таблицу значений и ссылку на страницу секретов.

### Первый выпуск бизнес-процессов

Пока проект работает на тестовом стенде без клиентских данных, действует штатный автодеплой
после слияния в `master`. Сервер применит миграции при старте. Стартовый процесс появится у
новых организаций. Для проверки истечения заведите новую тестовую организацию либо опубликуйте
шаблон в существующей до обработки истечений.

#### Ручное переключение с сохранением данных стенда

Используйте этот порядок, если нужно сохранить состояние стенда и иметь возможность вернуться
к прежней БД. Порядок проверен на [изолированном стенде](#репетиция-на-изолированном-стенде).
Миграция переводит старый режим `ON_EXPIRY` в ручной. Если на базе, к которой ещё не применялась
эта миграция, появятся реальные организации, заранее подготовьте перенос их настроек истечения.

1. Дождитесь завершения предыдущих автодеплоев. В релизном коммите под `jobs.deploy` в
   `.github/workflows/docker.yml` добавьте `if: ${{ false }}`. Проверьте в Actions для SHA релиза,
   что `deploy` имеет статус `skipped`, а сборки `server`, `frontend` и `cabinet` завершились успешно.
   На время ручного выпуска приостановите другие push в `master` и ручные выкатки.
2. На целевом хосте запишите ID образов действующих контейнеров `server` и `frontend`
   (`docker inspect --format '{{.Image}}' <container-id>`), а по этим ID найдите их registry digest
   (`docker image inspect --format '{{json .RepoDigests}}' <image-id>`). Для новой пары возьмите
   digests двух образов по `sha-<короткий SHA релизного коммита>`. Сохраните два Compose-оверлея
   `release-old.yaml` и `release-new.yaml` с точными ссылками. Пример структуры для каждой пары:

   ```yaml
   services:
     server:
       image: ghcr.io/<repo>/server@sha256:<digest>
     frontend:
       image: ghcr.io/<repo>/frontend@sha256:<digest>
   ```

   Если старый образ собран локально и у него нет registry digest, сохраните его под уникальным
   локальным тегом из записанного ID и сделайте `docker save` пары. Проверьте `config --images`,
   наличие обеих пар на хосте и соответствие старых образов контейнерам. Для новой пары выполните
   `pull server frontend` с новым оверлеем до окна обслуживания. Теги `latest` меняются при сборке
   релиза, поэтому команды переключения ниже используют `--pull never`.
3. Закройте внешний доступ ко всем хостам nginx на 80/443, включая вебхуки, сохранив приватный
   маршрут для проверки. Блокировка должна действовать и для портов, опубликованных Docker.
   Убедитесь с внешней точки, что приложение недоступно. Запускайте команды из каталога
   действующего Compose-проекта, с его `.env` и прежним именем проекта. Положите
   `release-old.yaml` и `release-new.yaml` рядом с `docker-compose.prod.yaml`.

   ```bash
   old() { docker compose -f docker-compose.prod.yaml -f release-old.yaml "$@"; }
   new() { docker compose -f docker-compose.prod.yaml -f release-new.yaml "$@"; }

   old stop nginx server frontend
   old ps -a nginx server frontend
   ```

   Продолжайте только когда контейнеры остановлены и больше нет экземпляров сервера с доступом к
   этой БД. Остановка `server` останавливает и его календарный воркер, исполнитель и почтовый воркер.
   Снимите резервную копию БД. Сохраните список версий и контрольных сумм `_sqlx_migrations`
   и проверьте читаемость архива. Задайте абсолютный путь `backup_dir` к существующему закрытому
   каталогу для копии. При ошибке любой команды сохраняйте блокировку доступа и остановите переключение.

   ```bash
   umask 077
   migration_log() {
     "$1" exec -T postgres sh -ec 'psql -XAt -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
       -c "SELECT version, success, checksum FROM _sqlx_migrations ORDER BY version"'
   }
   migration_log old > "$backup_dir/pre-release-migrations.txt"
   old exec -T postgres sh -ec 'pg_dump -Fc -U "$POSTGRES_USER" "$POSTGRES_DB"' > "$backup_dir/pre-release.dump"
   old exec -T postgres pg_restore --exit-on-error --file=/dev/null < "$backup_dir/pre-release.dump"
   ```

4. Перед запуском нового сервера проверьте число существующих организаций:

   ```bash
   old exec -T postgres sh -ec 'psql -XAt -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
     -c "SELECT count(*) FROM organizations"'
   ```

   Если результат больше нуля, подтвердите, что это тестовые организации, либо остановите выпуск
   до подготовки миграции для реальных организаций. Стартовые процессы должны быть опубликованы
   до начала обработки истечений: календарный воркер сохраняет отметку об истечении даже при
   отсутствии активного процесса, и последующая публикация не создаст запуск для этого события.

   Запустите новый сервер при закрытом доступе. `serve` применяет миграции до запуска воркеров.
   Проверьте журнал `server` до сообщения `Слушаю порт`, версии миграций и устойчивый старт контейнера.
   Поднимите новую CRM и nginx, сохраняя блокировку внешнего доступа. БД, хранилище и `cabinet`
   остаются запущенными. Флаг `--no-deps` ограничивает запуск указанным сервисом.

   ```bash
   new up -d --no-deps --pull never server
   new logs --tail=100 server
   new up -d --no-deps --pull never frontend
   new up -d --no-deps --pull never nginx
   ```

   Проверьте ID обоих запущенных образов, вход в CRM и ответ API через приватный маршрут. На
   стенде проверьте историю запуска и ожидаемый результат истечения тестового абонемента.
   После проверки откройте доступ и убедитесь, что CRM и API отвечают извне. Только после
   успешного переключения верните штатный `deploy` отдельным коммитом, удалив `if: ${{ false }}`.

#### Откат до открытия доступа

Оставьте внешний доступ закрытым. Перед восстановлением проверьте имя Compose-проекта и целевую
БД. Восстановите архив в отдельную БД и сравните журнал миграций. Затем переименуйте обе БД
одной транзакцией. Сохраните БД после выпуска до завершения проверки старой пары.

```bash
(
  set -e
  if ! new stop nginx server frontend ||
     ! server_state=$(new ps -a --format '{{.State}}' server) ||
     [ "$server_state" != exited ]; then
    printf '%s\n' 'Откат прерван: новый server не подтверждён как остановленный.' >&2
    exit 1
  fi

  if ! test -s "$backup_dir/pre-release.dump"; then
    printf '%s\n' 'Откат прерван: предрелизный архив пуст или отсутствует.' >&2
    exit 1
  fi
  rollback_stamp=$(date -u +%Y%m%d%H%M%S)
  restored_db="athletica_restore_$rollback_stamp"
  retained_db="athletica_retained_$rollback_stamp"

  old exec -T postgres sh -ec 'createdb -U "$POSTGRES_USER" --template=template0 "$1"' sh "$restored_db"
  old exec -T postgres sh -ec '
    pg_restore --single-transaction --exit-on-error -U "$POSTGRES_USER" -d "$1"
  ' sh "$restored_db" < "$backup_dir/pre-release.dump"
  old exec -T postgres sh -ec '
    psql -XAt -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$1" \
      -c "SELECT version, success, checksum FROM _sqlx_migrations ORDER BY version"
  ' sh "$restored_db" > "$backup_dir/restored-migrations.txt"
  cmp "$backup_dir/pre-release-migrations.txt" "$backup_dir/restored-migrations.txt"

  old exec -T postgres sh -ec '
    exec psql -X -1 -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d postgres \
      -v live="$POSTGRES_DB" -v restored="$1" -v retained="$2"
  ' sh "$restored_db" "$retained_db" <<'SQL'
ALTER DATABASE :"live" RENAME TO :"retained";
ALTER DATABASE :"restored" RENAME TO :"live";
SQL
  printf 'Предрелизная база восстановлена. База после выпуска сохранена как %s.\n' "$retained_db"
)
```

При ошибке остановите переключение и оставьте доступ закрытым. Если восстановление не дошло до
переименования, исходная БД остаётся под прежним именем. Для повторной попытки используйте новые
имена временных БД.

Продолжайте только после успешного восстановления и сверки `_sqlx_migrations` с предрелизным
списком. Запустите закреплённый старый `server`, подтвердите успешный старт на восстановленной
схеме, затем поднимите старый `frontend` и `nginx` теми же командами `up` через `old`. Проверьте
вход и предрелизные данные через приватный маршрут и только после этого откройте доступ.
Оставьте `deploy` отключённым до успешного выпуска. На одноразовом стенде вместо восстановления
можно пересоздать тома его Compose-проекта и поднять старую пару с чистой прежней схемой.

Дамп возвращает БД к моменту остановки старого сервера. Он не возвращает отправленные письма
и не сохраняет записи, сделанные после копирования. Если после открытия доступа появились
реальные данные, исправляющий выпуск вперёд позволяет их сохранить.

#### Репетиция на изолированном стенде

Из корня репозитория подготовьте локальные старые и новые образы `server`/`frontend` и образ
`cabinet` для всей репетиции. Для старой пары возьмите одну предрелизную ревизию, для новой —
один снимок релизной рабочей копии. Запишите ID образов и присвойте им отдельные локальные теги
для репетиции. Зафиксируйте их в аргументах функций ниже. Перед первым стартом убедитесь, что
выбранного проекта репетиции ещё нет в указанном контексте Docker. Выполните `e2e/stand/certs.sh`
после завершения параллельного E2E-прогона, с которым этот скрипт делит каталог сертификатов.
На чистой копии до запуска контейнеров установите зависимости Playwright на хосте командой
`(cd e2e && npm ci --no-audit --no-fund)`. Изолированный раннер использует готовый `e2e/node_modules`.

```bash
rehearsal_context=${REHEARSAL_DOCKER_CONTEXT:-$(docker context show)}
rehearsal_project=${REHEARSAL_PROJECT:-athletica-release-rehearsal-104}
stand() {
  local server_image="$1" frontend_image="$2"
  shift 2
  env -i PATH="$PATH" \
    REHEARSAL_SERVER_IMAGE="$server_image" REHEARSAL_FRONTEND_IMAGE="$frontend_image" \
    REHEARSAL_CABINET_IMAGE=athletica-cabinet:rehearsal-104 \
    docker --config "${DOCKER_CONFIG:-$HOME/.docker}" --context "$rehearsal_context" compose \
      -p "$rehearsal_project" --env-file e2e/stand/e2e.env \
      -f deploy/docker-compose.prod.yaml -f e2e/stand/docker-compose.e2e.yaml \
      -f deploy/docker-compose.release-rehearsal.yaml "$@"
}
old() { stand athletica-server:rehearsal-104-old athletica-frontend:rehearsal-104-old "$@"; }
new() { stand athletica-server:rehearsal-104-new athletica-frontend:rehearsal-104-new "$@"; }
```

1. Для обеих пар проверьте итоговый `config`. У nginx и остальных сервисов нет опубликованных
   портов, сеть `default` внутренняя, тома принадлежат отдельному проекту, SMTP указывает на
   Mailpit, а внешние провайдеры — на WireMock. Проверьте соответствие тегов записанным ID.
   Заранее загрузите отсутствующие образы зависимостей. Команды `up` запускайте с `--pull never`.
2. Поднимите старую пару и зависимости (`old up -d --pull never nginx`), заведите синтетическую
   организацию, проверьте её вход и сохраните журнал миграций. Закройте тестовый вход через nginx,
   остановите старый сервер и снимите дамп. Используйте отдельный временный каталог для дампа
   и журнала вне общей рабочей копии. Затем повторите переключение из инструкции выше.
   Приватную проверку выполните из контейнера в сети стенда, например
   `new run --rm --no-deps --pull never --entrypoint curl playwright -kfsS https://app.e2e.test/`.
   Прогон сценариев `time` проверяет истечение с `setClock`, `runJob(request, "memberships")`
   и `drain`, историю запуска и письмо в Mailpit. Браузерный прогон проверяет работу редактора
   и истории через новую CRM. Открытие доступа в репетиции означает возобновление тестового входа
   внутри сети.

   ```bash
   new run --rm --no-deps --pull never playwright --project time --workers 1 \
     --reporter line --output /tmp/rehearsal-time-results scenarios/time/processes.time.spec.ts
   new run --rm --no-deps --pull never playwright --project ui --workers 1 \
     --reporter line --output /tmp/rehearsal-ui-results tests/business-processes.spec.ts
   ```

3. До открытия тестового доступа имитируйте отказ после миграций, например остановкой
   `frontend` перед проверкой входа. Зафиксируйте число писем в Mailpit после остановки нового
   `server` и убедитесь, что до запуска старого сервера новых писем нет. Восстановите дамп.
   Сверьте версии и контрольные суммы миграций с предрелизными, проверьте вход и данные старой
   пары. Повторите переключение до открытия тестового доступа, чтобы проверить успешную ветку.
   Зафиксируйте результаты обеих веток и удалите только ресурсы репетиции командой `old down -v`.

---

## 5. Переезд на другой сервер

Прогнать `./scripts/setup-server.sh` для нового сервера и обновить `DEPLOY_HOST`
(при необходимости `DEPLOY_PATH`) — сам workflow менять не нужно. Деплой всегда идёт
ровно на один хост, поэтому старый сервер просто перестанет получать обновления;
остановить его нужно вручную:

```bash
docker compose -f docker-compose.prod.yaml down
```

Данные переносятся отдельно — дамп PostgreSQL и содержимое RustFS:

```bash
# на старом сервере
docker compose -f docker-compose.prod.yaml exec -T postgres pg_dump -U athletica athletica | gzip > dump.sql.gz

# на новом
gunzip -c dump.sql.gz | docker compose -f docker-compose.prod.yaml exec -T postgres psql -U athletica athletica
```

### Смена основного домена

Основной домен задаёт только `DOMAIN` в `.env` (и производные от него значения) — код и
шаблоны менять не нужно.

1. A-записи нового домена: сам домен, `www.`, `app.`, `clients.`, `minio.`.
2. Прогнать `./scripts/setup-server.sh` с новым основным доменом. Прежние адреса
   перестанут открываться: сертификат на них не выпускается.
   Сертификат выпускается заново: его каталог называется по основному домену.
   Существующий `.env` скрипт предлагает оставить как есть (новые пароли сломали бы доступ к базе),
   поэтому в `/opt/athletica-crm/.env` поправить руками: `DOMAIN`, `STORAGE_PUBLIC_ENDPOINT=https://minio.<домен>`,
   `YOOKASSA_RETURN_URL=https://app.<домен>/settings/org-balance/complete`
   (`SMTP_FROM_ADDRESS` — только когда почта для нового домена настроена у провайдера).
3. `docker compose -f docker-compose.prod.yaml up -d && docker compose -f docker-compose.prod.yaml restart nginx`.
4. Сменить адрес HTTP-уведомлений в панели ЮKassa на `https://app.<домен>/api/checkout/yookassa`.
5. Проверить: лендинг на `https://<домен>/`, вход на `https://app.<домен>/login`,
   `curl -I https://old.ru/clients` → `301` на `https://app.<домен>/clients`, тестовый платёж
   с зачислением на баланс.

---

## 6. Обслуживание

```bash
ssh athletica-crm                    # алиас, который добавил скрипт
cd /opt/athletica-crm

docker compose -f docker-compose.prod.yaml ps                    # состояние
docker compose -f docker-compose.prod.yaml logs -f server        # логи сервера
docker compose -f docker-compose.prod.yaml logs --tail=50 nginx  # логи nginx
docker compose -f docker-compose.prod.yaml restart server        # перезапуск сервиса

docker compose -f docker-compose.prod.yaml pull                  # обновить образы вручную
docker compose -f docker-compose.prod.yaml up -d

docker compose -f docker-compose.prod.yaml exec postgres psql -U athletica athletica

docker compose -f docker-compose.prod.yaml down                  # остановить (тома сохраняются)
docker compose -f docker-compose.prod.yaml down -v               # ВНИМАНИЕ: удалит данные
```

Сертификат проверяется cron-задачей пользователя `deploy` в 03:00 и 15:00 по часовому поясу
сервера. Certbot продлевает его, когда наступает срок обновления. Задача устанавливается
при первичной настройке и каждом деплое; старый cron с `certbot renew` заменяется.

```cron
0 3,15 * * * cd /opt/athletica-crm && bash scripts/renew-certificates.sh >> certificates.log 2>&1
```

Скрипт сохраняет все имена действующего сертификата, добавляет `app.<DOMAIN>` и использует
`--cert-name <DOMAIN>`, чтобы путь сертификата для nginx остался прежним. Проверка ACME
проходит через webroot `/var/www/certbot`, nginx продолжает обслуживать сайт. После успеха
проверяется конфигурация nginx и выполняется reload. Лог: `/opt/athletica-crm/certificates.log`.

На уже работающем сервере после копирования скрипта установить задачу и сразу обновить
сертификат (от пользователя `deploy`, при работающем nginx):

```bash
cd /opt/athletica-crm
bash scripts/renew-certificates.sh --install-cron
crontab -l
```

Для `app.<DOMAIN>` должна быть DNS-запись на этот сервер, а порт 80 должен быть доступен
из интернета. Проверить выпуск вхолостую через тестовый сервер Let's Encrypt:

```bash
bash scripts/renew-certificates.sh --dry-run
```

Параметры webroot, расширение имён и выбор сертификата описаны в
[руководстве Certbot](https://eff-certbot.readthedocs.io/en/stable/using.html#changing-a-certificate-s-domains).

---

## 7. Диагностика

### `not found` при pull образа

```
failed to resolve reference "ghcr.io/owner/athletica-crm/server:latest": not found
```

В `.env` остался плейсхолдер `GITHUB_REPOSITORY=owner/athletica-crm`. Значение — реальный
репозиторий в нижнем регистре (`ghcr.io` регистрозависим). Проверить итоговые имена образов:

```bash
docker compose -f docker-compose.prod.yaml config | grep 'image:'
```

### `unauthorized` / `denied` при pull

Не выполнен `docker login ghcr.io` **под тем пользователем**, от которого запускается compose:
креды лежат в `~/.docker/config.json` конкретного пользователя, у root и `deploy` они разные.
Весь стек должен работать под `deploy` — под ним же на сервер заходит CI.

### nginx перезапускается: `open() "/etc/letsencrypt/options-ssl-nginx.conf" failed`

Файл не попал в том `letsencrypt`. Положить его туда:

```bash
docker run --rm -v athletica-crm_letsencrypt:/le -v /opt/athletica-crm/ssl:/src:ro alpine sh -c '
  cp /src/options-ssl-nginx.conf /le/options-ssl-nginx.conf
  [ -s /le/ssl-dhparams.pem ] || { apk add --no-cache openssl >/dev/null; openssl dhparam -out /le/ssl-dhparams.pem 2048; }'
docker compose -f docker-compose.prod.yaml restart nginx
```

### nginx падает: `unexpected end of file` в `options-ssl-nginx.conf:1`

В файле лежит текст `404: Not Found` — так бывает, если тянуть его `curl`'ом из репозитория
certbot по устаревшему пути (`curl -s` на 404 возвращает нулевой код и молча пишет страницу
ошибки в файл). Лечится тем же способом, что и предыдущий пункт: файл хранится в репозитории,
в `scripts/setup-server.sh`, и копируется из `ssl/options-ssl-nginx.conf`.

### Сертификат не выпускается

Let's Encrypt проверяет домен по HTTP, поэтому нужны корректные A-записи и свободный порт 80.
Перед выпуском стек останавливается (`down`), certbot поднимается в режиме `--standalone`.
Посмотреть, что уже выпущено:

```bash
docker run --rm -v athletica-crm_letsencrypt:/le alpine ls /le/live/
```

---

## 8. Ручная установка без скрипта

Если нужно повторить шаги руками (аварийное восстановление, нестандартная конфигурация),
порядок такой:

```bash
# 1. Docker (на сервере, от root)
apt-get update && apt-get install -y ca-certificates curl gnupg
install -m 0755 -d /etc/apt/keyrings
curl -fsSL https://download.docker.com/linux/$(. /etc/os-release && echo "$ID")/gpg | gpg --dearmor -o /etc/apt/keyrings/docker.gpg
chmod a+r /etc/apt/keyrings/docker.gpg
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/$(. /etc/os-release && echo "$ID") $(. /etc/os-release && echo "$VERSION_CODENAME") stable" > /etc/apt/sources.list.d/docker.list
apt-get update && apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin
systemctl enable --now docker

# 2. Пользователь и каталоги
useradd -m -s /bin/bash deploy && usermod -aG docker deploy
install -d -m 700 -o deploy -g deploy /home/deploy/.ssh
install -d -o deploy -g deploy /opt/athletica-crm /opt/athletica-crm/nginx /opt/athletica-crm/ssl
# публичный ключ деплоя → /home/deploy/.ssh/authorized_keys (600, владелец deploy)

# 3. Файлы (с локальной машины, из каталога deploy/)
scp docker-compose.prod.yaml        deploy@SERVER:/opt/athletica-crm/
scp nginx/prod.conf.template        deploy@SERVER:/opt/athletica-crm/nginx/
scp nginx/security-headers.conf     deploy@SERVER:/opt/athletica-crm/nginx/
ssh deploy@SERVER 'mkdir -p /opt/athletica-crm/scripts'
scp scripts/renew-certificates.sh   deploy@SERVER:/opt/athletica-crm/scripts/
scp .env.prod.example               deploy@SERVER:/opt/athletica-crm/.env   # затем заполнить

# 4. Образы, сертификат, запуск (на сервере, от deploy)
cd /opt/athletica-crm
echo "<PAT>" | docker login ghcr.io -u <github-user> --password-stdin
docker compose -f docker-compose.prod.yaml run --rm -p 80:80 certbot certonly --standalone \
  -d yourdomain.com -d www.yourdomain.com -d app.yourdomain.com \
  -d minio.yourdomain.com \
  --email admin@yourdomain.com --agree-tos --no-eff-email --non-interactive
docker run --rm -v athletica-crm_letsencrypt:/le -v /opt/athletica-crm/ssl:/src:ro alpine sh -c '
  cp /src/options-ssl-nginx.conf /le/options-ssl-nginx.conf
  apk add --no-cache openssl >/dev/null && openssl dhparam -out /le/ssl-dhparams.pem 2048'
docker compose -f docker-compose.prod.yaml pull
docker compose -f docker-compose.prod.yaml up -d
bash scripts/renew-certificates.sh --install-cron
```

Содержимое `ssl/options-ssl-nginx.conf` берётся из `scripts/setup-server.sh`
(секция `SSL_OPTIONS`), полный список переменных `.env` — из [`.env.prod.example`](.env.prod.example).

---

## 9. Схема базы и миграции

Схемой владеет `server`: на каждом старте он применяет миграции sqlx из `server/migrations` (встроены в бинарник) и
пишет их в журнал `_sqlx_migrations`. Пустую базу (новый сервер, стенд e2e) он создаёт сам. Первая миграция,
`0001_baseline.sql`, заморожена: её контрольная сумма записана в журналах развёрнутых баз, изменённый файл `server`
отвергнет. Изменение схемы — следующий файл `server/migrations/NNNN_*.sql`, выкатывается обычным деплоем.

### Одноразово: база, созданная до перехода сервера на Rust

Этот раздел нужен только базе, которую создавал прежний сервер на Kotlin (его миграции вёл Liquibase, журнал —
таблицы `databasechangelog*`): baseline на ней не применится — таблицы уже есть, а журнала sqlx нет, и `server`
упадёт на старте с ошибкой миграции (API отвечает 502). Такие базы остались только от выкаток до задачи 14.4
изменения `openspec/changes/rust-server-migration/`; продакшна тогда не было, поэтому базу проще пересоздать пустой
(данные теряются):

```bash
cd /opt/athletica-crm
docker compose -f docker-compose.prod.yaml stop server
docker compose -f docker-compose.prod.yaml exec postgres sh -c \
  'dropdb -U "$POSTGRES_USER" --force "$POSTGRES_DB" && createdb -U "$POSTGRES_USER" "$POSTGRES_DB"'
docker compose -f docker-compose.prod.yaml up -d server
```

Если данные нужно сохранить, базу можно пометить мигрированной вместо пересоздания — только когда на ней
применены все миграции прежнего сервера той версии, с которой снят baseline (его последний деплой): при
остановленном `server` удалить таблицы журнала прежнего сервера и записать baseline в журнал sqlx.
`<sha384>` — контрольная сумма файла той же ревизии, что образ `server`: `shasum -a 384 server/migrations/0001_baseline.sql` в checkout репозитория.

```bash
docker compose -f docker-compose.prod.yaml exec -T postgres psql -v ON_ERROR_STOP=1 -U athletica athletica <<'SQL'
BEGIN;
DROP TABLE databasechangelog, databasechangeloglock;
CREATE TABLE IF NOT EXISTS _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL,
  installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, checksum BYTEA NOT NULL,
  execution_time BIGINT NOT NULL);
INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
VALUES (1, 'baseline', true, decode('<sha384>', 'hex'), 0);
COMMIT;
SQL
```

`IF NOT EXISTS`: неудачный старт `server` на такой базе оставляет пустую `_sqlx_migrations` (сама baseline
откатывается целиком).

Локально то же касается dev-базы из `dev/docker-compose.yaml`, созданной прежним сервером: до первого
`mise run server` её пересоздают или помечают тем же SQL. В dev API обслуживает `mise run server` (:8081),
dev-nginx отправляет на него всё `/api/` (`dev/nginx/dev.conf`); мобильные кабинеты ходят через dev-nginx на порт
8090 без TLS (`http://10.0.2.2:8090/api/` из эмулятора Android, `http://localhost:8090/api/` из симулятора iOS).

## Веб-админка

### DNS, TLS и VPN

Добавьте `admin.${DOMAIN}` в DNS с адресом внешнего nginx. Проверка ACME HTTP-01 идёт по порту
80 через `/.well-known/acme-challenge/`. Первичная установка и
`bash scripts/renew-certificates.sh` запрашивают сертификат со всеми именами, включая
`admin.${DOMAIN}`. Для обновления уже установленного стека добавьте запись DNS до выкатки.
Проверьте SAN нового сертификата командой `openssl x509 -in fullchain.pem -noout -ext subjectAltName`.

В каталоге развёртывания создайте `admin-auth/` (или укажите абсолютный `ADMIN_AUTH_DIR`).
В каждом файле `*.vpn.conf` указывайте только сети VPN, адреса которых видны nginx в
`$remote_addr`. Например, для VPN с сетью `10.24.0.0/24` запишите `allow 10.24.0.0/24;`.
Аналогично укажите разрешённые диапазоны IPv6, если VPN их использует. Без разрешающих правил
хост закрыт. Не используйте диапазон контейнерной сети или адрес промежуточного прокси,
если через него доступны запросы вне VPN. Изменения правил вступают в силу после проверки и
перезагрузки конфигурации.

```bash
docker compose -f docker-compose.prod.yaml exec nginx nginx -t
docker compose -f docker-compose.prod.yaml exec nginx nginx -s reload
```

Unix-сокет находится в отдельном томе. Rust создаёт его с правами `0660`, nginx читает его
через общий каталог. Набор административных маршрутов отсутствует на публичном порту сервера.
При нестандартном развёртывании согласуйте `ADMIN_SOCKET` с путём в vhost, а `ADMIN_ORIGIN`
с полным HTTPS origin браузера.

### Выдача и отзыв доступа

Используйте утилиту `htpasswd` (в Debian — `apache2-utils`). Храните отдельные файлы в каждом
окружении. Операторский логин задавайте латиницей, цифрами, точкой, дефисом или подчёркиванием.

При создании файла один раз выполните `sudo htpasswd -cB admin-auth/operators.htpasswd LOGIN`.
Для добавления оператора или замены пароля используйте
`sudo htpasswd -B admin-auth/operators.htpasswd LOGIN`.
Утилита запрашивает пароль интерактивно. Дайте группе nginx (GID 101) чтение файла и доступ
к каталогу. Например, на Linux задайте файлу владельца `root:101` и права `0640`,
каталогу — `root:101` и `0750`. Конфигурация VPN также должна быть читаема при проверке nginx.

Отзыв:

```bash
sudo htpasswd -D admin-auth/operators.htpasswd LOGIN
```

Следующий запрос с отозванной парой должен получить 401 с разрешённого адреса. Проверяйте
`/` и `/api/platform-admin/stats` с этой парой, затем повторите с действующим оператором
и с адреса вне VPN. Эти проверки только читают данные. Для работы оператора используйте
[руководство](../docs/platform-admin.md).

### Репетиция релиза

Используйте внутреннюю сеть и свежую БД по [порядку репетиции](#репетиция-на-изолированном-стенде). Сертификат
`e2e/stand/certs.sh` включает `admin.e2e.test`. Добавьте в `e2e/stand/.admin-auth/`
файл `operators.htpasswd` с синтетическими парами `operator-one / test-operator-one` и
`operator-two / test-operator-two` для проекта Playwright `admin`. Разрешите в
`*.vpn.conf` только адрес раннера. Запустите `e2e/admin/platform-admin.spec.ts` с
`--project admin --workers 1` из этой сети (браузер должен разрешать `admin.e2e.test`
через сетевой псевдоним nginx). Другой адрес в той же сети используется для проверки
запрещённого источника с валидной парой. Запустите `deploy/scripts/test-renew-certificates.sh`
для проверки набора SAN, параметров продления и перезагрузки nginx. Для проверки внешнего CA
используйте стенд с доступным DNS и `scripts/renew-certificates.sh --dry-run`.
