# Athletica CRM
## Система управления спортивными школами

### 📚 Документация

**Начните с**: [`docs/INDEX.md`](./docs/INDEX.md) — навигация по всей документации

**Основные документы**:
- 📋 [`docs/USECASES_CORE.md`](./docs/USECASES_CORE.md) — 28+ юзкейсов ядра CRM (4 модуля)
- 🏗️ [`docs/ARCHITECTURE_CORE.md`](./docs/ARCHITECTURE_CORE.md) — архитектура, модель данных, бизнес-правила
- 📅 [`docs/PLANNING_SUMMARY.md`](./docs/PLANNING_SUMMARY.md) — MVP план, timeline, критичные решения
- ⚡ [`docs/QUICK_REFERENCE.md`](./docs/QUICK_REFERENCE.md) — быстрая справка для разработчиков

**Другие документы**:
- [`server/README.md`](./server/README.md) — сервер API на Rust: крейты, команды, тесты, воркеры, схема базы
- [Веб-админка](./docs/platform-admin.md) — операции платформы
- [`docs/cli.md`](./docs/cli.md) — запуск сервера
- [`docs/ledger.md`](./docs/ledger.md) — главная книга, кассы, продажи и баланс клиентов
- [`docs/employee-access-flow.md`](./docs/employee-access-flow.md) — доступы сотрудников

---

### 🚀 Локальный запуск через https://app.athletica.crm

Dev-окружение лежит в `dev/`: compose (`dev/docker-compose.yaml`), конфиг dev-nginx и сертификаты.
Dev-nginx отдаёт лендинг на `athletica.crm` и проксирует CRM на
`app.athletica.crm` — фронт (Vite, :5173) и API (сервер на Rust, :8081), — а также RustFS по HTTPS на самоподписанном сертификате. HTTPS нужен, чтобы страница была secure context
(без него в браузере нет `crypto.randomUUID`, `navigator.clipboard` и т.п.).

0. Rust, Node и Java (для Android-кабинета) ставит [mise](https://mise.jdx.dev): `mise trust && mise install`
   (список задач — `mise tasks`).
1. Переменные окружения — в `[env]` файла `mise.local.toml` в корне (в git не попадает). mise
   передаёт их в `mise run compose` и `mise run server`, а в обычном шелле — после `mise activate`.
   Корневой `.env` больше не читается. Обязательные и необязательные переменные с рабочими
   для dev значениями — в `mise.local.toml.example`:
   ```bash
   cp mise.local.toml.example mise.local.toml
   ```
   Полный список переменных сервера с умолчаниями — `server/crates/server/src/config.rs`
   (перечень — `server/README.md`, «Запуск»).
2. Хосты в `/etc/hosts`:
   ```
   127.0.0.1 athletica.crm app.athletica.crm admin.athletica.crm clients.athletica.crm minio.athletica.crm console.minio.athletica.crm
   ```
3. Сертификат (кладётся в `dev/nginx/certs/`, в git не попадает; перевыпустить, если в нём нет
   `admin.athletica.crm`):
   ```bash
   ./dev/nginx/gen-dev-cert.sh
   ```
4. Добавить сертификат в доверенные (macOS) — без этого браузер покажет предупреждение,
   а сервер не сможет подписывать ссылки на файлы через `https://minio.athletica.crm`:
   ```bash
   sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain dev/nginx/certs/dev.crt
   ```
   После этого перезапустить браузер.
5. Инфраструктура:
   ```bash
   mise run compose
   ```
   После изменения `dev/docker-compose.yaml` контейнеры нужно пересоздать (`mise run compose`),
   `docker compose restart` новых томов и портов не подхватывает.
6. Бэкенд с `STORAGE_PUBLIC_ENDPOINT=https://minio.athletica.crm` (`STORAGE_ENDPOINT` остаётся
   `http://localhost:9000`):
   ```bash
   mise run server
   ```
   Сервер (`server/`, порт 8081) на старте применяет миграции базы; dev-nginx отправляет на него всё `/api/`
   (`dev/nginx/dev.conf`). Сервер, фронтенд и кабинет разом — `mise run all`.
   Ссылки в письмах подтверждения email и сброса пароля берутся из `CRM_PUBLIC_URL`.
   По умолчанию это `https://app.athletica.crm` (dev-nginx). Для другого адреса CRM задайте
   переменную перед запуском сервера; в production Compose по умолчанию использует `https://app.${DOMAIN}`.
7. Фронтенд:
   ```bash
   (cd crm/web && npm ci) && mise run web
   ```
8. Открыть https://app.athletica.crm/ (CRM) или https://athletica.crm/ (лендинг).

#### Веб-админка в dev

Выполните шаги с hosts и сертификатом выше. Создайте локальную учётную запись и соберите интерфейс.

```bash
touch dev/nginx/certs/admin.htpasswd
htpasswd -B dev/nginx/certs/admin.htpasswd LOGIN
chmod 644 dev/nginx/certs/admin.htpasswd
(cd crm/web && npm run build:admin)
```

Админка использует Unix-сокет внутри Docker, в том числе в Docker Desktop. Остановите
локальный `mise run server`, если он запущен. В шелле с `mise activate` запустите основной
сервер из корня проекта через Compose. Сервер занимает тот же порт 8081.

```bash
docker compose -f dev/docker-compose.yaml --profile admin up -d --build
```

Откройте [admin.athletica.crm](https://admin.athletica.crm). VPN для dev не нужен.
Для возврата к запуску с хоста остановите контейнер `server` командой
`docker compose -f dev/docker-compose.yaml --profile admin stop server`, затем запустите
`mise run server`. После правок интерфейса повторите `npm run build:admin`.

#### Переход со старой раскладки

Каталоги переехали: `web/` → `crm/web/`, `cabinet/` → `cabinet/web/`, dev-окружение → `dev/`,
файлы деплоя → `deploy/`. Неотслеживаемые артефакты остаются по старым путям,
их нужно удалить один раз (проверить список — `git clean -ndX`):
```bash
git clean -fdX web cabinet/node_modules cabinet/dist nginx bin mobile .gradle build .kotlin
```
Compose-проект по-прежнему называется по каталогу чекаута (`COMPOSE_PROJECT_NAME` из `[env]` в
`mise.toml`), поэтому тома и данные сохраняются, а у каждого worktree своё окружение. Запускать
compose нужно через `mise run compose` (или в шелле с `mise activate`): голый `docker compose` в `dev/`
назовёт проект `dev`. Сертификат перевыпускается командой из шага 3.

Dev-базу, созданную прежним сервером на Kotlin, сервер на Rust не примет (нет журнала миграций
`_sqlx_migrations`): её один раз пересоздают или помечают — `deploy/DEPLOY.md`, раздел 9.

---

### Единый язык (Ubiquitous language)

- **AthleticaCRM** — название проекта
- **Организация (Школа)** — спортивная организация, предоставляющая услуги
- **Сотрудник** — работник, занимающий определенную должность
- **Клиент** — участник занятий
- **Группа** — класс/курс (e.g. "Йога ПН/СР")
- **Дисциплина** — вид спорта/активности
- **Абонемент (Membership)** — подписка клиента на занятия
- **Занятие (Instance)** — реальное занятие (e.g. "Йога в ПН 18:00")
- **Посещение (Attendance)** — факт посещения клиентом занятия
- **Тариф (Tariff)** — тарифный план (цена, период, кол-во занятий)
- **Расписание (Schedule)** — расписание группы на неделю
- **Помещение (Room)** — зал, где проходят занятия
