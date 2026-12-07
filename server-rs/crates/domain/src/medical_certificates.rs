//! Медицинские справки клиентов — аналог `domain/medicalcertificates` (`MedicalCertificate`,
//! `DbMedicalCertificates`) и действий сотрудника из `usecases/medicalcertificates/MedicalCertificateActions`.
//!
//! Справка одна текущая, без истории. Документ справки — документ клиента в «Документах» (ссылка `doc_id`),
//! справка на проверке — только файл `pending_upload_id`, загруженный клиентом из кабинета (раздел кабинета).
//! Каждое действие меняет справку и клиента в одной транзакции и пишет журнал действий.
//! Настройка «Медицинские справки» — [`crate::org::medical_certificates_enabled`].

use athletica_core::auth::{Actor, CONNECTED_ACCESS_IDS, ClientProfileCtx, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientAppAccessId, ClientDocId, ClientId, OrgId, TaskId, UploadId};
use athletica_core::time::LocalDate;
use athletica_core::values::NonBlankName;
use i18n::clientapp::{MEDICAL_CERTIFICATE_TASK_DESCRIPTION, MEDICAL_CERTIFICATE_TASK_TITLE};
use i18n::clients::{
    MEDICAL_CERTIFICATE_DOC_NAME, MEDICAL_CERTIFICATES_DISABLED, NO_PENDING_MEDICAL_CERTIFICATE,
};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff_sqlx::ToSqlx;
use serde_json::json;
use sqlx::PgConnection;

use crate::audit::{self, AuditAction};
use crate::clients::{self, ActiveClient, ClientDoc, ClientDocName};
use crate::tasks::TaskFields;
use crate::uploads::{StoredUpload, UploadAuthor};

/// Справка клиента.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MedicalCertificate {
    /// Клиент справки.
    client_id: ClientId,
    /// Последний день действия; `None` — справки нет.
    valid_until: Option<Date>,
    /// Документ текущей справки в «Документах»; `None` — документа нет.
    doc_id: Option<ClientDocId>,
    /// Файл справки, загруженный клиентом и ждущий подтверждения.
    pending_upload_id: Option<UploadId>,
    /// Задача «Подтвердите медицинскую справку», созданная последней загрузкой.
    pending_task_id: Option<TaskId>,
}

/// Результат операции над справкой: новая справка и заменённые документы, которые удаляются из «Документов».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MedicalCertificateChange {
    /// Справка после операции.
    pub certificate: MedicalCertificate,
    /// Заменённые документы справки.
    pub replaced_docs: Vec<ClientDocId>,
}

impl MedicalCertificate {
    /// Последний день действия.
    pub fn valid_until(&self) -> Option<Date> {
        self.valid_until
    }

    /// Документ справки.
    pub fn doc_id(&self) -> Option<ClientDocId> {
        self.doc_id
    }

    /// Файл на проверке.
    pub fn pending_upload_id(&self) -> Option<UploadId> {
        self.pending_upload_id
    }

    /// Справка со сроком [date]; новый документ [new_doc] заменяет текущий, `None` — текущий остаётся.
    pub fn with_valid_until(
        self,
        date: Date,
        new_doc: Option<ClientDocId>,
    ) -> MedicalCertificateChange {
        match new_doc {
            None => self.change(
                Self {
                    valid_until: Some(date),
                    ..self.clone()
                },
                Vec::new(),
            ),
            Some(doc) => {
                let replaced = self.replaced(doc);
                self.change(
                    Self {
                        valid_until: Some(date),
                        doc_id: Some(doc),
                        ..self.clone()
                    },
                    replaced,
                )
            }
        }
    }

    /// Подтверждённая справка: срок [date] и документ [new_doc] из файла на проверке заменяют текущие.
    /// Без файла на проверке — `NO_PENDING_MEDICAL_CERTIFICATE`.
    pub fn confirm(
        self,
        ctx: &EmployeeCtx,
        date: Date,
        new_doc: ClientDocId,
    ) -> Result<MedicalCertificateChange, AppError> {
        self.require_pending(ctx)?;
        let replaced = self.replaced(new_doc);
        Ok(self.change(
            Self {
                valid_until: Some(date),
                doc_id: Some(new_doc),
                pending_upload_id: None,
                ..self.clone()
            },
            replaced,
        ))
    }

    /// Справка без файла на проверке; без него — `NO_PENDING_MEDICAL_CERTIFICATE`.
    pub fn reject(self, ctx: &EmployeeCtx) -> Result<MedicalCertificateChange, AppError> {
        self.require_pending(ctx)?;
        Ok(self.change(
            Self {
                pending_upload_id: None,
                ..self.clone()
            },
            Vec::new(),
        ))
    }

