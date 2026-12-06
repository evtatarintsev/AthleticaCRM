#!/usr/bin/env bash
# Полный прогон e2e: сборка образов из рабочей копии → стенд → Playwright и фаззер → удаление стенда.
#   e2e/stand/run.sh [--keep] [--only-ui | --only-scenarios | --only-fuzz] [--update-snapshots] [--explore]
#                    [аргументы playwright test]
# --keep оставляет стенд поднятым; повторный запуск с ним пересобирает только изменившиеся образы.
# --only-ui / --only-scenarios / --only-fuzz запускают только браузерный смоук, только API-сценарии
# (проекты scenarios, cabinet и time) или только фаззер.
# --update-snapshots перезаписывает снимки API-сценариев; без флага снимки только сверяются.
# --explore запускает фаззер со случайным seed (по умолчанию seed фиксирован в e2e/fuzz/schemathesis.toml).
set -euo pipefail

cd "$(dirname "$0")/../.."

keep=0
ui=1
scenarios=1
fuzz=1
only=0
explore=0
update=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --keep) keep=1 ;;
    --only-ui) only=$((only + 1)) scenarios=0 fuzz=0 ;;
    --only-scenarios) only=$((only + 1)) ui=0 fuzz=0 ;;
    --only-fuzz) only=$((only + 1)) ui=0 scenarios=0 ;;
    --update-snapshots) update=(--update-snapshots=all) ;;
    --explore) explore=1 ;;
    *) break ;;
  esac
  shift
done
if [[ $only -gt 1 ]]; then
  echo "--only-ui, --only-scenarios и --only-fuzz взаимоисключающие" >&2
  exit 2
fi

# Переменные окружения шелла (например, из .envrc) у compose приоритетнее --env-file: убираем их,
# чтобы стенд получил только тестовые значения из e2e.env.
unset $(grep -oE '^[A-Z_]+' e2e/stand/e2e.env)

# Имя стенда — из каталога рабочей копии: стенды разных worktree живут рядом и не мешают друг другу.
# Тот же суффикс у тегов образов (stand/docker-compose.e2e.yaml), чтобы параллельные сборки их не перетирали.
E2E_STAND=$(printf %s "$(basename "$PWD")" | tr '[:upper:]' '[:lower:]' | tr -c 'a-z0-9_-' '-')
export E2E_STAND
compose=(docker compose -p "athletica-e2e-$E2E_STAND"
  -f deploy/docker-compose.prod.yaml -f e2e/stand/docker-compose.e2e.yaml
  --env-file e2e/stand/e2e.env --profile test)

cleanup() {
  local status=$?
  if [[ $status -ne 0 ]]; then
    "${compose[@]}" logs --no-color --tail=200 server server-rs nginx mailpit wiremock || true
  fi
  if [[ $keep -eq 0 ]]; then
    "${compose[@]}" down -v --remove-orphans
  else
    echo "Стенд оставлен; удалить: ${compose[*]} down -v" >&2
  fi
  # последними строками вывода — отчёты этапов, которые дошли до них в этом прогоне
  local reports=()
  [[ $((ui + scenarios)) -gt 0 && -f e2e/playwright-report/index.html ]] &&
    reports+=("Playwright: e2e/playwright-report/index.html (cd e2e && npx playwright show-report)")
  [[ $scenarios -eq 1 && -f e2e/playwright-report-cabinet/index.html ]] &&
    reports+=("Playwright, сценарии кабинета: e2e/playwright-report-cabinet/index.html")
  [[ $scenarios -eq 1 && -f e2e/playwright-report-time/index.html ]] &&
    reports+=("Playwright, сценарии со временем: e2e/playwright-report-time/index.html")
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
[[ $((ui + scenarios)) -gt 0 ]] && rm -rf e2e/playwright-report e2e/playwright-report-cabinet e2e/playwright-report-time
[[ $fuzz -eq 1 ]] && rm -rf e2e/fuzz/.run e2e/fuzz-report

e2e/stand/certs.sh
if [[ ! -d e2e/node_modules ]]; then
  (cd e2e && npm ci --no-audit --no-fund)
fi

"${compose[@]}" up -d --wait --build postgres rustfs mailpit server server-rs frontend cabinet nginx

# Этапы независимы: упавший смоук-набор не отменяет фаззер, код выхода — ненулевой, если упал любой.
failed=0
# Параллельная часть: браузерный смоук и API-сценарии; затем сценарии кабинета и сценарии со временем по одному
# (они двигают часы стенда, design изменения openspec regression-suite, решение 6).
projects=()
[[ $ui -eq 1 ]] && projects+=(--project ui)
[[ $scenarios -eq 1 ]] && projects+=(--project scenarios)
if [[ ${#projects[@]} -gt 0 ]]; then
  "${compose[@]}" run --rm playwright "${projects[@]}" ${update[@]+"${update[@]}"} --pass-with-no-tests "$@" ||
    failed=1
fi
if [[ $scenarios -eq 1 ]]; then
  # кабинет — после смоука: вход в кабинет ограничен nginx по IP, а IP раннера общий; до time — часы ещё не сдвинуты
  "${compose[@]}" run --rm -e E2E_REPORT_DIR=playwright-report-cabinet playwright --project cabinet --workers 1 \
    ${update[@]+"${update[@]}"} --pass-with-no-tests "$@" || failed=1
  "${compose[@]}" run --rm -e E2E_REPORT_DIR=playwright-report-time playwright --project time --workers 1 \
    ${update[@]+"${update[@]}"} --pass-with-no-tests "$@" || failed=1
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
