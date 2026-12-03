#!/usr/bin/env bash
# Полный прогон e2e: сборка образов из рабочей копии → стенд → Playwright и фаззер → удаление стенда.
#   e2e/stand/run.sh [--keep] [--only-ui | --only-fuzz] [--explore] [аргументы playwright test]
# --keep оставляет стенд поднятым; повторный запуск с ним пересобирает только изменившиеся образы.
# --only-ui / --only-fuzz запускают только смоук-набор Playwright или только фаззер.
# --explore запускает фаззер со случайным seed (по умолчанию seed фиксирован в e2e/fuzz/schemathesis.toml).
set -euo pipefail

cd "$(dirname "$0")/../.."

keep=0
ui=1
fuzz=1
explore=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --keep) keep=1 ;;
    --only-ui) fuzz=0 ;;
    --only-fuzz) ui=0 ;;
    --explore) explore=1 ;;
    *) break ;;
  esac
  shift
done
if [[ $ui -eq 0 && $fuzz -eq 0 ]]; then
  echo "--only-ui и --only-fuzz взаимоисключающие" >&2
  exit 2
fi

# Переменные окружения шелла (например, из .envrc) у compose приоритетнее --env-file: убираем их,
# чтобы стенд получил только тестовые значения из e2e.env.
unset $(grep -oE '^[A-Z_]+' e2e/stand/e2e.env)

compose=(docker compose -p athletica-e2e
  -f deploy/docker-compose.prod.yaml -f e2e/stand/docker-compose.e2e.yaml
  --env-file e2e/stand/e2e.env --profile test)

cleanup() {
  local status=$?
  if [[ $status -ne 0 ]]; then
    "${compose[@]}" logs --no-color --tail=200 server nginx mailpit || true
  fi
  if [[ $keep -eq 0 ]]; then
    "${compose[@]}" down -v --remove-orphans
  fi
  # последними строками вывода — отчёты этапов, которые дошли до них в этом прогоне
  local reports=()
  [[ $ui -eq 1 && -f e2e/playwright-report/index.html ]] &&
    reports+=("Playwright: e2e/playwright-report/index.html (cd e2e && npx playwright show-report)")
  [[ $fuzz -eq 1 && -f e2e/fuzz-report/crm/index.html ]] && reports+=("Фаззер CRM: e2e/fuzz-report/crm/index.html")
  [[ $fuzz -eq 1 && -f e2e/fuzz-report/cabinet/index.html ]] &&
    reports+=("Фаззер кабинета: e2e/fuzz-report/cabinet/index.html")
  if [[ ${#reports[@]} -gt 0 ]]; then
    echo >&2
    echo "Отчёты:" >&2
    printf '  %s\n' "${reports[@]}" >&2
  fi
  exit "$status"
}
trap cleanup EXIT

# отчёты прошлого прогона не должны выдавать себя за отчёты этого
[[ $ui -eq 1 ]] && rm -rf e2e/playwright-report
[[ $fuzz -eq 1 ]] && rm -rf e2e/fuzz/.run e2e/fuzz-report

e2e/stand/certs.sh
if [[ ! -d e2e/node_modules ]]; then
  (cd e2e && npm ci --no-audit --no-fund)
fi

"${compose[@]}" up -d --wait --build postgres rustfs mailpit server frontend cabinet nginx

# Этапы независимы: упавший смоук-набор не отменяет фаззер, код выхода — ненулевой, если упал любой.
failed=0
if [[ $ui -eq 1 ]]; then
  "${compose[@]}" run --rm playwright "$@" || failed=1
fi
if [[ $fuzz -eq 1 ]]; then
  mkdir -p e2e/fuzz-report
  "${compose[@]}" run --rm playwright --config fuzz/prepare.config.ts || exit 1
  seed=()
  if [[ $explore -eq 1 ]]; then
    seed=(--seed "$RANDOM$RANDOM")
    echo "Фаззер: случайный ${seed[1]}" >&2
  fi
  # контур кабинета от имени клиента и контур CRM от имени владельца — на своих хостах nginx.
  # Кабинет первым: CRM фаззит client-app-admin/set-enabled и clients/archive и может отключить клиенту кабинет.
  "${compose[@]}" run --rm schemathesis --report-dir cabinet --report-html-path cabinet \
    --url https://clients.e2e.test --include-path-regex '^/api/client-app/' \
    ${seed[@]+"${seed[@]}"} || failed=1
  "${compose[@]}" run --rm schemathesis --report-dir crm --report-html-path crm --exclude-path-regex '^/api/client-app/' \
    ${seed[@]+"${seed[@]}"} || failed=1
fi
exit "$failed"