    /// Справка без срока и документа; файл на проверке остаётся.
    pub fn cleared(self) -> MedicalCertificateChange {
        let replaced = self.doc_id.into_iter().collect();
        self.change(
            Self {
                valid_until: None,
                doc_id: None,
                ..self.clone()
            },
            replaced,
        )
    }

    /// Сохраняет справку организации [ctx].
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        self.save_in(tx, ctx.org_id).await
    }

    /// Сохраняет справку организации [org_id].
    async fn save_in(&self, tx: &mut PgConnection, org_id: OrgId) -> Result<(), AppError> {
        sqlx::query(
            "INSERT INTO client_medical_certificates (client_id, org_id, valid_until, doc_id, pending_upload_id)
             SELECT c.id, c.org_id, $3, $4, $5
             FROM clients c WHERE c.id = $1 AND c.org_id = $2
             ON CONFLICT (client_id) DO UPDATE
             SET valid_until = EXCLUDED.valid_until, doc_id = EXCLUDED.doc_id,
                 pending_upload_id = EXCLUDED.pending_upload_id, updated_at = EXCLUDED.updated_at",
        )
        .bind(self.client_id)
        .bind(org_id)
        .bind(self.valid_until.map(|it| it.to_sqlx()))
        .bind(self.doc_id)
        .bind(self.pending_upload_id)
        .execute(tx)
        .await?;
        Ok(())
    }

    /// Изменение справки на [certificate] с заменёнными документами [replaced].
    fn change(&self, certificate: Self, replaced: Vec<ClientDocId>) -> MedicalCertificateChange {
        MedicalCertificateChange {
            certificate,
            replaced_docs: replaced,
        }
    }

    /// Текущий документ, если он заменяется документом [new_doc].
    fn replaced(&self, new_doc: ClientDocId) -> Vec<ClientDocId> {
        self.doc_id
            .filter(|it| *it != new_doc)
            .into_iter()
            .collect()
    }

    /// `NO_PENDING_MEDICAL_CERTIFICATE`, если файла на проверке нет.
    fn require_pending(&self, ctx: &EmployeeCtx) -> Result<(), AppError> {
        athletica_core::ensure!(self.pending_upload_id.is_some(), no_pending(ctx));
        Ok(())
    }
}

