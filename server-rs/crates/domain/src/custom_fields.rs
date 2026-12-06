//! Определения кастомных полей организации — аналог `CustomFieldDefinitions`, `DbCustomFieldDefinitions`,
//! `AuditCustomFieldDefinitions`. Набор полей сохраняется целиком: в БД — общие поля колонками, настройки
//! типа — JSON в `config` ([`CustomFieldDefinition::config`]).

use std::collections::{HashMap, HashSet};

use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::{CustomFieldCommon, CustomFieldDefinition};
use athletica_core::errors::AppError;
use athletica_core::ids::CustomFieldDefinitionId;
use athletica_core::values::{CustomFieldKey, kotlin_trim};
use serde_json::{Map, Value, json};
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};

use crate::audit::{self, AuditAction};

/// Сохранённое определение поля.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredDefinition {
    /// Идентификатор строки определения; не меняется при переименовании и смене порядка.
    pub id: CustomFieldDefinitionId,
    /// Позиция в наборе (`display_order`).
    pub position: i32,
    /// Само определение.
    pub definition: CustomFieldDefinition,
}

/// Строка `custom_field_definitions`.
#[derive(FromRow)]
struct DefinitionRow {
    /// Идентификатор строки.
    id: CustomFieldDefinitionId,
    /// Позиция в наборе.
    display_order: i32,
    /// Тип поля.
    field_type: String,
    /// Настройки типа.
    config: Json<Map<String, Value>>,
    /// Общие поля.
    #[sqlx(flatten)]
    common: CommonColumns,
}

/// Общие поля определения в колонках строки.
#[derive(FromRow)]
struct CommonColumns {
    /// Ключ поля.
    field_key: String,
    /// Название поля.
    label: String,
    /// Обязательное.
    is_required: bool,
    /// Участвует в поиске.
    is_searchable: bool,
    /// Доступно для сортировки.
    is_sortable: bool,
}

/// Определения для типа сущности [entity_type] организации [ctx] в порядке `display_order`.
pub async fn all(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    entity_type: &str,
) -> Result<Vec<CustomFieldDefinition>, AppError> {
    let stored = stored(ctx, tx, entity_type).await?;
    Ok(stored.into_iter().map(|it| it.definition).collect())
}

/// Сохранённые определения для [entity_type] организации [ctx] с идентификатором и позицией, в порядке
/// `display_order`.
pub async fn stored(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    entity_type: &str,
) -> Result<Vec<StoredDefinition>, AppError> {
    let rows: Vec<DefinitionRow> = sqlx::query_as(
        "SELECT id, display_order, field_key, label, field_type::text AS field_type, config,
                is_required, is_searchable, is_sortable
         FROM custom_field_definitions
         WHERE org_id = $1 AND entity_type = $2
         ORDER BY display_order",
    )
    .bind(ctx.org_id)
    .bind(entity_type)
    .fetch_all(tx)
    .await?;
    rows.into_iter().map(StoredDefinition::try_from).collect()
}

impl TryFrom<DefinitionRow> for StoredDefinition {
    type Error = AppError;

    fn try_from(row: DefinitionRow) -> Result<Self, AppError> {
        let common = CustomFieldCommon {
            field_key: CustomFieldKey::try_from(row.common.field_key)?,
            label: row.common.label,
            is_required: row.common.is_required,
            is_searchable: row.common.is_searchable,
            is_sortable: row.common.is_sortable,
        };
        let definition = CustomFieldDefinition::from_db(&row.field_type, row.config.0, common)
            .map_err(|err| AppError::Internal(err.into()))?;
        Ok(Self {
            id: row.id,
            position: row.display_order,
            definition,
        })
    }
}

