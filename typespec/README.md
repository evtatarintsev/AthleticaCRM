# Спека API и эмиттеры

Спека HTTP API на [TypeSpec](https://typespec.io) и собственные эмиттеры, которые генерируют
по ней код сервера и клиентов. Цель — spec-first: роуты и схемы описываются здесь, а не в Kotlin.

Переход идёт по шагам: сейчас генерация пишет в `typespec/tsp-output/` (не коммитится) и в сборку
проекта не подключена; сервер по-прежнему работает на `RouteWithContext`, а контракты веб-клиента
собирает `:server:generateWebContracts`.

## Структура

| Путь | Что это |
|---|---|
| `main.tsp` | Спека: модели, scalar'ы и операции, сгруппированные в `interface` по сущностям |
| `bindings/kotlin.tsp` | Привязки `@@kotlinType`: типы спеки, которые уже есть в Kotlin (`shared`), не генерируются |
| `tspconfig.yaml` | Опции эмиттеров; какой эмиттер запускать, выбирает команда (`--emit`) |
| `emitters/ktor/` | Эмиттер Kotlin/Ktor: модели, интерфейсы `<Сущность>Api` и `Route.athleticaRoutes()` |

Эмиттеры — npm workspaces; у каждого свои golden-тесты (`test/cases/<кейс>/main.tsp` → `expected/`).

## Команды

```bash
mise run generate:server   # Kotlin: модели (shared) + интерфейсы и роуты (server)
mise run generate          # все цели
mise run typespec-test     # golden-тесты эмиттеров
```

Обновить golden-файлы после намеренного изменения вывода эмиттера:

```bash
cd typespec/emitters/ktor && npm run build && UPDATE=1 node --test dist/test/*.test.js
```

## Привязка к существующим типам

Тип спеки, у которого в Kotlin уже есть класс (id, `Money`, value-класс с инвариантом, доменный enum,
дискриминированный union), привязывается в `bindings/kotlin.tsp`:

```tsp
@@kotlinType(Athletica.ClientId, "org.athletica.crm.core.entityids.ClientId");
```

Такой тип не генерируется; код ссылается на указанный класс, а query/path/header-параметры
разбираются его сериализатором. У привязанного union не генерируются и варианты.

## Известные ограничения

- Спека снята с сервера раньше части роутов: нет `reports/*`, `clients/medical-certificate/*`,
  `org/medical-certificates*`, `client-app/auth/mobile/*`, `client-app/auth/request-call`.
- Дефолты полей (`= emptyList()`) в спеке не выражены: такие поля генерируются как `T? = null`.
- Эмиттера TypeScript (zod-схемы и манифест `endpoints` для `web/` и `cabinet/`) пока нет.