/// Справка клиента [client_id] организации [ctx]; строки нет — справка без срока. Строка справки блокируется
/// до конца транзакции, чтобы параллельные изменения одного клиента шли по очереди.
pub async fn by_client(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<MedicalCertificate, AppError> {
    by_client_in(tx, ctx.org_id, client_id).await
}

/// Справка клиента [client_id] организации [org_id] с блокировкой строки — см. [`by_client`].
async fn by_client_in(
    tx: &mut PgConnection,
    org_id: OrgId,
    client_id: ClientId,
) -> Result<MedicalCertificate, AppError> {
    sqlx::query(
        "INSERT INTO client_medical_certificates (client_id, org_id)
         SELECT c.id, c.org_id FROM clients c WHERE c.id = $1 AND c.org_id = $2
         ON CONFLICT (client_id) DO NOTHING",
    )
    .bind(client_id)
    .bind(org_id)
    .execute(&mut *tx)
    .await?;
    type Row = (
        Option<jiff_sqlx::Date>,
        Option<ClientDocId>,
        Option<UploadId>,
        Option<TaskId>,
    );
    let row: Option<Row> = sqlx::query_as(
        "SELECT valid_until, doc_id, pending_upload_id, pending_task_id
         FROM client_medical_certificates
         WHERE client_id = $1 AND org_id = $2
         FOR UPDATE",
    )
    .bind(client_id)
    .bind(org_id)
    .fetch_optional(tx)
    .await?;
    let (valid_until, doc_id, pending_upload_id, pending_task_id) =
        row.unwrap_or((None, None, None, None));
    Ok(MedicalCertificate {
        client_id,
        valid_until: valid_until.map(|it| it.to_jiff()),
        doc_id,
        pending_upload_id,
        pending_task_id,
    })
}

/// Задаёт срок [valid_until] справки клиента [client_id]: файл [upload_id] становится документом «Медицинская
/// справка» (момент [now]) и заменяет прежний документ справки; без файла прежний документ остаётся.
/// Выключенная настройка — `MEDICAL_CERTIFICATES_DISABLED`.
pub async fn set(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    valid_until: Date,
    upload_id: Option<UploadId>,
    now: Timestamp,
) -> Result<(), AppError> {
    require_enabled(ctx, tx).await?;
    let doc = match upload_id {
        Some(upload_id) => Some(certificate_doc(ctx, upload_id, now)?),
        None => None,
    };
    let doc_id = doc.as_ref().map(|it| it.id);
    let mut client = clients::active_by_id(ctx, tx, client_id).await?;
    if let Some(doc) = doc {
        client = client.attach_doc(doc);
    }
    let change = by_client(ctx, tx, client_id)
        .await?
        .with_valid_until(valid_until, doc_id);
    apply(ctx, tx, change, client).await
}

/// Снимает справку клиента [client_id]: срок и документ справки удаляются.
pub async fn clear(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
) -> Result<(), AppError> {
    require_enabled(ctx, tx).await?;
    let change = by_client(ctx, tx, client_id).await?.cleared();
    let client = clients::active_by_id(ctx, tx, client_id).await?;
    apply(ctx, tx, change, client).await
}

/// Подтверждает справку на проверке клиента [client_id] со сроком [valid_until]: её файл становится документом
/// «Медицинская справка» (момент [now]), прежний документ справки удаляется, задача на подтверждение
/// завершается системой. Без справки на проверке — `NO_PENDING_MEDICAL_CERTIFICATE`.
pub async fn confirm(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    valid_until: Date,
    now: Timestamp,
) -> Result<(), AppError> {
    require_enabled(ctx, tx).await?;
    let certificate = by_client(ctx, tx, client_id).await?;
    let pending = athletica_core::ensure_some!(certificate.pending_upload_id, no_pending(ctx));
    let doc = certificate_doc(ctx, pending, now)?;
    let task = certificate.pending_task_id;
    let change = certificate.confirm(ctx, valid_until, doc.id)?;
    let client = clients::active_by_id(ctx, tx, client_id)
        .await?
        .attach_doc(doc);
    apply(ctx, tx, change, client).await?;
    complete_task(ctx, tx, task, now).await
}

/// Отклоняет справку на проверке клиента [client_id]: файл отбрасывается, текущая справка не меняется,
/// задача на подтверждение завершается системой (момент [now]). Без справки на проверке —
/// `NO_PENDING_MEDICAL_CERTIFICATE`.
pub async fn reject(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    now: Timestamp,
) -> Result<(), AppError> {
    require_enabled(ctx, tx).await?;
    let certificate = by_client(ctx, tx, client_id).await?;
    let task = certificate.pending_task_id;
    let change = certificate.reject(ctx)?;
    let client = clients::active_by_id(ctx, tx, client_id).await?;
    apply(ctx, tx, change, client).await?;
    complete_task(ctx, tx, task, now).await
}

/// Проверка перед загрузкой справки клиентом [profile] из кабинета: выключенная настройка —
/// `MEDICAL_CERTIFICATES_DISABLED` на языке клиента. Вызывается до сохранения файла в хранилище.
pub async fn ensure_client_upload_enabled(
    profile: &ClientProfileCtx,
    tx: &mut PgConnection,
) -> Result<(), AppError> {
    let enabled = crate::org::medical_certificates_enabled_in(tx, profile.org_id, false).await?;
    athletica_core::ensure!(
        enabled,
        "MEDICAL_CERTIFICATES_DISABLED",
        MEDICAL_CERTIFICATES_DISABLED.get(profile.lang)
    );
    Ok(())
}

/// Загрузка справки клиентом [profile] из кабинета (`MedicalCertificateActions.upload`, вторая транзакция):
/// файл [stored], уже лежащий в хранилище, записывается в `uploads` с автором-аккаунтом и становится справкой на
/// проверке вместо прежней; в «Документы» и журнал действий не попадает. Если открытой задачи на подтверждение
/// нет, система в момент [now] создаёт задачу «Подтвердите медицинскую справку». Настройку, выключенную во время
/// загрузки, ловит повторная проверка под блокировкой — `MEDICAL_CERTIFICATES_DISABLED`. Доступ, отключённый за время
/// загрузки файла (или клиент в архиве, выключенный кабинет), — `CLIENT_NOT_FOUND`: подключённый доступ проверяется и
/// в этой транзакции (в Kotlin — только до загрузки файла).
pub async fn accept_client_upload(
    profile: &ClientProfileCtx,
    tx: &mut PgConnection,
    stored: &StoredUpload,
    now: Timestamp,
) -> Result<(), AppError> {
    let connected: Option<ClientAppAccessId> =
        sqlx::query_scalar(&format!("{CONNECTED_ACCESS_IDS} LIMIT 1"))
            .bind(profile.account_id)
            .bind(profile.org_id)
            .bind(profile.client_id)
            .fetch_optional(&mut *tx)
            .await?;
    athletica_core::ensure!(
        connected.is_some(),
        "CLIENT_NOT_FOUND",
        i18n::clientapp::CLIENT_NOT_FOUND.get(profile.lang)
    );
    let enabled = crate::org::medical_certificates_enabled_in(tx, profile.org_id, true).await?;
    athletica_core::ensure!(
        enabled,
        "MEDICAL_CERTIFICATES_DISABLED",
        MEDICAL_CERTIFICATES_DISABLED.get(profile.lang)
    );
    stored
        .record(tx, UploadAuthor::ClientAccount(profile.account_id))
        .await?;
    let certificate = MedicalCertificate {
        pending_upload_id: Some(stored.id),
        ..by_client_in(tx, profile.org_id, profile.client_id).await?
    };
    certificate.save_in(tx, profile.org_id).await?;
    let task_id = TaskId::generate();
    if reserve_pending_task(tx, profile.org_id, profile.client_id, task_id).await? {
        let system = crate::org::system_ctx(tx, profile.org_id).await?;
        let fields = TaskFields {
            title: NonBlankName::try_from(MEDICAL_CERTIFICATE_TASK_TITLE.ru.to_owned())?,
            description: MEDICAL_CERTIFICATE_TASK_DESCRIPTION.ru.to_owned(),
            client_id: Some(profile.client_id),
            due_date: None,
            due_date_end: None,
        };
        crate::tasks::create(Actor::System(&system), tx, task_id, fields, now).await?;
    }
    Ok(())
}

/// Закрепляет за справкой клиента [client_id] новую задачу [task_id], если открытой задачи на подтверждение нет
/// (`reservePendingTask`); `true` — задачу нужно создать. Справка уже сохранена.
async fn reserve_pending_task(
    tx: &mut PgConnection,
    org_id: OrgId,
    client_id: ClientId,
    task_id: TaskId,
) -> Result<bool, AppError> {
    let updated = sqlx::query(
        "UPDATE client_medical_certificates m SET pending_task_id = $1
         WHERE m.client_id = $2 AND m.org_id = $3
           AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.id = m.pending_task_id AND t.status <> 'COMPLETED')",
    )
    .bind(task_id)
    .bind(client_id)
    .bind(org_id)
    .execute(tx)
    .await?
    .rows_affected();
    Ok(updated == 1)
}

