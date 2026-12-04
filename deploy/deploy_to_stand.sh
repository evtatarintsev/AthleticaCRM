#!/usr/bin/env bash
#
# Быстрая выкатка на уже настроенный стенд.
#
#   deploy/deploy_to_stand.sh <ip> [опции]
#
# Делает то же, что workflow .github/workflows/docker.yml, но без GitHub:
# собирает артефакты локальным Gradle (тёплый кэш → быстро), пакует их
# в те же образы, что собирает CI, заливает их на сервер через ssh
# и перезапускает стек. Реестр ghcr.io не участвует.
#
# Предполагается, что стенд уже поднят deploy/scripts/setup-server.sh:
# на нём есть $DEPLOY_PATH/.env, тома с данными и сертификат.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

DEPLOY_USER="${DEPLOY_USER:-deploy}"
DEPLOY_PATH="${DEPLOY_PATH:-/opt/athletica-crm}"
SSH_KEY="${SSH_KEY:-$HOME/.ssh/athletica_deploy}"
COMPOSE_FILE="docker-compose.prod.yaml"
SKIP_GRADLE=0
ONLY=""

BOLD=$'\033[1m'; RED=$'\033[31m'; GREEN=$'\033[32m'; YELLOW=$'\033[33m'; DIM=$'\033[2m'; OFF=$'\033[0m'
info() { printf '%s==>%s %s\n' "$BOLD" "$OFF" "$1"; }
hint() { printf '%s    %s%s\n' "$DIM" "$1" "$OFF"; }
warn() { printf '%s !%s %s\n' "$YELLOW" "$OFF" "$1"; }
die()  { printf '%sОшибка:%s %s\n' "$RED" "$OFF" "$1" >&2; exit 1; }

usage() {
    cat <<'USAGE'
Использование: deploy/deploy_to_stand.sh <ip|hostname> [опции]

Опции:
  -u, --user USER     пользователь на сервере (по умолчанию deploy)
  -p, --path PATH     каталог проекта на сервере (по умолчанию /opt/athletica-crm)
  -i, --key FILE      приватный ssh-ключ (по умолчанию ~/.ssh/athletica_deploy)
      --only server   выкатить только сервер
      --only frontend выкатить только веб-фронтенд (crm/web/)
      --skip-gradle   не пересобирать артефакты, взять готовые из server/build/
  -h, --help          эта справка

Переменные окружения DEPLOY_USER, DEPLOY_PATH, SSH_KEY работают так же, как опции.
USAGE
}

SERVER_HOST=""
while [ $# -gt 0 ]; do
    case "$1" in
        -u|--user) DEPLOY_USER="$2"; shift 2 ;;
        -p|--path) DEPLOY_PATH="$2"; shift 2 ;;
        -i|--key)  SSH_KEY="$2"; shift 2 ;;
        --only)    ONLY="$2"; shift 2 ;;
        --skip-gradle) SKIP_GRADLE=1; shift ;;
        -h|--help) usage; exit 0 ;;
        -*) usage; die "неизвестная опция $1" ;;
        *)  [ -z "$SERVER_HOST" ] || die "лишний аргумент $1"; SERVER_HOST="$1"; shift ;;
    esac
done

[ -n "$SERVER_HOST" ] || { usage; exit 1; }
case "$ONLY" in ""|server|frontend) ;; *) die "--only принимает server или frontend" ;; esac

DEPLOY_SERVER=1; DEPLOY_FRONTEND=1
if [ -n "$ONLY" ]; then
    [ "$ONLY" = "server" ] || DEPLOY_SERVER=0
    [ "$ONLY" = "frontend" ] || DEPLOY_FRONTEND=0
fi

command -v docker >/dev/null || die "не найден docker"
docker info >/dev/null 2>&1 || die "демон docker не запущен"