/// Делает [definitions] текущим набором полей [entity_type] организации [ctx]: поля с отсутствующими ключами
/// удаляются, остальные создаются или обновляются с прежним идентификатором, порядок [definitions] — новый
/// `display_order`. Негодное определение — `CUSTOM_FIELD_INVALID_DEFINITION`, повтор ключа —
/// `CUSTOM_FIELD_DUPLICATE_KEY`, обе проверки — до изменений. Каждое добавленное, изменённое (в том числе
/// сдвинутое среди сохранившихся) и удалённое поле — запись в журнале аудита.
pub async fn save_all(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    entity_type: &str,
    definitions: &[CustomFieldDefinition],
) -> Result<(), AppError> {
    for definition in definitions {
        athletica_core::ensure!(
            is_valid(definition),
            "CUSTOM_FIELD_INVALID_DEFINITION",
            format!(
                "Некорректное определение поля {}",
                definition.common().field_key
            )
        );
    }
    let keys: Vec<&str> = definitions
        .iter()
        .map(|it| it.common().field_key.as_str())
        .collect();
    athletica_core::ensure!(
        keys.iter().collect::<HashSet<_>>().len() == keys.len(),
        "CUSTOM_FIELD_DUPLICATE_KEY",
        "Ключи полей повторяются"
    );

    let before = stored(ctx, tx, entity_type).await?;
    sqlx::query(
        "DELETE FROM custom_field_definitions
         WHERE org_id = $1 AND entity_type = $2 AND field_key <> ALL($3)",
    )
    .bind(ctx.org_id)
    .bind(entity_type)
    .bind(&keys)
    .execute(&mut *tx)
    .await?;
    for (position, definition) in (0..).zip(definitions) {
        let common = definition.common();
        sqlx::query(
            "INSERT INTO custom_field_definitions
                 (org_id, entity_type, field_key, label, field_type, config,
                  is_required, is_searchable, is_sortable, display_order)
             VALUES ($1, $2, $3, $4, $5::custom_field_type, $6, $7, $8, $9, $10)
             ON CONFLICT (org_id, entity_type, field_key) DO UPDATE SET
                 label = EXCLUDED.label,
                 field_type = EXCLUDED.field_type,
                 config = EXCLUDED.config,
                 is_required = EXCLUDED.is_required,
                 is_searchable = EXCLUDED.is_searchable,
                 is_sortable = EXCLUDED.is_sortable,
                 display_order = EXCLUDED.display_order",
        )
        .bind(ctx.org_id)
        .bind(entity_type)
        .bind(common.field_key.as_str())
        .bind(&common.label)
        .bind(definition.field_type())
        .bind(Json(definition.config()))
        .bind(common.is_required)
        .bind(common.is_searchable)
        .bind(common.is_sortable)
        .bind(position)
        .execute(&mut *tx)
        .await?;
    }
    let after = stored(ctx, tx, entity_type).await?;
    log_changes(ctx, tx, entity_type, &before, &after).await
}

/// Согласованы ли настройки типа [definition]: у списка есть непустой вариант, границы длины и значения не
/// перевёрнуты, минимальная длина не отрицательна.
fn is_valid(definition: &CustomFieldDefinition) -> bool {
    match definition {
        CustomFieldDefinition::Select { options, .. } => {
            options.iter().any(|it| !kotlin_trim(it).is_empty())
        }
        CustomFieldDefinition::Text {
            min_length,
            max_length,
            ..
        } => {
            let min = min_length.unwrap_or(0);
            min >= 0 && max_length.unwrap_or(i32::MAX) >= min
        }
        CustomFieldDefinition::Number {
            min_value,
            max_value,
            ..
        } => min_value.unwrap_or(i64::MIN) <= max_value.unwrap_or(i64::MAX),
        _ => true,
    }
}

