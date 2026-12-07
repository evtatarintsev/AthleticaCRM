#!/usr/bin/env bash
# Baseline-миграция Rust-сервера — схема Liquibase (design.md, D12; задача 14.3). Нужен только Docker:
# схема собирается во временном контейнере Postgres (тот же образ, что в CI и dev), который удаляется в конце.
#
#   ./schema-baseline.sh update — применить чейнджлоги Liquibase на пустую базу и записать её
#                                 `pg_dump --schema-only` в migrations/0001_baseline.sql
#   ./schema-baseline.sh check  — применить чейнджлоги и baseline на пустые базы и сравнить их дампы
#                                 (CI, пока существует Liquibase — до удаления server/ в задаче 14.5)
#
# Чейнджлоги применяются psql по файлам в порядке includeAll (по имени): директивы Liquibase — SQL-комментарии,
# служебных таблиц Liquibase поэтому нет. Из дампа убираются строки, зависящие от запуска или версии
# (`\restrict`, `-- Dumped by`), и настройки сеанса: `set_config('search_path', '')` осталась бы на соединении
# пула после `sqlx migrate`. Остаётся только `SET LOCAL check_function_bodies = false` (функции ссылаются на таблицы,
# созданные позже): baseline применяется одной транзакцией, как её применяет `sqlx migrate`.
#
# Схема Liquibase сравнивается после одного круга дамп → восстановление: pg_dump не идемпотентен на
# `varchar IN (…)` (`ARRAY[…]::text[]` после восстановления печатается как `ARRAY[(…)::text, …]`), а круг
# доводит текст до неподвижной точки — той, что даёт база с baseline.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")"

mode=${1:-check}
changelog=../server/src/main/resources/db/changelog/changes
baseline=migrations/0001_baseline.sql
container=athletica-schema-baseline-$$-$RANDOM

# psql повторяет Liquibase (`update` без контекстов), пока чейнджлоги — SQL-файлы без предусловий и фильтра СУБД
if find "$changelog" -type f ! -name '*.sql' | grep -q . ||
  grep -qiE '^--[[:space:]]*precondition|^--[[:space:]]*changeset.*dbms:' "$changelog"/*.sql; then
  echo "В $changelog есть то, что psql не повторит за Liquibase (не-SQL файл, precondition, dbms):" \
    "сверка схемы — настоящим Liquibase" >&2
  exit 1
fi

docker run -d --rm --name "$container" -e POSTGRES_HOST_AUTH_METHOD=trust postgres:18-alpine3.23 >/dev/null
trap 'docker rm -f "$container" >/dev/null' EXIT
# по TCP: временный сервер инициализации образа слушает только сокет
until docker exec "$container" pg_isready -q -h 127.0.0.1 -U postgres; do sleep 0.5; done

psql() { docker exec -i "$container" psql -X -q -v ON_ERROR_STOP=1 -U postgres "$@"; }

# Ключ блока дампа (`<имя>; Type: <тип>`, как в строке `-- Name:`) и OID объекта: индексы, ограничения, триггеры.
objects() {
  psql -At -F $'\t' -d "$1" <<'SQL'
SELECT c.oid, t.relname || ' ' || c.conname || '; Type: ' ||
       CASE c.contype WHEN 'f' THEN 'FK CONSTRAINT' WHEN 'c' THEN 'CHECK CONSTRAINT' ELSE 'CONSTRAINT' END
FROM pg_constraint c JOIN pg_class t ON t.oid = c.conrelid
WHERE t.relnamespace = 'public'::regnamespace
UNION ALL
SELECT i.oid, i.relname || '; Type: INDEX'
FROM pg_class i
WHERE i.relkind IN ('i', 'I') AND i.relnamespace = 'public'::regnamespace
UNION ALL
SELECT tg.oid, t.relname || ' ' || tg.tgname || '; Type: TRIGGER'
FROM pg_trigger tg JOIN pg_class t ON t.oid = tg.tgrelid
WHERE NOT tg.tgisinternal AND t.relnamespace = 'public'::regnamespace
SQL
}

# Блоки post-data (индексы, ограничения, триггеры) — в порядке OID, то есть создания. pg_dump пишет их по имени,
# а порядок создания решает, какой из уникальных индексов таблицы (и какой внешний ключ) первым сообщит
# о нарушении: от этого зависит имя ограничения в ошибке и код, в который его переводит `on_violation`.
in_creation_order() {
  awk -F '\t' '
    NR == FNR { oid[$2] = $1; next }
    { line[++n] = $0 }
    END {
      key = 0; seq = 0
      for (i = 1; i <= n; i++) {
        if (i == 1 || (line[i] == "--" && line[i + 1] ~ /^-- (Name: |PostgreSQL database dump)/)) {
          seq++; name = line[i + 1]; sub(/^-- Name: /, "", name); sub(/; Schema: .*/, "", name)
          if (name in oid) { key = oid[name]; post = 1 } else if (post) { key = 4294967296 }
          printf "%s%s\t%d\t", (seq > 1 ? "\n" : ""), key, seq
        } else {
          printf "\037"
        }
        printf "%s", line[i]
      }
      print ""
    }' <(objects "$1") - |
    sort -t $'\t' -k1,1n -k2,2n | cut -f3- | tr '\037' '\n'
}

dump() {
  docker exec "$container" pg_dump -U postgres --schema-only --no-owner --no-privileges --no-tablespaces \
    --exclude-table='databasechangelog*' -d "$1" |
    sed -E 's/^SET check_function_bodies = false;$/SET LOCAL check_function_bodies = false;/; /^\\(un)?restrict /d; /^-- Dumped (from|by) /d; /^SET [a-z_]+ = /d; /^SELECT pg_catalog\.set_config/d' |
    cat -s | in_creation_order "$1"
}

psql -c 'CREATE DATABASE liquibase' -c 'CREATE DATABASE roundtrip' -c 'CREATE DATABASE baseline'
for file in "$changelog"/*.sql; do
  psql -d liquibase <"$file"
done
dump liquibase | psql -1 -d roundtrip

case $mode in
  update)
    dump roundtrip >"$baseline"
    echo "Записан $baseline"
    ;;
  check)
    psql -1 -d baseline <"$baseline"
    if ! diff -u <(dump roundtrip) <(dump baseline); then
      echo "Схема baseline расходится со схемой Liquibase: ./schema-baseline.sh update" >&2
      exit 1
    fi
    echo "Схема baseline совпадает со схемой Liquibase"
    ;;
  *)
    echo "Использование: $0 update|check" >&2
    exit 2
    ;;
esac