SSH_OPTS=(-o ConnectTimeout=10 -o StrictHostKeyChecking=accept-new)
[ -f "$SSH_KEY" ] && SSH_OPTS+=(-i "$SSH_KEY" -o IdentitiesOnly=yes)
REMOTE="$DEPLOY_USER@$SERVER_HOST"
ssh_do() { ssh "${SSH_OPTS[@]}" "$REMOTE" "$@"; }

STARTED_AT=$SECONDS

# ── 1. Проверка стенда ────────────────────────────────────────────────────────
info "Проверяю стенд $REMOTE"
ssh_do true 2>/dev/null || die "нет ssh-доступа к $REMOTE (ключ $SSH_KEY)"
ssh_do "test -f '$DEPLOY_PATH/.env'" \
    || die "на сервере нет $DEPLOY_PATH/.env — стенд не настроен, сначала deploy/scripts/setup-server.sh"
ssh_do "docker info >/dev/null 2>&1" || die "на сервере недоступен docker под пользователем $DEPLOY_USER"

# Имена образов в compose завязаны на GITHUB_REPOSITORY из .env стенда:
# собранные локально образы должны получить ровно эти теги.
REPO=$(ssh_do "grep -E '^GITHUB_REPOSITORY=' '$DEPLOY_PATH/.env' | tail -1 | cut -d= -f2-" | tr -d '"'"'"' \r')
[ -n "$REPO" ] || die "в $DEPLOY_PATH/.env не задан GITHUB_REPOSITORY"
IMAGE_SERVER="ghcr.io/$REPO/server:latest"
IMAGE_FRONTEND="ghcr.io/$REPO/frontend:latest"

REMOTE_ARCH=$(ssh_do "uname -m" | tr -d '\r')
case "$REMOTE_ARCH" in
    x86_64|amd64)   PLATFORM="linux/amd64" ;;
    aarch64|arm64)  PLATFORM="linux/arm64" ;;
    *) die "неизвестная архитектура сервера: $REMOTE_ARCH" ;;
esac
hint "образы: $IMAGE_SERVER, $IMAGE_FRONTEND ($PLATFORM)"

# ── 2. Локальная сборка артефактов ────────────────────────────────────────────
JAR="../server/build/libs/athletica.jar"

if [ "$DEPLOY_SERVER" = "0" ]; then
    : # Gradle не нужен: фронтенд собирается в своём Dockerfile
elif [ "$SKIP_GRADLE" = "1" ]; then
    warn "Gradle пропущен, использую то, что уже лежит в ../server/build/"
else
    info "Собираю артефакты: shadowJar"
    ../server/gradlew -p ../server shadowJar
fi

[ "$DEPLOY_SERVER" = "0" ] || [ -f "$JAR" ] || die "нет $JAR"

# ── 3. Образы из готовых артефактов ───────────────────────────────────────────
# server/Dockerfile собирает проект внутри контейнера — это долго. Здесь
# берём тот же базовый образ и кладём в него уже собранное.
CONTEXT=$(mktemp -d)
BUILD_LOG=$(mktemp)
trap 'rm -rf "$CONTEXT" "$BUILD_LOG"' EXIT

build_image() {
    local tag="$1" dockerfile="$2"
    docker build --platform "$PLATFORM" -f "$dockerfile" -t "$tag" "$CONTEXT" \
        >"$BUILD_LOG" 2>&1 || { cat "$BUILD_LOG" >&2; die "не собрался образ $tag"; }
}

# Тот же JRE, что в server/Dockerfile: toolchain в Gradle закреплён на 25,
# поэтому байткод jar от JDK разработчика не зависит.
if [ "$DEPLOY_SERVER" = "1" ]; then
    info "Собираю образ сервера"
    cp "$JAR" "$CONTEXT/athletica.jar"
    cat > "$CONTEXT/server.Dockerfile" <<'DOCKERFILE'
