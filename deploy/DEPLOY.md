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
9. [Два сервера: Kotlin и Rust](#9-два-сервера-kotlin-и-rust)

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
| 4 | Генерация паролей, вопросы про SMTP/ЮKassa/Sentry, GitHub PAT |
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

Сервисы: `postgres`, `rustfs` (S3-хранилище файлов), `storage-init`, `server`, `server-rs` (Rust-реализация API,
[раздел 9](#9-два-сервера-kotlin-и-rust)), `frontend` (React-клиент, `/`), `cabinet`, `nginx`.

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

1. `server` — собирает `server/Dockerfile`, пушит в `ghcr.io/<repo>/server:latest`;
   `server-rs` — то же для `server-rs/Dockerfile` (`ghcr.io/<repo>/server-rs:latest`)
2. `frontend` — собирает `crm/web/Dockerfile` (проверки + сборка Vite), пушит в `ghcr.io/<repo>/frontend:latest`
3. `deploy` — после сборки всех образов (`server`, `server-rs`, `frontend`, `cabinet`): копирует compose, nginx-шаблон и скрипт автопродления на сервер,
   делает `pull`, `up -d`, перезапускает nginx, устанавливает cron и проверяет сертификат
   (при необходимости добавляет `app.`). То же делает `deploy/deploy_to_stand.sh`.

Push образов идёт под встроенным `secrets.GITHUB_TOKEN`, отдельный токен для этого не нужен.
`deploy` тянет образы анонимно (`docker logout ghcr.io`), поэтому новый пакет ghcr.io — например
`server-rs` после первой публикации — нужно сделать публичным (страница пакета → Package settings →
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
docker compose -f docker-compose.prod.yaml logs -f server-rs     # логи Rust-сервера (раздел 9)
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

## 9. Два сервера: Kotlin и Rust

Пока сервер переводится с Kotlin на Rust (`openspec/changes/rust-server-migration/`), API обслуживают два
контейнера: `server` (Kotlin) и `server-rs` (`server-rs/`). Раздел исчезнет вместе с Kotlin-сервисом
(задача 14.4 изменения).

### Схема

- **Одна база и одни секреты.** У `server-rs` те же переменные окружения, что у `server` (якорь
  `&server-env` в `docker-compose.prod.yaml`): новая переменная добавляется один раз и попадает в оба.
- **Схемой владеет Kotlin.** Liquibase-миграции применяет `server` на старте; `server-rs` миграций не
  запускает и стартует после того, как `server` стал здоровым (порт открывается после миграций).
  Новые миграции пишутся в `server/src/main/resources/db/changelog/`; копия схемы для Rust —
  `server-rs/migrations/0001_baseline.sql` (`mise run schema-baseline`, CI сверяет её с Liquibase).
- **Фоновые задачи — у Kotlin**: доменные события, письма, сообщения в каналы и периодические задачи
  обрабатывает только `server`, Rust лишь ставит их в очередь. CLI `athletica admin` — тоже Kotlin.
- **Маршруты делит nginx.** В `nginx/prod.conf.template` `location`-ы переведённого раздела указывают на
  `server-rs:8080`, всё остальное `/api/` — на `server:8080`. Раздел переводится целиком; разделы с общим
  префиксом (`/api/auth`, `/api/client-app`) разводятся точными путями, а лимиты частоты и
  `proxy_read_timeout` переезжают вместе с путями раздела.
- **Сессии общие**: оба сервера проверяют одни токены (`JWT_SECRET`) и одну таблицу сессий; данные базы ни один
  не держит в памяти, так что изменение через один сервер видно другому со следующего запроса.

Переведённые разделы — regex-`location`-ы со списком префиксов, по одной на раздел (`$upstream_rs` — своя
переменная, чтобы не путать с `$upstream`); список повторяется в `dev/nginx/dev.conf`:

```nginx
location ~ ^/api/(<префикс>|<префикс>)/ {
    resolver           127.0.0.11 valid=10s;
    set $upstream_rs   http://server-rs:8080;
    proxy_pass         $upstream_rs;
    proxy_set_header   Host $host;
    proxy_set_header   X-Real-IP $remote_addr;
    proxy_set_header   X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header   X-Forwarded-Proto $scheme;
}
```

### Схема при выключении Kotlin

С задачей 14.4 `server-rs` сам применяет миграции sqlx (`server-rs/migrations`, первая — baseline, копия схемы
Liquibase). Пустую базу (новый сервер, стенд e2e) он создаёт сам. На базе, которую мигрировал Liquibase, baseline
не применится: таблицы уже есть, а журнала sqlx `_sqlx_migrations` нет — `server-rs` упадёт на старте. Продакшна
нет, поэтому база сервера или демо при выкатке 14.4 пересоздаётся пустой (данные теряются), до старта `server-rs`:

```bash
cd /opt/athletica-crm
docker compose -f docker-compose.prod.yaml stop server-rs
docker compose -f docker-compose.prod.yaml exec postgres sh -c \
  'dropdb -U "$POSTGRES_USER" --force "$POSTGRES_DB" && createdb -U "$POSTGRES_USER" "$POSTGRES_DB"'
docker compose -f docker-compose.prod.yaml up -d server-rs
```

Если данные нужно сохранить, базу можно пометить мигрированной вместо пересоздания — только когда на ней
применён весь Liquibase той версии, с которой снят baseline (последний деплой Kotlin): при остановленном
`server-rs` удалить таблицы Liquibase и записать baseline в журнал sqlx. `<sha384>` — контрольная сумма файла
той же ревизии, что образ `server-rs`: `shasum -a 384 server-rs/migrations/0001_baseline.sql` в checkout репозитория.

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

`IF NOT EXISTS`: неудачный старт `server-rs` на такой базе оставляет пустую `_sqlx_migrations` (сама baseline
откатывается целиком).

### Порядок перевода раздела

1. Раздел реализован в `server-rs/` с DB-тестами; из корня репозитория зелёные:
   ```bash
   mise run check-rs
   ```
2. `location`-ы раздела переключены на Rust в двух местах: `deploy/nginx/prod.conf.template` (его же берёт стенд
   e2e) и `dev/nginx/dev.conf` (там Rust — `host.docker.internal:8081`).
3. Смешанный стенд проходит без обновления снимков:
   ```bash
   mise run e2e
   ```
4. Merge в `master`: автодеплой собирает оба образа, копирует шаблон nginx и перезапускает nginx.

После деплоя проверить, что раздел отвечает и `server-rs` пишет запросы раздела в журнал:

```bash
docker compose -f docker-compose.prod.yaml logs --tail=50 server-rs
```

### Откат раздела

Убрать `location` раздела (или его префиксы из regex) в `nginx/prod.conf.template` и `dev/nginx/dev.conf` — пути
уйдут в общий `location /api/` на Kotlin — и выкатить push в `master`.
Kotlin-код раздела не удаляется до конца перехода, схема и данные общие, поэтому откат не требует миграций:
данные, записанные Rust, Kotlin читает как свои. Править шаблон nginx на сервере нельзя (раздел 3) — только
через репозиторий; при срочном откате без автодеплоя скопировать исправленный шаблон с локальной машины и
перезапустить nginx:

```bash
scp nginx/prod.conf.template athletica-crm:/opt/athletica-crm/nginx/
ssh athletica-crm 'cd /opt/athletica-crm && docker compose -f docker-compose.prod.yaml restart nginx'
```

### Локально и на стенде e2e

- Dev: `mise run all` поднимает Kotlin (:8080), Rust (:8081, `mise run server-rs`), фронтенд и кабинет;
  dev-nginx делит `/api/` между ними по `dev/nginx/dev.conf`, прокси Vite ходит через dev-nginx
  (без dev-nginx — `API_PROXY=http://localhost:8080 npm run dev`, только Kotlin).
- Мобильные кабинеты (`cabinet/android`, `cabinet/ios`) в dev ходят через dev-nginx на порт 8090 без TLS
  (`http://10.0.2.2:8090/api/` из эмулятора Android, `http://localhost:8090/api/` из симулятора iOS): это тот же
  server-блок, что `clients.athletica.crm`, — самоподписанный сертификат и имя хоста приложениям не нужны.
- `deploy/deploy_to_stand.sh` собирает только `server` и `frontend`; `server-rs` (как и `cabinet`) стенд
  берёт из ghcr.io.
- Стенд e2e (`e2e/stand/`): оверлей собирает `server-rs` из рабочей копии; маршруты разделов — из прод-шаблона,
  дополнительно только тестовый хук часов Rust `/api/test/rs/clock` (`e2e/stand/nginx/`), которым `setClock`
  ставит время обоим серверам.
- `server-rs` в состоянии `Created` и не стартует — `server` не стал здоровым: смотреть `logs server`
  (миграции, база).