/// Пишет в журнал аудита разницу наборов [before] и [after]: новые поля — `create`; изменённые или сдвинутые
/// относительно других сохранившихся — `update`; исчезнувшие — `delete`.
async fn log_changes(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    entity_type: &str,
    before: &[StoredDefinition],
    after: &[StoredDefinition],
) -> Result<(), AppError> {
    let key = |it: &StoredDefinition| it.definition.common().field_key.clone();
    let before_by_key: HashMap<_, _> = before.iter().map(|it| (key(it), it)).collect();
    let after_keys: HashSet<_> = after.iter().map(key).collect();
    let kept_after: Vec<_> = after
        .iter()
        .map(key)
        .filter(|it| before_by_key.contains_key(it))
        .collect();
    let kept_before: Vec<_> = before
        .iter()
        .map(key)
        .filter(|it| kept_after.contains(it))
        .collect();
    let rank = |keys: &[CustomFieldKey], it: &CustomFieldKey| keys.iter().position(|k| k == it);

    for current in after {
        let field_key = key(current);
        let action = match before_by_key.get(&field_key) {
            None => AuditAction::Create,
            Some(previous)
                if previous.definition != current.definition
                    || rank(&kept_before, &field_key) != rank(&kept_after, &field_key) =>
            {
                AuditAction::Update
            }
            Some(_) => continue,
        };
        let data = audit_data(entity_type, current);
        audit::log(ctx, tx, action, "custom_field", current.id, Some(data)).await?;
    }
    for removed in before.iter().filter(|it| !after_keys.contains(&key(it))) {
        let data = audit_data(entity_type, removed);
        audit::log(
            ctx,
            tx,
            AuditAction::Delete,
            "custom_field",
            removed.id,
            Some(data),
        )
        .await?;
    }
    Ok(())
}

