//! Заметки о клиентах — аналог `domain/clientnotes` (`ClientNote`, `DbClientNote`, `DbClientNotes`).
//!
//! Править и удалять заметку может только её автор (`PERMISSION_DENIED`); удаление мягкое (`deleted_at`).
//! Аудита у заметок нет, как в Kotlin. Список заметок с именами авторов — проекция `read::clients`.

use athletica_core::auth::EmployeeCtx;
use athletica_core::errors::{AppError, OnViolation};
use athletica_core::ids::{ClientId, ClientNoteId, EmployeeId};
use athletica_core::values::ClientNoteText;
use i18n::clients::CLIENT_NOT_FOUND;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

/// Заметка о клиенте.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientNote {
    /// Идентификатор заметки.
    id: ClientNoteId,
    /// Клиент заметки.
    client_id: ClientId,
    /// Сотрудник, создавший заметку.
    author_id: EmployeeId,
    /// Текст.
    text: ClientNoteText,
    /// Момент последней правки; `None` — не правили.
    updated_at: Option<Timestamp>,
}

impl ClientNote {
    /// Клиент заметки.
    pub fn client_id(&self) -> ClientId {
        self.client_id
    }

    /// Копия с текстом [text] и моментом правки [now] без записи в БД; правит не автор — `PERMISSION_DENIED`.
    pub fn with_text(
        self,
        ctx: &EmployeeCtx,
        text: ClientNoteText,
        now: Timestamp,
    ) -> Result<Self, AppError> {
        self.require_author(ctx)?;
        Ok(Self {
            text,
            updated_at: Some(now),
            ..self
        })
    }

    /// Сохраняет текст и момент правки заметки организации [ctx].
    pub async fn save(&self, ctx: &EmployeeCtx, tx: &mut PgConnection) -> Result<(), AppError> {
        sqlx::query(
            "UPDATE client_notes
             SET text = $1, updated_at = $2
             WHERE id = $3 AND org_id = $4 AND deleted_at IS NULL",
        )
        .bind(self.text.as_str())
        .bind(self.updated_at.map(|it| it.to_sqlx()))
        .bind(self.id)
        .bind(ctx.org_id)
        .execute(tx)
        .await?;
        Ok(())
    }

    /// Мягко удаляет заметку организации [ctx] в момент [now]; удаляет не автор — `PERMISSION_DENIED`.
    pub async fn delete(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        now: Timestamp,
    ) -> Result<(), AppError> {
        self.require_author(ctx)?;
        sqlx::query(
            "UPDATE client_notes
             SET deleted_at = $1
             WHERE id = $2 AND org_id = $3 AND deleted_at IS NULL",
        )
        .bind(now.to_sqlx())
        .bind(self.id)
        .bind(ctx.org_id)
        .execute(tx)
        .await?;
        Ok(())
    }

    /// `PERMISSION_DENIED`, если сотрудник [ctx] — не автор; в Kotlin без перевода.
    fn require_author(&self, ctx: &EmployeeCtx) -> Result<(), AppError> {
        athletica_core::ensure!(
            self.author_id == ctx.employee.id,
            "PERMISSION_DENIED",
            "Заметку может изменять только её автор"
        );
        Ok(())
    }
}

/// Не удалённая заметка [id] организации [ctx]; нет — `CLIENT_NOTE_NOT_FOUND`, в БД негодный текст —
/// `CLIENT_NOTE_TEXT_CORRUPTED`.
pub async fn by_id(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    id: ClientNoteId,
) -> Result<ClientNote, AppError> {
    let row: Option<(ClientId, EmployeeId, String, Option<jiff_sqlx::Timestamp>)> = sqlx::query_as(
        "SELECT client_id, author_id, text, updated_at
             FROM client_notes
             WHERE id = $1 AND org_id = $2 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(ctx.org_id)
    .fetch_optional(tx)
    .await?;
    let (client_id, author_id, text, updated_at) =
        athletica_core::ensure_some!(row, "CLIENT_NOTE_NOT_FOUND", "Заметка не найдена");
    Ok(ClientNote {
        id,
        client_id,
        author_id,
        text: stored_text(text)?,
        updated_at: updated_at.map(|it| it.to_jiff()),
    })
}

/// Добавляет заметку [text] сотрудника [ctx] клиенту [client_id] в момент [now]; клиента нет в организации —
/// `CLIENT_NOT_FOUND`.
pub async fn add(
    ctx: &EmployeeCtx,
    tx: &mut PgConnection,
    client_id: ClientId,
    text: &ClientNoteText,
    now: Timestamp,
) -> Result<(), AppError> {
    let inserted = sqlx::query(
        "INSERT INTO client_notes (id, org_id, client_id, author_id, text, created_at)
         SELECT $1, c.org_id, c.id, $4, $5, $6
         FROM clients c
         WHERE c.id = $3 AND c.org_id = $2",
    )
    .bind(ClientNoteId::generate())
    .bind(ctx.org_id)
    .bind(client_id)
    .bind(ctx.employee.id)
    .bind(text.as_str())
    .bind(now.to_sqlx())
    .execute(tx)
    .await
    .on_violation("client_notes_client_id_fkey", || {
        AppError::domain("CLIENT_NOT_FOUND", CLIENT_NOT_FOUND.get(ctx.lang))
    })?;
    athletica_core::ensure!(
        inserted.rows_affected() > 0,
        "CLIENT_NOT_FOUND",
        CLIENT_NOT_FOUND.get(ctx.lang)
    );
    Ok(())
}

/// Текст заметки из БД; негодный — `CLIENT_NOTE_TEXT_CORRUPTED`, как `toDbClientNote`.
fn stored_text(text: String) -> Result<ClientNoteText, AppError> {
    ClientNoteText::try_from(text).map_err(|_| {
        AppError::domain(
            "CLIENT_NOTE_TEXT_CORRUPTED",
            "Невалидный текст заметки в БД",
        )
    })
}
