//! Источники привлечения клиентов — аналог `domain/leadSource` (`LeadSources`, `DbLeadSource`,
//! `AuditLeadSources`, `LeadSourceDescription`).

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{LeadSourceId, OrgId};
use athletica_core::lang::Lang;
use athletica_core::values::NonBlankName;
use athletica_core::values::kotlin_trim;
use i18n::refdata::{
    LEAD_SOURCE_ALREADY_EXISTS, LEAD_SOURCE_NOT_FOUND, lead_source_description_too_long,
};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::audit::{self, AuditAction};

/// Источник привлечения клиента.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct LeadSource {
    /// Идентификатор источника.
    id: LeadSourceId,
    /// Название источника.
    name: String,
    /// Пояснение: что относится к источнику.
    description: LeadSourceDescription,
}

impl LeadSource {
    /// Новый, ещё не сохранённый источник [id] с названием [name] и пояснением [description]; запись —
    /// [`LeadSource::save`].
    pub fn new(id: LeadSourceId, name: NonBlankName, description: LeadSourceDescription) -> Self {
        Self {
            id,
            name: name.into(),
            description,
        }
    }

    /// Идентификатор источника.
    pub fn id(&self) -> LeadSourceId {
        self.id
    }

    /// Название источника.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Пояснение источника.
    pub fn description(&self) -> &LeadSourceDescription {
        &self.description
    }

    /// Копия с названием [name] и пояснением [description], без записи в БД.
    pub fn with(self, name: NonBlankName, description: LeadSourceDescription) -> Self {
        Self {
            name: name.into(),
            description,
            ..self
        }
    }

    /// Сохраняет источник в организации [ctx]: INSERT нового или UPDATE существующего; название, занятое в
    /// организации, — `LEAD_SOURCE_ALREADY_EXISTS`. Пишет снимок в журнал аудита.
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO lead_sources (id, org_id, name, description) VALUES ($1, $2, $3, $4)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, description = EXCLUDED.description
             WHERE lead_sources.org_id = $2",
        )
        .bind(self.id)
        .bind(ctx.org_id)
        .bind(&self.name)
        .bind(self.description.as_str())
        .execute(&mut *tx)
        .await
        .on_violation("lead_sources_org_name_unique", || {
            AppError::domain(
                "LEAD_SOURCE_ALREADY_EXISTS",
                LEAD_SOURCE_ALREADY_EXISTS.get(ctx.lang),
            )
        })?;
        let data = json!({ "name": self.name, "description": self.description.as_str() });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "lead_source",
            self.id,
            Some(data),
        )
        .await
    }

    /// Удаляет источник из организации [ctx] и пишет удаление в журнал аудита.
    pub async fn delete(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query("DELETE FROM lead_sources WHERE id = $1 AND org_id = $2")
            .bind(self.id)
            .bind(ctx.org_id)
            .execute(&mut *tx)
            .await?;
        audit::log(ctx, tx, AuditAction::Delete, "lead_source", self.id, None).await
    }
}

/// Источник [id] организации [ctx]; `LEAD_SOURCE_NOT_FOUND`, если его нет.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: LeadSourceId,
) -> Result<LeadSource, AppError> {
    let lead_source = by_ids(ctx, tx, &[id]).await?.pop();
    Ok(athletica_core::ensure_some!(
        lead_source,
        "LEAD_SOURCE_NOT_FOUND",
        LEAD_SOURCE_NOT_FOUND.get(ctx.lang)
    ))
}

/// Есть ли источник [id] в организации [org_id]. Внешний ключ на `lead_sources` организацию не видит, поэтому
/// команды, принимающие идентификатор источника от клиента API, проверяют его этим запросом в своей транзакции.
pub async fn in_org(
    tx: &mut PgConnection,
    org_id: OrgId,
    id: LeadSourceId,
) -> Result<bool, AppError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM lead_sources WHERE id = $1 AND org_id = $2")
            .bind(id)
            .bind(org_id)
            .fetch_optional(tx)
            .await?;
    Ok(found.is_some())
}