/// Снимок поля [stored] типа сущности [entity_type] для журнала аудита — как `CustomFieldAuditData` в `appJson`.
fn audit_data(entity_type: &str, stored: &StoredDefinition) -> Value {
    json!({
        "entityType": entity_type,
        "position": stored.position,
        "definition": stored.definition.compact_json(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    fn definition(json: Value) -> CustomFieldDefinition {
        serde_json::from_value(json).unwrap()
    }

    fn school() -> CustomFieldDefinition {
        definition(json!({"fieldType": "text", "fieldKey": "school", "label": "Школа"}))
    }

    fn size() -> CustomFieldDefinition {
        definition(json!({"fieldType": "number", "fieldKey": "size", "label": "Размер"}))
    }

    fn uniform() -> CustomFieldDefinition {
        definition(
            json!({"fieldType": "select", "fieldKey": "uniform", "label": "Форма", "options": ["S", "M"]}),
        )
    }

    /// Сохраняет [fields] для клиентов в отдельной транзакции; возвращает записи аудита этого сохранения:
    /// действие, поле и снимок.
    async fn save(
        db: &TestDb,
        ctx: &EmployeeCtx,
        fields: &[CustomFieldDefinition],
    ) -> Result<Vec<(String, String, Value)>, AppError> {
        let mut tx = db.pool.begin().await?;
        let from: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_logs")
            .fetch_one(&mut *tx)
            .await?;
        save_all(ctx, &mut tx, "CLIENT", fields).await?;
        let events = sqlx::query_as(
            "SELECT action_type, data #>> '{definition,fieldKey}', data FROM audit_logs ORDER BY id OFFSET $1",
        )
        .bind(from)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(events)
    }

    async fn ids(db: &TestDb, ctx: &EmployeeCtx) -> HashMap<String, CustomFieldDefinitionId> {
        let mut conn = db.pool.acquire().await.unwrap();
        let stored = stored(ctx, &mut conn, "CLIENT").await.unwrap();
        stored
            .into_iter()
            .map(|it| (it.definition.common().field_key.to_string(), it.id))
            .collect()
    }

    fn actions(events: &[(String, String, Value)]) -> Vec<(&str, &str)> {
        events
            .iter()
            .map(|(action, key, _)| (action.as_str(), key.as_str()))
            .collect()
    }

    #[tokio::test]
    async fn saves_all_types_in_order_and_round_trips() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let fields: Vec<_> = [
            json!({"fieldType": "text", "fieldKey": "nick", "label": "Ник", "isRequired": true, "minLength": 2, "maxLength": 20}),
            json!({"fieldType": "number", "fieldKey": "weight", "label": "Вес", "isSortable": true, "minValue": -5, "maxValue": 300}),
            json!({"fieldType": "date", "fieldKey": "since", "label": "С", "isSearchable": true}),
            json!({"fieldType": "boolean", "fieldKey": "vip", "label": "VIP"}),
            json!({"fieldType": "phone", "fieldKey": "phone", "label": "Телефон"}),
            json!({"fieldType": "email", "fieldKey": "email", "label": "Почта"}),
            json!({"fieldType": "url", "fieldKey": "site", "label": "Сайт"}),
            json!({"fieldType": "select", "fieldKey": "uniform", "label": "Форма", "options": ["S", " "]}),
        ]
        .into_iter()
        .map(definition)
        .collect();
        save(&db, &ctx, &fields).await.unwrap();

        let mut conn = db.pool.acquire().await.unwrap();
        assert_eq!(all(&ctx, &mut conn, "CLIENT").await.unwrap(), fields);
        assert!(all(&ctx, &mut conn, "GROUP").await.unwrap().is_empty());
        let other = db.ctx().await.unwrap();
        assert!(all(&other, &mut conn, "CLIENT").await.unwrap().is_empty());
        let configs: Vec<(String, Value)> = sqlx::query_as(
            "SELECT field_type::text, config FROM custom_field_definitions WHERE field_key IN ('nick', 'vip', 'uniform')
             ORDER BY display_order",
        )
        .fetch_all(&mut *conn)
        .await
        .unwrap();
        assert_eq!(
            configs,
            [
                ("text".into(), json!({"minLength": 2, "maxLength": 20})),
                ("boolean".into(), json!({})),
                ("select".into(), json!({"options": ["S", " "]})),
            ]
        );
    }

    #[tokio::test]
    async fn invalid_or_duplicate_definitions_change_nothing() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        save(&db, &ctx, &[school()]).await.unwrap();
        let invalid = [
            json!({"fieldType": "select", "fieldKey": "empty", "label": "Пусто", "options": [" "]}),
            json!({"fieldType": "text", "fieldKey": "t", "label": "T", "minLength": -1}),
            json!({"fieldType": "text", "fieldKey": "t", "label": "T", "minLength": 5, "maxLength": 4}),
            json!({"fieldType": "number", "fieldKey": "n", "label": "N", "minValue": 5, "maxValue": 4}),
        ];
        for field in invalid {
            let error = save(&db, &ctx, &[definition(field)]).await.unwrap_err();
            assert_eq!(error.code(), "CUSTOM_FIELD_INVALID_DEFINITION");
        }
        let error = save(&db, &ctx, &[size(), size()]).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            "CUSTOM_FIELD_DUPLICATE_KEY: Ключи полей повторяются"
        );
        let mut conn = db.pool.acquire().await.unwrap();
        assert_eq!(all(&ctx, &mut conn, "CLIENT").await.unwrap(), [school()]);
    }

    #[tokio::test]
    async fn audit_follows_kotlin_rules() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        save(&db, &ctx, &[school(), size()]).await.unwrap();

        let events = save(&db, &ctx, &[school(), size(), uniform()])
            .await
            .unwrap();
        assert_eq!(actions(&events), [("create", "uniform")]);
        assert_eq!(
            events[0].2,
            json!({
                "entityType": "CLIENT",
                "position": 2,
                "definition": {"fieldType": "select", "fieldKey": "uniform", "label": "Форма", "options": ["S", "M"]},
            })
        );
        assert!(
            save(&db, &ctx, &[school(), size(), uniform()])
                .await
                .unwrap()
                .is_empty()
        );

        let events = save(&db, &ctx, &[size(), school(), uniform()])
            .await
            .unwrap();
        assert_eq!(actions(&events), [("update", "size"), ("update", "school")]);
        let events = save(&db, &ctx, &[school(), size(), uniform()])
            .await
            .unwrap();
        assert_eq!(actions(&events), [("update", "school"), ("update", "size")]);

        let ids_before = ids(&db, &ctx).await;
        let events = save(&db, &ctx, &[size(), uniform()]).await.unwrap();
        assert_eq!(actions(&events), [("delete", "school")]);
        let events = save(&db, &ctx, &[school(), size(), uniform()])
            .await
            .unwrap();
        assert_eq!(actions(&events), [("create", "school")]);

        let renamed = definition(
            json!({"fieldType": "text", "fieldKey": "school", "label": "Учебное заведение"}),
        );
        let events = save(&db, &ctx, &[uniform(), renamed]).await.unwrap();
        assert_eq!(
            actions(&events),
            [
                ("update", "uniform"),
                ("update", "school"),
                ("delete", "size")
            ]
        );
        let ids_after = ids(&db, &ctx).await;
        assert_eq!(ids_after["uniform"], ids_before["uniform"]);
    }
}
