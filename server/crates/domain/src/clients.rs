//! Клиенты организации — аналог `domain/clients` (`Clients`, `DbClients`, `DbActiveClient`, `DbArchivedClient`,
//! `ClientDocName`) и декораторов аудита `AuditClients`, `AuditActiveClient`, `AuditArchivedClient`.
//!
//! Состояние выражено в типах, как в Kotlin: [`ActiveClient`] редактируется, принимает документы и уходит в архив,
//! [`ArchivedClient`] только восстанавливается. Изменения документов и полей копятся в [`ActiveClient`] вместе
//! с записями аудита и пишутся одной командой [`ActiveClient::save`].

use std::collections::HashMap;

use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::{CustomFieldValue, values_for_creation, values_for_replacement};
use athletica_core::enums::Gender;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ClientDocId, ClientId, GroupId, LeadSourceId, UploadId};
use athletica_core::lang::Lang;
use athletica_core::time::LocalDate;
use athletica_core::values::{NonBlankName, kotlin_trim};
use i18n::clients::{
    CLIENT_ALREADY_EXISTS, CLIENT_DOC_NAME_REQUIRED, CLIENT_NOT_FOUND, client_doc_name_too_long,
};
use i18n::refdata::LEAD_SOURCE_NOT_FOUND;
use i18n::uploads::UPLOAD_NOT_FOUND;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::PgConnection;
use sqlx::types::Json;
use uuid::Uuid;

use crate::audit::{self, AuditAction};
use crate::{custom_fields, lead_sources, uploads};

/// Тип сущности кастомных полей клиента — `CLIENT_CUSTOM_FIELD_ENTITY_TYPE`.
pub const CLIENT_CUSTOM_FIELD_ENTITY_TYPE: &str = "CLIENT";

/// Название документа клиента: без пробелов по краям, непустое и не длиннее [`ClientDocName::MAX_LENGTH`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientDocName(String);

impl ClientDocName {
    /// Наибольшая длина названия в символах UTF-16 — размер колонки `client_docs.name`.
    pub const MAX_LENGTH: usize = 255;

    /// Название из [raw] без пробелов по краям: пустое — `DOC_NAME_REQUIRED`, длиннее [`Self::MAX_LENGTH`] —
    /// `DOC_NAME_TOO_LONG`; сообщения — на языке [lang].
    pub fn parse(raw: &str, lang: Lang) -> Result<Self, AppError> {
        let trimmed = kotlin_trim(raw);
        athletica_core::ensure!(
            !trimmed.is_empty(),
            "DOC_NAME_REQUIRED",
            CLIENT_DOC_NAME_REQUIRED.get(lang)
        );
        athletica_core::ensure!(
            trimmed.encode_utf16().count() <= Self::MAX_LENGTH,
            "DOC_NAME_TOO_LONG",
            client_doc_name_too_long(lang, Self::MAX_LENGTH)
        );
        Ok(Self(trimmed.to_owned()))
    }

    /// Значение названия.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Группа, в которой состоит клиент.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct ClientGroup {
    /// Идентификатор группы.
    pub id: GroupId,
    /// Название группы.
    pub name: String,
}

/// Документ, прикреплённый к клиенту.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientDoc {
    /// Идентификатор документа.
    pub id: ClientDocId,
    /// Загруженный файл документа.
    pub upload_id: UploadId,
    /// Название документа.
    pub name: ClientDocName,
    /// Момент прикрепления документа.
    pub created_at: Timestamp,
}

impl ClientDoc {
    /// Снимок документа для журнала аудита — `ClientDocAuditData`.
    fn audit_data(&self) -> Value {
        json!({ "uploadId": self.upload_id, "name": self.name.as_str() })
    }
}

/// Поля клиента, общие для обоих состояний.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientData {
    /// Идентификатор клиента.
    pub id: ClientId,
    /// Отображаемое имя.
    pub name: String,
    /// Момент создания записи.
    pub created_at: Timestamp,
    /// Аватарка; `None` — не задана.
    pub avatar_id: Option<UploadId>,
    /// День рождения; `None` — не указан.
    pub birthday: Option<Date>,
    /// Пол.
    pub gender: Gender,
    /// Группы, в которых клиент состоит сейчас.
    pub groups: Vec<ClientGroup>,
    /// Документы, новые — первыми.
    pub docs: Vec<ClientDoc>,
    /// Источник клиента; `None` — не указан.
    pub lead_source_id: Option<LeadSourceId>,
    /// Значения кастомных полей.
    pub custom_fields: Vec<CustomFieldValue>,
}

/// Изменяемые поля клиента из запроса создания или редактирования.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientFields {
    /// Имя.
    pub name: NonBlankName,
    /// Аватарка.
    pub avatar_id: Option<UploadId>,
    /// День рождения.
    pub birthday: Option<Date>,
    /// Пол.
    pub gender: Gender,
    /// Источник клиента.
    pub lead_source_id: Option<LeadSourceId>,
    /// Значения кастомных полей.
    pub custom_fields: Vec<CustomFieldValue>,
}

/// Клиент в одном из состояний.
#[derive(Debug, Clone, PartialEq)]
pub enum Client {
    /// Активный клиент.
    Active(ActiveClient),
    /// Клиент в архиве.
    Archived(ArchivedClient),
}

impl Client {
    /// Поля клиента.
    pub fn data(&self) -> &ClientData {
        match self {
            Self::Active(client) => &client.data,
            Self::Archived(client) => &client.data,
        }
    }
}

/// Запись аудита, которая пишется вместе с [`ActiveClient::save`].
#[derive(Debug, Clone, PartialEq)]
struct PendingAudit {
    /// Действие.
    action: AuditAction,
    /// Тип сущности.
    entity_type: &'static str,
    /// Сущность.
    entity_id: Uuid,
    /// Снимок.
    data: Value,
}

/// Активный клиент: правка полей, документы и перевод в архив.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveClient {
    /// Поля клиента.
    data: ClientData,
    /// Названия документов на момент загрузки: по ним [`ActiveClient::save`] пишет только добавленные,
    /// удалённые и переименованные документы.
    loaded_doc_names: HashMap<ClientDocId, ClientDocName>,
    /// Записи аудита изменений, ещё не сохранённых в БД.
    audit: Vec<PendingAudit>,
}