/// Все источники организации [ctx] по названию — `LeadSources.list`.
pub async fn all(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<Vec<LeadSource>, AppError> {
    Ok(sqlx::query_as(
        "SELECT id, name, description FROM lead_sources WHERE org_id = $1 ORDER BY name",
    )
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?)
}

/// Источники [ids] организации [ctx], повторы не учитываются; `LEAD_SOURCE_NOT_FOUND`, если хотя бы одного нет.
pub async fn by_ids(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    ids: &[LeadSourceId],
) -> Result<Vec<LeadSource>, AppError> {
    let mut ids: Vec<Uuid> = ids.iter().map(|id| id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let lead_sources: Vec<LeadSource> = sqlx::query_as(
        "SELECT id, name, description FROM lead_sources WHERE id = ANY($1) AND org_id = $2",
    )
    .bind(&ids)
    .bind(ctx.org_id)
    .fetch_all(tx)
    .await?;
    athletica_core::ensure!(
        lead_sources.len() == ids.len(),
        "LEAD_SOURCE_NOT_FOUND",
        LEAD_SOURCE_NOT_FOUND.get(ctx.lang)
    );
    Ok(lead_sources)
}

/// Пояснение к источнику без пробелов по краям, не длиннее [`LeadSourceDescription::MAX_LENGTH`] символов;
/// отсутствие пояснения — пустая строка. Из ввода создаётся только через [`LeadSourceDescription::parse`].
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(transparent)]
pub struct LeadSourceDescription(String);

impl LeadSourceDescription {
    /// Наибольшая длина пояснения в символах UTF-16, как `String.length` в Kotlin.
    pub const MAX_LENGTH: usize = 500;

    /// Пояснение из ввода [raw] без пробелов по краям; длиннее [`Self::MAX_LENGTH`] —
    /// `LEAD_SOURCE_DESCRIPTION_TOO_LONG` с текстом на языке [lang].
    pub fn parse(raw: &str, lang: Lang) -> Result<Self, AppError> {
        let trimmed = kotlin_trim(raw);
        athletica_core::ensure!(
            trimmed.encode_utf16().count() <= Self::MAX_LENGTH,
            "LEAD_SOURCE_DESCRIPTION_TOO_LONG",
            lead_source_description_too_long(lang, Self::MAX_LENGTH)
        );
        Ok(Self(trimmed.to_owned()))
    }

    /// Значение пояснения.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use athletica_core::testing::TestDb;

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    fn description(value: &str) -> LeadSourceDescription {
        LeadSourceDescription::parse(value, Lang::Ru).unwrap()
    }

    #[test]
    fn description_is_trimmed_and_limited_like_kotlin() {
        assert_eq!(
            description("  Листовки у зала \n").as_str(),
            "Листовки у зала"
        );
        assert_eq!(description("   \t ").as_str(), "");
        assert_eq!(
            description(&format!("  {}  ", "а".repeat(500)))
                .as_str()
                .chars()
                .count(),
            500
        );
        let error = LeadSourceDescription::parse(&"а".repeat(501), Lang::En).unwrap_err();
        assert_eq!(
            error.to_string(),
            "LEAD_SOURCE_DESCRIPTION_TOO_LONG: Description cannot be longer than 500 characters"
        );
        assert!(LeadSourceDescription::parse(&"😀".repeat(251), Lang::Ru).is_err());
    }

    #[tokio::test]
    async fn saves_description_and_writes_it_to_audit() {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let id = LeadSourceId::generate();
        LeadSource::new(id, name("Партнёры"), description("Фитнес-клубы"))
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        let updated = by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .with(name("События"), description(" Соревнования "));
        updated.save(&ctx, &mut tx).await.unwrap();

        let stored = by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            (stored.name(), stored.description().as_str()),
            ("События", "Соревнования")
        );
        let data: serde_json::Value = sqlx::query_scalar(
            "SELECT data FROM audit_logs WHERE entity_type = 'lead_source' ORDER BY id DESC LIMIT 1",
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        assert_eq!(
            data,
            json!({ "name": "События", "description": "Соревнования" })
        );

        let error = LeadSource::new(LeadSourceId::generate(), name("События"), description(""))
            .save(&ctx, &mut tx)
            .await
            .unwrap_err();
        assert_eq!(error.code(), "LEAD_SOURCE_ALREADY_EXISTS");
    }
}