/// Сохраняет изменение справки [change] вместе с клиентом [client]: заменённые документы удаляются из
/// «Документов», клиент сохраняется раньше справки, чтобы её документ уже существовал. Пишет журнал действий.
async fn apply(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    change: MedicalCertificateChange,
    client: ActiveClient,
) -> Result<(), AppError> {
    let mut client = client;
    for doc_id in change.replaced_docs {
        client = client.delete_doc(ctx, doc_id)?;
    }
    client.save(ctx, tx).await?;
    let certificate = change.certificate;
    certificate.save(ctx, tx).await?;
    let data = json!({
        "validUntil": certificate.valid_until.map(LocalDate),
        "docId": certificate.doc_id,
        "pendingUploadId": certificate.pending_upload_id,
    });
    audit::log(
        ctx,
        tx,
        AuditAction::Update,
        "medical_certificate",
        certificate.client_id,
        Some(data),
    )
    .await
}

/// Завершает от имени системы в момент [now] задачу на подтверждение справки [task], если она есть и открыта —
/// `Tasks.completeBySystem`.
async fn complete_task(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    task: Option<TaskId>,
    now: Timestamp,
) -> Result<(), AppError> {
    let Some(task) = task else {
        return Ok(());
    };
    crate::tasks::complete_by_system(tx, ctx.org_id, task, now).await
}

/// Новый документ «Медицинская справка» для файла [upload_id], прикреплённый в момент [now].
fn certificate_doc(
    ctx: &EmployeeCtx,
    upload_id: UploadId,
    now: Timestamp,
) -> Result<ClientDoc, AppError> {
    Ok(ClientDoc {
        id: ClientDocId::generate(),
        upload_id,
        name: ClientDocName::parse(MEDICAL_CERTIFICATE_DOC_NAME.get(ctx.lang), ctx.lang)?,
        created_at: now,
    })
}

/// `MEDICAL_CERTIFICATES_DISABLED`, если настройка организации [ctx] выключена.
async fn require_enabled(ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
    let enabled = crate::org::medical_certificates_enabled(ctx, tx).await?;
    athletica_core::ensure!(
        enabled,
        "MEDICAL_CERTIFICATES_DISABLED",
        MEDICAL_CERTIFICATES_DISABLED.get(ctx.lang)
    );
    Ok(())
}

/// Ошибка `NO_PENDING_MEDICAL_CERTIFICATE`.
fn no_pending(ctx: &EmployeeCtx) -> AppError {
    AppError::domain(
        "NO_PENDING_MEDICAL_CERTIFICATE",
        NO_PENDING_MEDICAL_CERTIFICATE.get(ctx.lang),
    )
}