/// Клиент в архиве: доступно только восстановление.
#[derive(Debug, Clone, PartialEq)]
pub struct ArchivedClient {
    /// Поля клиента.
    data: ClientData,
}

impl ArchivedClient {
    /// Поля клиента.
    pub fn data(&self) -> &ClientData {
        &self.data
    }
}

impl ActiveClient {
    /// Создаёт активного клиента [id] организации [ctx] с полями [fields]: кастомные поля проверяются по текущим
    /// определениям. Занятый идентификатор — `CLIENT_ALREADY_EXISTS`, несуществующие аватарка или источник —
    /// `UPLOAD_NOT_FOUND`, `LEAD_SOURCE_NOT_FOUND`. Пишет создание в журнал аудита.
    pub async fn create(
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        id: ClientId,
        fields: ClientFields,
    ) -> Result<Self, AppError> {
        if let Some(avatar_id) = fields.avatar_id {
            athletica_core::ensure!(
                uploads::in_org(tx, ctx.org_id, avatar_id).await?,
                "UPLOAD_NOT_FOUND",
                UPLOAD_NOT_FOUND.get(ctx.lang)
            );
        }
        if let Some(lead_source_id) = fields.lead_source_id {
            athletica_core::ensure!(
                lead_sources::in_org(tx, ctx.org_id, lead_source_id).await?,
                "LEAD_SOURCE_NOT_FOUND",
                LEAD_SOURCE_NOT_FOUND.get(ctx.lang)
            );
        }
        let definitions = custom_fields::all(ctx, tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE).await?;
        let custom_fields = values_for_creation(&definitions, fields.custom_fields)?;
        let created_at: Option<jiff_sqlx::Timestamp> = sqlx::query_scalar(
            "INSERT INTO clients (id, org_id, name, avatar_id, birthday, gender, lead_source_id, custom_fields)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             RETURNING created_at",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(fields.name.as_str())
        .bind(fields.avatar_id)
        .bind(fields.birthday.map(|it| it.to_sqlx()))
        .bind(fields.gender)
        .bind(fields.lead_source_id)
        .bind(Json(&custom_fields))
        .fetch_optional(&mut *tx)
        .await
        .on_violation("clients_avatar_id_fkey", || {
            AppError::domain("UPLOAD_NOT_FOUND", UPLOAD_NOT_FOUND.get(ctx.lang))
        })
        .on_violation("clients_pkey", || {
            AppError::domain("CLIENT_ALREADY_EXISTS", CLIENT_ALREADY_EXISTS.get(ctx.lang))
        })
        .on_violation("clients_lead_source_id_fkey", || {
            AppError::domain("LEAD_SOURCE_NOT_FOUND", LEAD_SOURCE_NOT_FOUND.get(ctx.lang))
        })?;
        let created_at = athletica_core::ensure_some!(
            created_at,
            "CLIENT_ALREADY_EXISTS",
            CLIENT_ALREADY_EXISTS.get(ctx.lang)
        );
        let data = json!({ "id": id, "name": fields.name.as_str() });
        audit::log(ctx, tx, AuditAction::Create, "client", id, Some(data)).await?;
        Ok(Self {
            data: ClientData {
                id,
                name: fields.name.into(),
                created_at: created_at.to_jiff(),
                avatar_id: fields.avatar_id,
                birthday: fields.birthday,
                gender: fields.gender,
                groups: Vec::new(),
                docs: Vec::new(),
                lead_source_id: fields.lead_source_id,
                custom_fields,
            },
            loaded_doc_names: HashMap::new(),
            audit: Vec::new(),
        })
    }

    /// Поля клиента.
    pub fn data(&self) -> &ClientData {
        &self.data
    }

    /// Копия с полями [fields] без записи в БД: изменённые кастомные поля проверяются по текущим определениям
    /// организации [ctx], неизменённые остаются по прежним. Готовит запись аудита изменения.
    pub async fn with_new(
        self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        fields: ClientFields,
    ) -> Result<Self, AppError> {
        let definitions = custom_fields::all(ctx, tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE).await?;
        let custom_fields =
            values_for_replacement(&definitions, &self.data.custom_fields, fields.custom_fields)?;
        let snapshot = json!({
            "name": fields.name.as_str(),
            "avatarId": fields.avatar_id,
            "birthday": fields.birthday.map(LocalDate),
            "gender": fields.gender,
            "leadSourceId": fields.lead_source_id,
        });
        let id = self.data.id;
        Ok(self
            .with_audit(AuditAction::Update, "client", id.0, snapshot)
            .map_data(|data| ClientData {
                name: fields.name.into(),
                avatar_id: fields.avatar_id,
                birthday: fields.birthday,
                gender: fields.gender,
                lead_source_id: fields.lead_source_id,
                custom_fields,
                ..data
            }))
    }

    /// Копия с прикреплённым документом [doc] без записи в БД.
    pub fn attach_doc(self, doc: ClientDoc) -> Self {
        let snapshot = doc.audit_data();
        self.with_audit(AuditAction::Create, "client_doc", doc.id.0, snapshot)
            .map_data(|mut data| {
                data.docs.push(doc);
                data
            })
    }

    /// Копия без документа [doc_id] без записи в БД; документа нет — `DOC_NOT_FOUND`.
    pub fn delete_doc(self, ctx: &EmployeeCtx, doc_id: ClientDocId) -> Result<Self, AppError> {
        let doc = self.doc(ctx, doc_id)?;
        let snapshot = doc.audit_data();
        Ok(self
            .with_audit(AuditAction::Delete, "client_doc", doc_id.0, snapshot)
            .map_data(|mut data| {
                data.docs.retain(|it| it.id != doc_id);
                data
            }))
    }

    /// Копия, в которой документ [doc_id] называется [name], без записи в БД; документа нет — `DOC_NOT_FOUND`.
    /// То же название ничего не меняет и в журнал не пишется.
    pub fn rename_doc(
        self,
        ctx: &EmployeeCtx,
        doc_id: ClientDocId,
        name: ClientDocName,
    ) -> Result<Self, AppError> {
        let doc = self.doc(ctx, doc_id)?;
        if doc.name == name {
            return Ok(self);
        }
        let snapshot = ClientDoc {
            name: name.clone(),
            ..doc.clone()
        }
        .audit_data();
        Ok(self
            .with_audit(AuditAction::Update, "client_doc", doc_id.0, snapshot)
            .map_data(|mut data| {
                data.docs
                    .iter_mut()
                    .filter(|it| it.id == doc_id)
                    .for_each(|it| it.name = name.clone());
                data
            }))
    }

    /// Сохраняет поля и документы клиента в организации [ctx] и пишет накопленные записи аудита; записанные
    /// записи и сохранённые документы больше не считаются изменениями, так что повторный вызов их не повторяет.
    /// Клиент успел уйти в архив — `CLIENT_ARCHIVED`; несуществующие аватарка, источник или файл документа —
    /// `UPLOAD_NOT_FOUND`, `LEAD_SOURCE_NOT_FOUND`.
    pub async fn save(&mut self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        let data = &self.data;
        if let Some(avatar_id) = data.avatar_id {
            athletica_core::ensure!(
                uploads::in_org(tx, ctx.org_id, avatar_id).await?,
                "UPLOAD_NOT_FOUND",
                "Файл не найден"
            );
        }
        if let Some(lead_source_id) = data.lead_source_id {
            athletica_core::ensure!(
                lead_sources::in_org(tx, ctx.org_id, lead_source_id).await?,
                "LEAD_SOURCE_NOT_FOUND",
                "Источник не найден"
            );
        }
        let updated = sqlx::query(
            "UPDATE clients
             SET name = $1, avatar_id = $2, birthday = $3, gender = $4, lead_source_id = $5, custom_fields = $6
             WHERE id = $7 AND org_id = $8 AND state = 'ACTIVE'",
        )
        .bind(&data.name)
        .bind(data.avatar_id)
        .bind(data.birthday.map(|it| it.to_sqlx()))
        .bind(data.gender)
        .bind(data.lead_source_id)
        .bind(Json(&data.custom_fields))
        .bind(data.id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await
        .on_violation("clients_avatar_id_fkey", || {
            AppError::domain("UPLOAD_NOT_FOUND", "Файл не найден")
        })
        .on_violation("clients_lead_source_id_fkey", || {
            AppError::domain("LEAD_SOURCE_NOT_FOUND", "Источник не найден")
        })?
        .rows_affected();
        athletica_core::ensure!(updated == 1, client_archived());

        for doc_id in self.loaded_doc_names.keys() {
            if !data.docs.iter().any(|it| it.id == *doc_id) {
                sqlx::query("DELETE FROM client_docs WHERE id = $1 AND client_id = $2")
                    .bind(doc_id)
                    .bind(data.id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        for doc in &data.docs {
            match self.loaded_doc_names.get(&doc.id) {
                Some(loaded) if *loaded != doc.name => {
                    sqlx::query(
                        "UPDATE client_docs SET name = $1 WHERE id = $2 AND client_id = $3",
                    )
                    .bind(doc.name.as_str())
                    .bind(doc.id)
                    .bind(data.id)
                    .execute(&mut *tx)
                    .await?;
                }
                Some(_) => {}
                None => {
                    athletica_core::ensure!(
                        uploads::in_org(tx, ctx.org_id, doc.upload_id).await?,
                        "UPLOAD_NOT_FOUND",
                        "Файл не найден"
                    );
                    sqlx::query(
                        "INSERT INTO client_docs (id, client_id, org_id, upload_id, name, created_at)
                         VALUES ($1, $2, $3, $4, $5, $6)",
                    )
                    .bind(doc.id)
                    .bind(data.id)
                    .bind(ctx.org_id)
                    .bind(doc.upload_id)
                    .bind(doc.name.as_str())
                    .bind(doc.created_at.to_sqlx())
                    .execute(&mut *tx)
                    .await
                    .on_violation("client_docs_upload_id_fkey", || {
                        AppError::domain("UPLOAD_NOT_FOUND", "Файл не найден")
                    })?;
                }
            }
        }
        for entry in std::mem::take(&mut self.audit) {
            audit::log(
                ctx,
                tx,
                entry.action,
                entry.entity_type,
                entry.entity_id,
                Some(entry.data),
            )
            .await?;
        }
        self.loaded_doc_names = data
            .docs
            .iter()
            .map(|it| (it.id, it.name.clone()))
            .collect();
        Ok(())
    }

    /// Переводит клиента в архив организации [ctx] и пишет это в журнал; клиент уже в архиве —
    /// `CLIENT_ALREADY_ARCHIVED`.
    pub async fn archive(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        let updated = sqlx::query(
            "UPDATE clients SET state = 'ARCHIVED' WHERE id = $1 AND org_id = $2 AND state = 'ACTIVE'",
        )
        .bind(self.data.id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        athletica_core::ensure!(updated == 1, client_already_archived());
        let data = json!({ "state": "ARCHIVED" });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "client",
            self.data.id,
            Some(data),
        )
        .await
    }

    /// Блокирует строку клиента до конца транзакции; клиент уже в архиве — `CLIENT_ARCHIVED`.
    pub async fn lock_for_write(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
    ) -> Result<(), AppError> {
        let active: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM clients WHERE id = $1 AND org_id = $2 AND state = 'ACTIVE' FOR UPDATE",
        )
        .bind(self.data.id)
        .bind(ctx.org_id)
        .fetch_optional(tx)
        .await?;
        athletica_core::ensure!(active.is_some(), client_archived());
        Ok(())
    }

    /// Документ [doc_id] клиента; нет — `DOC_NOT_FOUND`.
    fn doc(&self, ctx: &EmployeeCtx, doc_id: ClientDocId) -> Result<&ClientDoc, AppError> {
        Ok(athletica_core::ensure_some!(
            self.data.docs.iter().find(|it| it.id == doc_id),
            "DOC_NOT_FOUND",
            UPLOAD_NOT_FOUND.get(ctx.lang)
        ))
    }

    /// Копия с ещё одной записью аудита.
    fn with_audit(
        mut self,
        action: AuditAction,
        entity_type: &'static str,
        entity_id: Uuid,
        data: Value,
    ) -> Self {
        self.audit.push(PendingAudit {
            action,
            entity_type,
            entity_id,
            data,
        });
        self
    }

    /// Копия с полями, изменёнными [change].
    fn map_data(self, change: impl FnOnce(ClientData) -> ClientData) -> Self {
        Self {
            data: change(self.data),
            ..self
        }
    }
}

impl ArchivedClient {
    /// Восстанавливает клиента из архива организации [ctx] и пишет это в журнал; клиент уже активен —
    /// `CLIENT_NOT_ARCHIVED`.
    pub async fn restore(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        let updated = sqlx::query(
            "UPDATE clients SET state = 'ACTIVE' WHERE id = $1 AND org_id = $2 AND state = 'ARCHIVED'",
        )
        .bind(self.data.id)
        .bind(ctx.org_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        athletica_core::ensure!(updated == 1, client_not_archived());
        let data = json!({ "state": "ACTIVE" });
        audit::log(
            ctx,
            tx,
            AuditAction::Update,
            "client",
            self.data.id,
            Some(data),
        )
        .await
    }
}

/// Строка клиента без групп и документов.
#[derive(sqlx::FromRow)]
struct ClientRow {
    /// Идентификатор.
    id: ClientId,
    /// Имя.
    name: String,
    /// Момент создания.
    created_at: jiff_sqlx::Timestamp,
    /// Аватарка.
    avatar_id: Option<UploadId>,
    /// День рождения.
    birthday: Option<jiff_sqlx::Date>,
    /// Пол.
    gender: Gender,
    /// Источник.
    lead_source_id: Option<LeadSourceId>,
    /// Кастомные поля.
    custom_fields: Json<Vec<CustomFieldValue>>,
    /// В архиве.
    archived: bool,
}

/// Клиент [id] организации [ctx] с текущими группами и документами (новые — первыми); нет — `CLIENT_NOT_FOUND`.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ClientId,
) -> Result<Client, AppError> {
    let row: Option<ClientRow> = sqlx::query_as(
        "SELECT id, name, created_at, avatar_id, birthday, gender, lead_source_id, custom_fields,
                state = 'ARCHIVED' AS archived
         FROM clients
         WHERE id = $1 AND org_id = $2",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(&mut *tx)
    .await?;
    let row = athletica_core::ensure_some!(row, "CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(ctx.lang));
    let groups: Vec<ClientGroup> = sqlx::query_as(
        "SELECT g.id, g.name
         FROM enrollments e
         JOIN groups g ON g.id = e.group_id
         WHERE e.client_id = $1 AND e.left_at IS NULL",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let docs: Vec<(ClientDocId, UploadId, String, jiff_sqlx::Timestamp)> = sqlx::query_as(
        "SELECT id, upload_id, name, created_at
         FROM client_docs
         WHERE client_id = $1
         ORDER BY created_at DESC",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let docs: Vec<ClientDoc> = docs
        .into_iter()
        .map(|(id, upload_id, name, created_at)| ClientDoc {
            id,
            upload_id,
            name: ClientDocName(name),
            created_at: created_at.to_jiff(),
        })
        .collect();
    let data = ClientData {
        id: row.id,
        name: row.name,
        created_at: row.created_at.to_jiff(),
        avatar_id: row.avatar_id,
        birthday: row.birthday.map(|it| it.to_jiff()),
        gender: row.gender,
        groups,
        docs,
        lead_source_id: row.lead_source_id,
        custom_fields: row.custom_fields.0,
    };
    Ok(if row.archived {
        Client::Archived(ArchivedClient { data })
    } else {
        Client::Active(ActiveClient {
            loaded_doc_names: data
                .docs
                .iter()
                .map(|it| (it.id, it.name.clone()))
                .collect(),
            data,
            audit: Vec::new(),
        })
    })
}

/// Активный клиент [id] организации [ctx]; в архиве — `CLIENT_ARCHIVED`, нет — `CLIENT_NOT_FOUND`.
pub async fn active_by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ClientId,
) -> Result<ActiveClient, AppError> {
    match by_id(ctx, tx, id).await? {
        Client::Active(client) => Ok(client),
        Client::Archived(_) => Err(client_archived()),
    }
}

/// Переводит клиента [id] организации [ctx] в архив; уже в архиве — `CLIENT_ALREADY_ARCHIVED`.
pub async fn archive(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ClientId,
) -> Result<(), AppError> {
    match by_id(ctx, tx, id).await? {
        Client::Active(client) => client.archive(ctx, tx).await,
        Client::Archived(_) => Err(client_already_archived()),
    }
}

/// Восстанавливает клиента [id] организации [ctx] из архива; не в архиве — `CLIENT_NOT_ARCHIVED`.
pub async fn restore(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ClientId,
) -> Result<(), AppError> {
    match by_id(ctx, tx, id).await? {
        Client::Archived(client) => client.restore(ctx, tx).await,
        Client::Active(_) => Err(client_not_archived()),
    }
}

/// `CLIENT_ARCHIVED` — в Kotlin без перевода.
fn client_archived() -> AppError {
    AppError::domain(
        "CLIENT_ARCHIVED",
        "Клиент в архиве и недоступен для изменения",
    )
}

/// `CLIENT_ALREADY_ARCHIVED` — в Kotlin без перевода.
fn client_already_archived() -> AppError {
    AppError::domain("CLIENT_ALREADY_ARCHIVED", "Клиент уже в архиве")
}

/// `CLIENT_NOT_ARCHIVED` — в Kotlin без перевода.
fn client_not_archived() -> AppError {
    AppError::domain("CLIENT_NOT_ARCHIVED", "Клиент не в архиве")
}

#[cfg(test)]
mod tests {
    use athletica_core::enums::ContactType;
    use athletica_core::ids::{ClientContactId, ClientNoteId};
    use athletica_core::testing::TestDb;
    use athletica_core::values::ClientNoteText;
    use jiff::civil::date;

    use super::*;
    use crate::client_contacts::{self, ClientContact};
    use crate::{client_notes, enrollments, medical_certificates};

    /// Момент действий в сценариях.
    fn moment() -> Timestamp {
        "2026-11-20T10:00:00Z".parse().unwrap()
    }

    fn name(value: &str) -> NonBlankName {
        NonBlankName::try_from(value.to_owned()).unwrap()
    }

    fn fields(value: &str) -> ClientFields {
        ClientFields {
            name: name(value),
            avatar_id: None,
            birthday: Some(date(2015, 4, 1)),
            gender: Gender::Female,
            lead_source_id: None,
            custom_fields: Vec::new(),
        }
    }

    /// База теста, контекст сотрудника (сотрудник есть в базе) и активный клиент «Анна».
    async fn given() -> (TestDb, EmployeeCtx, ClientId) {
        let db = TestDb::new().await.unwrap();
        let ctx = db.ctx().await.unwrap();
        db.insert_employee(&ctx).await.unwrap();
        let id = ClientId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        ActiveClient::create(&ctx, &mut tx, id, fields("Анна"))
            .await
            .unwrap();
        tx.commit().await.unwrap();
        (db, ctx, id)
    }

    async fn upload(db: &TestDb, ctx: &EmployeeCtx) -> UploadId {
        let id = UploadId::generate();
        sqlx::query(
            "INSERT INTO uploads (id, org_id, uploaded_by, object_key, original_name, content_type, size_bytes)
             VALUES ($1, $2, $3, 'k', 'a.jpg', 'image/jpeg', 1)",
        )
        .bind(id)
        .bind(ctx.org_id)
        .bind(ctx.user_id)
        .execute(&db.pool)
        .await
        .unwrap();
        id
    }

    /// Журнал действий организации: тип действия, тип сущности и снимок, по порядку записи.
    async fn audit_log(db: &TestDb, ctx: &EmployeeCtx) -> Vec<(String, String, Value)> {
        sqlx::query_as(
            "SELECT action_type, entity_type, data FROM audit_logs WHERE org_id = $1 ORDER BY id",
        )
        .bind(ctx.org_id)
        .fetch_all(&db.pool)
        .await
        .unwrap()
        .into_iter()
        .map(|(action, entity, Json(data))| (action, entity, data))
        .collect()
    }

    async fn load(db: &TestDb, ctx: &EmployeeCtx, id: ClientId) -> Client {
        by_id(ctx, &mut db.pool.acquire().await.unwrap(), id)
            .await
            .unwrap()
    }

    fn code<T: std::fmt::Debug>(result: Result<T, AppError>) -> String {
        result.unwrap_err().code().to_owned()
    }

    #[tokio::test]
    async fn create_edit_and_audit_like_kotlin() {
        let (db, ctx, id) = given().await;
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            code(ActiveClient::create(&ctx, &mut tx, id, fields("Дубль")).await),
            "CLIENT_ALREADY_EXISTS"
        );
        drop(tx);
        let mut tx = db.pool.begin().await.unwrap();
        let ghost = ClientFields {
            avatar_id: Some(UploadId::generate()),
            ..fields("Без файла")
        };
        let missing = ActiveClient::create(&ctx, &mut tx, ClientId::generate(), ghost).await;
        assert_eq!(code(missing), "UPLOAD_NOT_FOUND");
        drop(tx);

        let mut tx = db.pool.begin().await.unwrap();
        let mut edited = active_by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new(
                &ctx,
                &mut tx,
                ClientFields {
                    gender: Gender::Male,
                    birthday: None,
                    ..fields("Анна Ли")
                },
            )
            .await
            .unwrap();
        edited.save(&ctx, &mut tx).await.unwrap();
        tx.commit().await.unwrap();

        let data = load(&db, &ctx, id).await.data().clone();
        assert_eq!(
            (data.name.as_str(), data.gender, data.birthday),
            ("Анна Ли", Gender::Male, None)
        );
        assert_eq!(
            audit_log(&db, &ctx).await,
            [
                (
                    "create".into(),
                    "client".into(),
                    json!({"id": id, "name": "Анна"})
                ),
                (
                    "update".into(),
                    "client".into(),
                    json!({"name": "Анна Ли", "avatarId": null, "birthday": null, "gender": "MALE", "leadSourceId": null})
                ),
            ]
        );
    }

    #[tokio::test]
    async fn docs_attach_rename_and_delete() {
        let (db, ctx, id) = given().await;
        let file = upload(&db, &ctx).await;
        let doc_id = ClientDocId::generate();
        let doc = ClientDoc {
            id: doc_id,
            upload_id: file,
            name: ClientDocName::parse(" Договор ", ctx.lang).unwrap(),
            created_at: moment(),
        };
        let mut tx = db.pool.begin().await.unwrap();
        active_by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .attach_doc(doc)
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let docs = load(&db, &ctx, id).await.data().docs.clone();
        assert_eq!(
            docs.iter()
                .map(|it| (it.id, it.name.as_str()))
                .collect::<Vec<_>>(),
            [(doc_id, "Договор")]
        );

        let mut tx = db.pool.begin().await.unwrap();
        let client = active_by_id(&ctx, &mut tx, id).await.unwrap();
        let mut renamed = client
            .rename_doc(
                &ctx,
                doc_id,
                ClientDocName::parse("Анкета", ctx.lang).unwrap(),
            )
            .unwrap();
        renamed.save(&ctx, &mut tx).await.unwrap();
        let reloaded = active_by_id(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            code(reloaded.clone().delete_doc(&ctx, ClientDocId::generate())),
            "DOC_NOT_FOUND"
        );
        reloaded
            .delete_doc(&ctx, doc_id)
            .unwrap()
            .save(&ctx, &mut tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(load(&db, &ctx, id).await.data().docs.is_empty());

        let entries: Vec<(String, String)> = audit_log(&db, &ctx)
            .await
            .into_iter()
            .skip(1)
            .map(|it| (it.0, it.1))
            .collect();
        assert_eq!(
            entries,
            [
                ("create".into(), "client_doc".into()),
                ("update".into(), "client_doc".into()),
                ("delete".into(), "client_doc".into()),
            ]
        );
        assert_eq!(
            code(ClientDocName::parse("  ", ctx.lang)),
            "DOC_NAME_REQUIRED"
        );
    }

    #[tokio::test]
    async fn second_save_repeats_neither_audit_nor_docs() {
        let (db, ctx, id) = given().await;
        let file = upload(&db, &ctx).await;
        let doc = ClientDoc {
            id: ClientDocId::generate(),
            upload_id: file,
            name: ClientDocName::parse("Договор", ctx.lang).unwrap(),
            created_at: moment(),
        };
        let mut tx = db.pool.begin().await.unwrap();
        let mut client = active_by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .attach_doc(doc)
            .with_new(&ctx, &mut tx, fields("Анна Ли"))
            .await
            .unwrap();
        client.save(&ctx, &mut tx).await.unwrap();
        client.save(&ctx, &mut tx).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(load(&db, &ctx, id).await.data().docs.len(), 1);
        let entries: Vec<(String, String)> = audit_log(&db, &ctx)
            .await
            .into_iter()
            .skip(1)
            .map(|it| (it.0, it.1))
            .collect();
        assert_eq!(
            entries,
            [
                ("create".into(), "client_doc".into()),
                ("update".into(), "client".into()),
            ]
        );
    }

    #[tokio::test]
    async fn archive_and_restore() {
        let (db, ctx, id) = given().await;
        let mut tx = db.pool.begin().await.unwrap();
        archive(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            code(archive(&ctx, &mut tx, id).await),
            "CLIENT_ALREADY_ARCHIVED"
        );
        assert_eq!(
            code(active_by_id(&ctx, &mut tx, id).await),
            "CLIENT_ARCHIVED"
        );
        assert!(matches!(
            by_id(&ctx, &mut tx, id).await.unwrap(),
            Client::Archived(_)
        ));
        restore(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            code(restore(&ctx, &mut tx, id).await),
            "CLIENT_NOT_ARCHIVED"
        );
        assert_eq!(
            code(by_id(&ctx, &mut tx, ClientId::generate()).await),
            "CLIENT_NOT_FOUND"
        );
        tx.commit().await.unwrap();
        assert!(matches!(load(&db, &ctx, id).await, Client::Active(_)));
    }

    #[tokio::test]
    async fn contacts_are_replaced_normalized_and_archived_client_is_locked() {
        let (db, ctx, id) = given().await;
        let contact = |kind, value: &str, primary| ClientContact {
            id: ClientContactId::generate(),
            kind,
            value: value.into(),
            label: None,
            is_primary: primary,
        };
        let mut tx = db.pool.begin().await.unwrap();
        let client = active_by_id(&ctx, &mut tx, id).await.unwrap();
        let contacts = vec![
            contact(ContactType::Phone, "+7 900 000-00-01", false),
            contact(ContactType::Phone, "+7 900 000-00-02", true),
        ];
        client_contacts::replace(&ctx, &mut tx, &client, contacts, moment())
            .await
            .unwrap();
        let stored = client_contacts::by_client(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            stored
                .iter()
                .map(|it| (it.value.as_str(), it.is_primary))
                .collect::<Vec<_>>(),
            [("+7 900 000-00-02", true), ("+7 900 000-00-01", false)]
        );
        archive(&ctx, &mut tx, id).await.unwrap();
        assert_eq!(
            code(client_contacts::replace(&ctx, &mut tx, &client, Vec::new(), moment()).await),
            "CLIENT_ARCHIVED"
        );
    }

    #[tokio::test]
    async fn notes_are_changed_only_by_author() {
        let (db, ctx, id) = given().await;
        let text = |value: &str| ClientNoteText::try_from(value.to_owned()).unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        client_notes::add(&ctx, &mut tx, id, &text("первая"), moment())
            .await
            .unwrap();
        assert_eq!(
            code(
                client_notes::add(&ctx, &mut tx, ClientId::generate(), &text("x"), moment()).await
            ),
            "CLIENT_NOT_FOUND"
        );
        drop(tx);
        let mut tx = db.pool.begin().await.unwrap();
        client_notes::add(&ctx, &mut tx, id, &text("первая"), moment())
            .await
            .unwrap();
        let note_id: ClientNoteId =
            sqlx::query_scalar("SELECT id FROM client_notes WHERE client_id = $1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        let other = EmployeeCtx {
            employee: athletica_core::auth::EmployeeActor {
                id: athletica_core::ids::EmployeeId::generate(),
                ..ctx.employee.clone()
            },
            ..ctx.clone()
        };
        let note = client_notes::by_id(&ctx, &mut tx, note_id).await.unwrap();
        assert_eq!(
            code(note.clone().with_text(&other, text("чужая"), moment())),
            "PERMISSION_DENIED"
        );
        assert_eq!(
            code(note.delete(&other, &mut tx, moment()).await),
            "PERMISSION_DENIED"
        );
        let edited = note.with_text(&ctx, text("правка"), moment()).unwrap();
        edited.save(&ctx, &mut tx).await.unwrap();
        let stored: (String, Option<jiff_sqlx::Timestamp>) =
            sqlx::query_as("SELECT text, updated_at FROM client_notes WHERE id = $1")
                .bind(note_id)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        assert_eq!(
            (stored.0.as_str(), stored.1.map(|it| it.to_jiff())),
            ("правка", Some(moment()))
        );
        edited.delete(&ctx, &mut tx, moment()).await.unwrap();
        assert_eq!(
            code(client_notes::by_id(&ctx, &mut tx, note_id).await),
            "CLIENT_NOTE_NOT_FOUND"
        );
    }

    #[tokio::test]
    async fn enrollments_add_remove_and_unknown_group() {
        let (db, ctx, id) = given().await;
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Основной')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let group = GroupId::generate();
        sqlx::query(
            "INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Самбо')",
        )
        .bind(group)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .execute(&db.pool)
        .await
        .unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            code(enrollments::add(&ctx, &mut tx, GroupId::generate(), &[id], moment()).await),
            "GROUP_NOT_FOUND"
        );
        drop(tx);
        let mut tx = db.pool.begin().await.unwrap();
        enrollments::add_to_groups(&ctx, &mut tx, id, &[group], moment())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let groups = load(&db, &ctx, id).await.data().groups.clone();
        assert_eq!(
            groups.iter().map(|it| it.name.as_str()).collect::<Vec<_>>(),
            ["Самбо"]
        );
        let mut tx = db.pool.begin().await.unwrap();
        enrollments::remove(&ctx, &mut tx, group, &[id], moment())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(load(&db, &ctx, id).await.data().groups.is_empty());
        let enrollment: Vec<(String, Value)> = audit_log(&db, &ctx)
            .await
            .into_iter()
            .filter(|it| it.1 == "enrollment")
            .map(|it| (it.0, it.2))
            .collect();
        let snapshot = json!({"groupId": group, "clientIds": [id]});
        assert_eq!(
            enrollment,
            [
                ("create".into(), snapshot.clone()),
                ("delete".into(), snapshot)
            ]
        );
    }

    #[tokio::test]
    async fn foreign_org_upload_and_lead_source_are_not_found() {
        let (db, ctx, id) = given().await;
        enable_certificates(&db, &ctx, true).await;
        let foreign_ctx = db.ctx().await.unwrap();
        let foreign_file = upload(&db, &foreign_ctx).await;
        let foreign_source = LeadSourceId::generate();
        sqlx::query("INSERT INTO lead_sources (id, org_id, name) VALUES ($1, $2, 'Чужой')")
            .bind(foreign_source)
            .bind(foreign_ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let with_avatar = ClientFields {
            avatar_id: Some(foreign_file),
            ..fields("Аватар")
        };
        let with_source = ClientFields {
            lead_source_id: Some(foreign_source),
            ..fields("Источник")
        };
        let doc = ClientDoc {
            id: ClientDocId::generate(),
            upload_id: foreign_file,
            name: ClientDocName::parse("Договор", ctx.lang).unwrap(),
            created_at: moment(),
        };
        let mut tx = db.pool.begin().await.unwrap();
        let new = ClientId::generate();
        assert_eq!(
            code(ActiveClient::create(&ctx, &mut tx, new, with_avatar.clone()).await),
            "UPLOAD_NOT_FOUND"
        );
        assert_eq!(
            code(ActiveClient::create(&ctx, &mut tx, new, with_source.clone()).await),
            "LEAD_SOURCE_NOT_FOUND"
        );
        for (changed, expected) in [
            (with_avatar, "UPLOAD_NOT_FOUND"),
            (with_source, "LEAD_SOURCE_NOT_FOUND"),
        ] {
            let mut client = active_by_id(&ctx, &mut tx, id)
                .await
                .unwrap()
                .with_new(&ctx, &mut tx, changed)
                .await
                .unwrap();
            assert_eq!(code(client.save(&ctx, &mut tx).await), expected);
        }
        let mut client = active_by_id(&ctx, &mut tx, id)
            .await
            .unwrap()
            .attach_doc(doc);
        assert_eq!(code(client.save(&ctx, &mut tx).await), "UPLOAD_NOT_FOUND");
        assert_eq!(
            code(
                medical_certificates::set(
                    &ctx,
                    &mut tx,
                    id,
                    date(2027, 3, 1),
                    Some(foreign_file),
                    moment()
                )
                .await
            ),
            "UPLOAD_NOT_FOUND"
        );
        tx.commit().await.unwrap();
        let rows: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM clients WHERE org_id = $1),
                    (SELECT COUNT(*) FROM clients WHERE avatar_id IS NOT NULL OR lead_source_id IS NOT NULL),
                    (SELECT COUNT(*) FROM client_docs)",
        )
        .bind(ctx.org_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(rows, (1, 0, 0));
    }

    #[tokio::test]
    async fn foreign_org_client_is_not_found_for_notes_and_enrollments() {
        let (db, ctx, own) = given().await;
        let foreign_ctx = db.ctx().await.unwrap();
        let foreign = ClientId::generate();
        let mut tx = db.pool.begin().await.unwrap();
        ActiveClient::create(&foreign_ctx, &mut tx, foreign, fields("Чужой"))
            .await
            .unwrap();
        tx.commit().await.unwrap();
        sqlx::query("INSERT INTO branches (id, org_id, name) VALUES ($1, $2, 'Основной')")
            .bind(ctx.branch_id)
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let group = GroupId::generate();
        sqlx::query(
            "INSERT INTO groups (id, org_id, branch_id, name) VALUES ($1, $2, $3, 'Самбо')",
        )
        .bind(group)
        .bind(ctx.org_id)
        .bind(ctx.branch_id)
        .execute(&db.pool)
        .await
        .unwrap();
        let text = ClientNoteText::try_from("чужая".to_owned()).unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            code(client_notes::add(&ctx, &mut tx, foreign, &text, moment()).await),
            "CLIENT_NOT_FOUND"
        );
        assert_eq!(
            code(enrollments::add(&ctx, &mut tx, group, &[own, foreign], moment()).await),
            "CLIENT_NOT_FOUND"
        );
        assert_eq!(
            code(enrollments::add_to_groups(&ctx, &mut tx, foreign, &[group], moment()).await),
            "CLIENT_NOT_FOUND"
        );
        drop(tx);
        let rows: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM client_notes), (SELECT COUNT(*) FROM enrollments)",
        )
        .fetch_one(&db.pool)
        .await
        .unwrap();
        assert_eq!(rows, (0, 0));
    }

    /// Хранимая справка клиента: срок, документ и файл на проверке.
    async fn certificate(
        db: &TestDb,
        id: ClientId,
    ) -> Option<(Option<Date>, Option<ClientDocId>, Option<UploadId>)> {
        let row: Option<(Option<jiff_sqlx::Date>, Option<ClientDocId>, Option<UploadId>)> = sqlx::query_as(
            "SELECT valid_until, doc_id, pending_upload_id FROM client_medical_certificates WHERE client_id = $1",
        )
        .bind(id)
        .fetch_optional(&db.pool)
        .await
        .unwrap();
        row.map(|(until, doc, pending)| (until.map(|it| it.to_jiff()), doc, pending))
    }

    async fn docs(db: &TestDb, ctx: &EmployeeCtx, id: ClientId) -> Vec<(UploadId, String)> {
        load(db, ctx, id)
            .await
            .data()
            .docs
            .iter()
            .map(|it| (it.upload_id, it.name.as_str().to_owned()))
            .collect()
    }

    async fn enable_certificates(db: &TestDb, ctx: &EmployeeCtx, enabled: bool) {
        sqlx::query("INSERT INTO medical_certificate_settings (org_id, enabled) VALUES ($1, $2)")
            .bind(ctx.org_id)
            .bind(enabled)
            .execute(&db.pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn certificate_set_replaces_doc_and_clear_removes_it() {
        let (db, ctx, id) = given().await;
        enable_certificates(&db, &ctx, true).await;
        let (a, b) = (upload(&db, &ctx).await, upload(&db, &ctx).await);
        let set = |until, file| {
            let (db, ctx) = (&db, &ctx);
            async move {
                let mut tx = db.pool.begin().await.unwrap();
                medical_certificates::set(ctx, &mut tx, id, until, file, moment())
                    .await
                    .unwrap();
                tx.commit().await.unwrap();
            }
        };
        set(date(2027, 9, 1), None).await;
        assert_eq!(
            certificate(&db, id).await,
            Some((Some(date(2027, 9, 1)), None, None))
        );
        assert!(docs(&db, &ctx, id).await.is_empty());
        set(date(2027, 3, 1), Some(a)).await;
        set(date(2027, 4, 1), None).await;
        assert_eq!(
            docs(&db, &ctx, id).await,
            [(a, "Медицинская справка".to_owned())]
        );
        set(date(2028, 3, 1), Some(b)).await;
        assert_eq!(
            docs(&db, &ctx, id).await,
            [(b, "Медицинская справка".to_owned())]
        );
        assert_eq!(
            certificate(&db, id).await.unwrap().0,
            Some(date(2028, 3, 1))
        );

        let mut tx = db.pool.begin().await.unwrap();
        medical_certificates::clear(&ctx, &mut tx, id)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(certificate(&db, id).await, Some((None, None, None)));
        assert!(docs(&db, &ctx, id).await.is_empty());
        let last = audit_log(&db, &ctx).await.pop().unwrap();
        assert_eq!(
            last,
            (
                "update".into(),
                "medical_certificate".into(),
                json!({"validUntil": null, "docId": null, "pendingUploadId": null})
            )
        );
    }

    #[tokio::test]
    async fn certificate_actions_need_enabled_setting_and_pending_file() {
        let (db, ctx, id) = given().await;
        enable_certificates(&db, &ctx, false).await;
        let mut tx = db.pool.begin().await.unwrap();
        let disabled =
            medical_certificates::set(&ctx, &mut tx, id, date(2027, 3, 1), None, moment()).await;
        assert_eq!(code(disabled), "MEDICAL_CERTIFICATES_DISABLED");
        drop(tx);
        sqlx::query("UPDATE medical_certificate_settings SET enabled = true WHERE org_id = $1")
            .bind(ctx.org_id)
            .execute(&db.pool)
            .await
            .unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        let confirm =
            medical_certificates::confirm(&ctx, &mut tx, id, date(2027, 1, 1), moment()).await;
        assert_eq!(code(confirm), "NO_PENDING_MEDICAL_CERTIFICATE");
        drop(tx);
        let mut tx = db.pool.begin().await.unwrap();
        assert_eq!(
            code(medical_certificates::reject(&ctx, &mut tx, id, moment()).await),
            "NO_PENDING_MEDICAL_CERTIFICATE"
        );
    }

    /// Справка до 10.12.2026 с документом [a] и файл [b] на проверке с открытой задачей.
    async fn pending(db: &TestDb, ctx: &EmployeeCtx, id: ClientId) -> (UploadId, UploadId) {
        enable_certificates(db, ctx, true).await;
        let (a, b) = (upload(db, ctx).await, upload(db, ctx).await);
        let mut tx = db.pool.begin().await.unwrap();
        medical_certificates::set(ctx, &mut tx, id, date(2026, 12, 10), Some(a), moment())
            .await
            .unwrap();
        sqlx::query(
            "WITH t AS (INSERT INTO tasks (org_id, title, status) VALUES ($1, 'Справка', 'PENDING') RETURNING id)
             UPDATE client_medical_certificates SET pending_upload_id = $2, pending_task_id = (SELECT id FROM t)
             WHERE client_id = $3",
        )
        .bind(ctx.org_id)
        .bind(b)
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        (a, b)
    }

    async fn task_statuses(db: &TestDb) -> Vec<String> {
        sqlx::query_scalar("SELECT status FROM tasks")
            .fetch_all(&db.pool)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn confirm_replaces_certificate_and_completes_task() {
        let (db, ctx, id) = given().await;
        let (_, b) = pending(&db, &ctx, id).await;
        let mut tx = db.pool.begin().await.unwrap();
        medical_certificates::confirm(&ctx, &mut tx, id, date(2027, 12, 10), moment())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let (until, doc, pending) = certificate(&db, id).await.unwrap();
        assert_eq!((until, pending), (Some(date(2027, 12, 10)), None));
        assert!(doc.is_some());
        assert_eq!(
            docs(&db, &ctx, id).await,
            [(b, "Медицинская справка".to_owned())]
        );
        assert_eq!(task_statuses(&db).await, ["COMPLETED"]);
    }

    #[tokio::test]
    async fn reject_drops_pending_file_and_keeps_certificate() {
        let (db, ctx, id) = given().await;
        let (a, _) = pending(&db, &ctx, id).await;
        let mut tx = db.pool.begin().await.unwrap();
        medical_certificates::reject(&ctx, &mut tx, id, moment())
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let (until, _, pending) = certificate(&db, id).await.unwrap();
        assert_eq!((until, pending), (Some(date(2026, 12, 10)), None));
        assert_eq!(
            docs(&db, &ctx, id).await,
            [(a, "Медицинская справка".to_owned())]
        );
        assert_eq!(task_statuses(&db).await, ["COMPLETED"]);
    }

    #[tokio::test]
    async fn editing_archiving_and_restoring_keep_stored_balance() {
        let p = crate::testing::FinanceFixture::new().await.unwrap();
        let (ctx, id) = (&p.f.ctx, p.client);
        p.sale(athletica_core::money::Money::new(450_000, ctx.currency))
            .await
            .unwrap();
        let balance = async || -> rust_decimal::Decimal {
            sqlx::query_scalar("SELECT balance FROM clients WHERE id = $1")
                .bind(id)
                .fetch_one(&p.f.db.pool)
                .await
                .unwrap()
        };
        assert_eq!(balance().await, rust_decimal::Decimal::new(-450_000, 2));
        let mut tx = p.f.db.pool.begin().await.unwrap();
        let mut client = active_by_id(ctx, &mut tx, id)
            .await
            .unwrap()
            .with_new(ctx, &mut tx, fields("Анна Ли"))
            .await
            .unwrap();
        client.save(ctx, &mut tx).await.unwrap();
        archive(ctx, &mut tx, id).await.unwrap();
        restore(ctx, &mut tx, id).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(balance().await, rust_decimal::Decimal::new(-450_000, 2));
    }
}