FROM eclipse-temurin:25-jre-alpine
WORKDIR /app
COPY athletica.jar athletica.jar
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "athletica.jar"]
CMD ["serve"]
DOCKERFILE
    build_image "$IMAGE_SERVER" "$CONTEXT/server.Dockerfile"
fi

if [ "$DEPLOY_FRONTEND" = "1" ]; then
    info "Собираю образ нового веб-фронтенда (crm/web/)"
    # Сборка идёт внутри crm/web/Dockerfile (npm ci + проверки + vite build).
    docker build --platform "$PLATFORM" -t "$IMAGE_FRONTEND" ../crm/web >"$BUILD_LOG" 2>&1 \
        || { cat "$BUILD_LOG" >&2; die "не собрался образ $IMAGE_FRONTEND"; }
fi

# ── 4. Перенос образов на стенд ───────────────────────────────────────────────
IMAGES=()
[ "$DEPLOY_SERVER" = "1" ] && IMAGES+=("$IMAGE_SERVER")
[ "$DEPLOY_FRONTEND" = "1" ] && IMAGES+=("$IMAGE_FRONTEND")

info "Заливаю образы на $SERVER_HOST"
hint "$(docker image inspect "${IMAGES[@]}" --format '{{.RepoTags}} {{.Size}} байт' | tr '\n' ' ')"
docker save "${IMAGES[@]}" | gzip -1 | ssh "${SSH_OPTS[@]}" "$REMOTE" "gunzip | docker load"

# ── 5. Инфраструктурные файлы ─────────────────────────────────────────────────
info "Копирую $COMPOSE_FILE, шаблон и сниппет nginx и задачу автопродления TLS"
scp "${SSH_OPTS[@]}" -q "$COMPOSE_FILE" "$REMOTE:$DEPLOY_PATH/$COMPOSE_FILE"
ssh_do "mkdir -p '$DEPLOY_PATH/nginx' '$DEPLOY_PATH/scripts'"
scp "${SSH_OPTS[@]}" -q nginx/prod.conf.template "$REMOTE:$DEPLOY_PATH/nginx/prod.conf.template"
scp "${SSH_OPTS[@]}" -q nginx/security-headers.conf "$REMOTE:$DEPLOY_PATH/nginx/security-headers.conf"
scp "${SSH_OPTS[@]}" -q scripts/renew-certificates.sh "$REMOTE:$DEPLOY_PATH/scripts/renew-certificates.sh"

# ── 6. Перезапуск стека ───────────────────────────────────────────────────────
# Без `pull`: образы уже лежат на сервере, иначе ghcr.io перетрёт их своими.
info "Перезапускаю стек"
ssh_do "set -e
cd '$DEPLOY_PATH'
docker compose -f $COMPOSE_FILE up -d
docker compose -f $COMPOSE_FILE restart nginx
bash scripts/renew-certificates.sh --install-cron
docker image prune -f >/dev/null
docker compose -f $COMPOSE_FILE ps"

DOMAIN=$(ssh_do "grep -E '^DOMAIN=' '$DEPLOY_PATH/.env' | tail -1 | cut -d= -f2-" | tr -d '"'"'"' \r')
if [ -n "$DOMAIN" ]; then
    printf 'Проверяю https://app.%s/api/ … ' "$DOMAIN"
    CODE=$(curl -s -o /dev/null -w '%{http_code}' --max-time 20 "https://app.$DOMAIN/api/" || true)
    case "$CODE" in
        2*|3*|4*) printf '%sHTTP %s%s\n' "$GREEN" "$CODE" "$OFF" ;;
        *) printf '%sHTTP %s%s\n' "$YELLOW" "${CODE:-нет ответа}" "$OFF"
           hint "логи: ssh $REMOTE 'cd $DEPLOY_PATH && docker compose -f $COMPOSE_FILE logs --tail=50 server'" ;;
    esac
fi

printf '%sГотово за %d с.%s\n' "$GREEN" "$((SECONDS - STARTED_AT))" "$OFF"
