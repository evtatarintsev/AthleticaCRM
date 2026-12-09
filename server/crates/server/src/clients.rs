//! Раздел 3 «Клиенты» — реализации `ClientsApi` и `ClientNotesApi` (аналоги `routes/ClientsRoutes.kt` и
//! `routes/ClientNotesRoutes.kt`).
//!
//! Шаблон — раздел 1 (`refdata.rs`): команда открывает транзакцию и вызывает `domain`, чтение — проекцию `read`.
//! Импорт клиентов (`/api/clients/import/*`) — `client_import.rs`.

use std::sync::Arc;

use api::generated::client_notes::{ClientNotesApi, client_notes_routes};
use api::generated::clients::{ClientsApi, clients_routes};
use api::generated::models::{
    AddClientNoteRequest, AddClientToGroupsRequest, AddClientsToGroupRequest, ArchiveClientRequest,
    AttachClientDocRequest, ClientContactInput, ClientContactSchema, ClientDetailResponse,
    ClientExportRequest, ClientListItem, ClientListRequest, ClientListResponse,
    ClientNotesListResponse, ClientSort, ClientSortField, ClientState, ClientUnpaidSessionsRequest,
    ConfirmMedicalCertificateRequest, CreateClientRequest, DeleteClientDocRequest,
    DeleteClientNoteRequest, EditClientNoteRequest, EditClientRequest,
    MedicalCertificateClientRequest, MedicalCertificateSchema, RemoveClientFromGroupRequest,
    RenameClientDocRequest, RestoreClientRequest, SetMedicalCertificateRequest,
    SortDirectionSchema, UnpaidSessionsResponse, UploadResponse,
};
use api::support::Call;
use athletica_core::auth::EmployeeCtx;
use athletica_core::customfields::CustomFieldDefinition;
use athletica_core::enums::Gender;
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientContactId, ClientId};
use athletica_core::permissions::UserPermission;
use athletica_core::time::{Instant, LocalDate};
use axum::Router;
use domain::client_contacts::{self, ClientContact};
use domain::clients::{
    self, CLIENT_CUSTOM_FIELD_ENTITY_TYPE, Client, ClientDoc, ClientDocName, ClientFields,
};
use domain::{client_notes, custom_fields, enrollments, medical_certificates};
use i18n::clients::INVALID_CLIENT_SORT;
use i18n::finance::FINANCE_ACCESS_DENIED;
use read::clients::{
    ClientListQuery, ClientSortColumn, ClientSortCriterion, MedicalCertificateRow,
};
use read::uploads::UploadRow;
use sqlx::PgConnection;

use crate::export::{ExportCell, ExportTable, export_file, text_cell};
use crate::state::AppState;

/// Наибольший размер страницы списка клиентов: защищает от чрезмерных запросов.
const MAX_CLIENT_PAGE_SIZE: i32 = 100;

/// Маршруты раздела над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    Router::new()
        .merge(clients_routes(state.clone(), state.clone()))
        .merge(client_notes_routes(state.clone(), state.clone()))
}

impl ClientsApi for AppState {
    async fn add_to_group(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AddClientsToGroupRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        enrollments::add(
            &ctx,
            &mut tx,
            body.group_id,
            &body.client_ids,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn add_to_groups(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AddClientToGroupsRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let now = self.clock.now();
        enrollments::add_to_groups(&ctx, &mut tx, body.client_id, &body.group_ids, now).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn archive(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ArchiveClientRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        for id in body.client_ids {
            clients::archive(&ctx, &mut tx, id).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn create(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: CreateClientRequest,
    ) -> Result<ClientDetailResponse, AppError> {
        let fields = ClientFields {
            name: body.name,
            avatar_id: body.avatar_id,
            birthday: body.birthday.map(|it| it.0),
            gender: body.gender,
            lead_source_id: body.lead_source_id,
            custom_fields: body.custom_fields,
        };
        let mut tx = self.db.begin().await?;
        let client = clients::ActiveClient::create(&ctx, &mut tx, body.id, fields).await?;
        let now = self.clock.now();
        client_contacts::replace(&ctx, &mut tx, &client, new_contacts(body.contacts), now).await?;
        let response = self
            .detail_response(&ctx, &mut tx, &Client::Active(client))
            .await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn detail(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        id: ClientId,
    ) -> Result<ClientDetailResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let client = clients::by_id(&ctx, &mut tx, id).await?;
        let response = self.detail_response(&ctx, &mut tx, &client).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn docs_attach(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AttachClientDocRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let client = clients::active_by_id(&ctx, &mut tx, body.client_id).await?;
        let doc = ClientDoc {
            id: body.doc_id,
            upload_id: body.upload_id,
            name: ClientDocName::parse(&body.name, ctx.lang)?,
            created_at: self.clock.now(),
        };
        client.attach_doc(doc).save(&ctx, &mut tx).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn docs_delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteClientDocRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        clients::active_by_id(&ctx, &mut tx, body.client_id)
            .await?
            .delete_doc(&ctx, body.doc_id)?
            .save(&ctx, &mut tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn docs_rename(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: RenameClientDocRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let client = clients::active_by_id(&ctx, &mut tx, body.client_id).await?;
        let name = ClientDocName::parse(&body.name, ctx.lang)?;
        client
            .rename_doc(&ctx, body.doc_id, name)?
            .save(&ctx, &mut tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn edit(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: EditClientRequest,
    ) -> Result<ClientDetailResponse, AppError> {
        let fields = ClientFields {
            name: body.name,
            avatar_id: body.avatar_id,
            birthday: body.birthday.map(|it| it.0),
            gender: body.gender,
            lead_source_id: body.lead_source_id,
            custom_fields: body.custom_fields,
        };
        let mut tx = self.db.begin().await?;
        let mut client = clients::active_by_id(&ctx, &mut tx, body.id)
            .await?
            .with_new(&ctx, &mut tx, fields)
            .await?;
        client.save(&ctx, &mut tx).await?;
        let now = self.clock.now();
        client_contacts::replace(&ctx, &mut tx, &client, new_contacts(body.contacts), now).await?;
        let response = self
            .detail_response(&ctx, &mut tx, &Client::Active(client))
            .await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn export(
        &self,
        call: &mut Call,
        ctx: EmployeeCtx,
        body: ClientExportRequest,
    ) -> Result<Vec<u8>, AppError> {
        if body.fields.iter().any(|it| it == "balance") {
            athletica_core::ensure!(
                ctx.has_permission(UserPermission::CanViewClientBalance),
                "PERMISSION_DENIED",
                FINANCE_ACCESS_DENIED.get(ctx.lang)
            );
        }
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        let query = ClientListQuery {
            with_memberships: false,
            limit: None,
            ..ClientListQuery::on(today)
        };
        let items = read::clients::client_list(&ctx, &mut tx, &query)
            .await?
            .clients;
        let definitions =
            custom_fields::all(&ctx, &mut tx, CLIENT_CUSTOM_FIELD_ENTITY_TYPE).await?;
        tx.commit().await?;
        export_file(
            call,
            "clients",
            &clients_table(&items, &body.fields, &definitions),
        )
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientListRequest,
    ) -> Result<ClientListResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let today = domain::org::today(&ctx, &mut tx, self.clock.now()).await?;
        let query = list_query(&ctx, body, today)?;
        let response = read::clients::client_list(&ctx, &mut tx, &query).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn medical_certificate_clear(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MedicalCertificateClientRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        medical_certificates::clear(&ctx, &mut tx, body.client_id).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn medical_certificate_confirm(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ConfirmMedicalCertificateRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let (client_id, valid_until) = (body.client_id, body.valid_until.0);
        medical_certificates::confirm(&ctx, &mut tx, client_id, valid_until, self.clock.now())
            .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn medical_certificate_reject(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: MedicalCertificateClientRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        medical_certificates::reject(&ctx, &mut tx, body.client_id, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn medical_certificate_set(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetMedicalCertificateRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        medical_certificates::set(
            &ctx,
            &mut tx,
            body.client_id,
            body.valid_until.0,
            body.upload_id,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn remove_from_group(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: RemoveClientFromGroupRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let now = self.clock.now();
        enrollments::remove(&ctx, &mut tx, body.group_id, &body.client_ids, now).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn restore(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: RestoreClientRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        for id in body.client_ids {
            clients::restore(&ctx, &mut tx, id).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn unpaid_sessions(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientUnpaidSessionsRequest,
    ) -> Result<UnpaidSessionsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::clients::unpaid_sessions(&ctx, &mut conn, body.client_id).await
    }
}

impl ClientNotesApi for AppState {
    async fn add(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: AddClientNoteRequest,
    ) -> Result<ClientNotesListResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let now = self.clock.now();
        client_notes::add(&ctx, &mut tx, body.client_id, &body.text, now).await?;
        let response = read::clients::client_notes(&ctx, &mut tx, body.client_id).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn delete(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: DeleteClientNoteRequest,
    ) -> Result<ClientNotesListResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let note = client_notes::by_id(&ctx, &mut tx, body.note_id).await?;
        note.delete(&ctx, &mut tx, self.clock.now()).await?;
        let response = read::clients::client_notes(&ctx, &mut tx, note.client_id()).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn edit(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: EditClientNoteRequest,
    ) -> Result<ClientNotesListResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let note = client_notes::by_id(&ctx, &mut tx, body.note_id)
            .await?
            .with_text(&ctx, body.text, self.clock.now())?;
        note.save(&ctx, &mut tx).await?;
        let response = read::clients::client_notes(&ctx, &mut tx, note.client_id()).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn list(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        client_id: ClientId,
    ) -> Result<ClientNotesListResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::clients::client_notes(&ctx, &mut conn, client_id).await
    }
}

impl AppState {
    /// Ответ карточки клиента [client] организации [ctx]: баланс, контакты и справка со ссылками на файлы.
    async fn detail_response(
        &self,
        ctx: &EmployeeCtx,
        tx: &mut PgConnection,
        client: &Client,
    ) -> Result<ClientDetailResponse, AppError> {
        let data = client.data();
        let balance = read::clients::client_balance(ctx, tx, data.id).await?;
        let contacts = client_contacts::by_client(ctx, tx, data.id).await?;
        let certificate =
            read::clients::medical_certificate(ctx, tx, data.id, self.clock.now()).await?;
        let medical_certificate = match certificate {
            Some(row) => Some(self.certificate_schema(row).await?),
            None => None,
        };
        Ok(ClientDetailResponse {
            id: data.id,
            name: data.name.clone(),
            created_at: Instant(data.created_at),
            avatar_id: data.avatar_id,
            birthday: data.birthday.map(LocalDate),
            gender: data.gender,
            groups: data
                .groups
                .iter()
                .map(|it| api::generated::models::ClientGroup {
                    id: it.id,
                    name: it.name.clone(),
                })
                .collect(),
            balance,
            docs: data
                .docs
                .iter()
                .map(|it| api::generated::models::ClientDoc {
                    id: it.id,
                    upload_id: it.upload_id,
                    name: it.name.as_str().to_owned(),
                    created_at: Instant(it.created_at),
                })
                .collect(),
            lead_source_id: data.lead_source_id,
            custom_fields: data.custom_fields.clone(),
            contacts: contacts.into_iter().map(contact_schema).collect(),
            state: match client {
                Client::Active(_) => ClientState::Active,
                Client::Archived(_) => ClientState::Archived,
            },
            medical_certificate,
        })
    }

    /// Справка карточки с подписанными ссылками на файлы — `MedicalCertificateRow.toSchema(minio)`.
    pub(crate) async fn certificate_schema(
        &self,
        row: MedicalCertificateRow,
    ) -> Result<MedicalCertificateSchema, AppError> {
        let document = match row.document {
            Some(upload) => Some(self.upload_response(upload).await?),
            None => None,
        };
        let pending_document = match row.pending {
            Some(upload) => Some(self.upload_response(upload).await?),
            None => None,
        };
        Ok(MedicalCertificateSchema {
            state: row.state,
            document,
            pending_document,
        })
    }

    /// Файл ответа с подписанной ссылкой.
    pub(crate) async fn upload_response(
        &self,
        upload: UploadRow,
    ) -> Result<UploadResponse, AppError> {
        Ok(UploadResponse {
            id: upload.id,
            url: self.storage.presigned_get_url(&upload.object_key).await?,
            original_name: upload.original_name,
            content_type: upload.content_type,
            size_bytes: upload.size_bytes,
        })
    }
}

/// Контакт клиента в схеме ответа.
fn contact_schema(contact: ClientContact) -> ClientContactSchema {
    ClientContactSchema {
        id: contact.id,
        r#type: contact.kind,
        value: contact.value,
        label: contact.label,
        is_primary: contact.is_primary,
    }
}

/// Контакты из запроса с новыми идентификаторами.
fn new_contacts(inputs: Vec<ClientContactInput>) -> Vec<ClientContact> {
    inputs
        .into_iter()
        .map(|it| ClientContact {
            id: ClientContactId::generate(),
            kind: it.r#type,
            value: it.value,
            label: it.label,
            is_primary: it.is_primary,
        })
        .collect()
}

/// Параметры выборки из запроса списка [request] на «сегодня» организации [today]: нормализует пагинацию и
/// сортировку (непустой `sort` заменяет одиночные `sortField`/`sortDirection`). Поле сортировки повторяется
/// или `NEXT_BIRTHDAY` задан без фильтра по дню рождения — `INVALID_CLIENT_SORT`.
fn list_query(
    ctx: &EmployeeCtx,
    request: ClientListRequest,
    today: jiff::civil::Date,
) -> Result<ClientListQuery, AppError> {
    let criteria = match request.sort {
        Some(sort) if !sort.is_empty() => sort,
        _ => vec![ClientSort {
            field: request.sort_field,
            direction: request.sort_direction,
        }],
    };
    let mut fields: Vec<ClientSortField> = Vec::new();
    criteria.iter().for_each(|it| {
        if !fields.contains(&it.field) {
            fields.push(it.field);
        }
    });
    let next_birthday_without_range = request.birthday.is_none()
        && criteria
            .iter()
            .any(|it| it.field == ClientSortField::NextBirthday);
    athletica_core::ensure!(
        fields.len() == criteria.len() && !next_birthday_without_range,
        "INVALID_CLIENT_SORT",
        INVALID_CLIENT_SORT.get(ctx.lang)
    );
    Ok(ClientListQuery {
        today,
        with_memberships: true,
        archived: request.archived,
        search: request
            .name
            .filter(|it| !it.chars().all(athletica_core::values::is_kotlin_whitespace)),
        gender: request.gender,
        has_debt: request.has_debt,
        no_group: request.no_group,
        group_id: request.group_id,
        birthday: request.birthday,
        medical_certificate: request.medical_certificate,
        sort: criteria
            .iter()
            .map(|it| ClientSortCriterion {
                column: match it.field {
                    ClientSortField::Name => ClientSortColumn::Name,
                    ClientSortField::Balance => ClientSortColumn::Balance,
                    ClientSortField::Birthday => ClientSortColumn::Birthday,
                    ClientSortField::NextBirthday => ClientSortColumn::NextBirthday,
                    ClientSortField::MedicalCertificate => ClientSortColumn::MedicalCertificate,
                },
                ascending: it.direction == SortDirectionSchema::Asc,
            })
            .collect(),
        limit: Some(request.limit.clamp(1, MAX_CLIENT_PAGE_SIZE)),
        offset: request.offset.max(0),
    })
}

/// Колонка выгрузки: стандартное поле клиента или кастомное поле.
enum ExportField<'a> {
    /// Дата рождения.
    Birthday,
    /// Пол.
    Gender,
    /// Группы через «; ».
    Groups,
    /// Баланс.
    Balance,
    /// Кастомное поле.
    Custom(&'a CustomFieldDefinition),
}

impl ExportField<'_> {
    /// Заголовок колонки.
    fn header(&self) -> String {
        match self {
            Self::Birthday => "Дата рождения".into(),
            Self::Gender => "Пол".into(),
            Self::Groups => "Группы".into(),
            Self::Balance => "Баланс".into(),
            Self::Custom(definition) => definition.common().label.clone(),
        }
    }

    /// Ячейка колонки для клиента [client].
    fn value(&self, client: &ClientListItem) -> ExportCell {
        match self {
            Self::Birthday => client
                .birthday
                .map_or(ExportCell::Empty, |it| ExportCell::Day(it.0)),
            Self::Gender => ExportCell::Text(
                match client.gender {
                    Gender::Male => "М",
                    Gender::Female => "Ж",
                }
                .into(),
            ),
            Self::Groups => text_cell(Some(
                client
                    .groups
                    .iter()
                    .map(|it| it.name.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
            )),
            Self::Balance => ExportCell::Amount(client.balance),
            Self::Custom(definition) => {
                let key = &definition.common().field_key;
                text_cell(
                    client
                        .custom_fields
                        .iter()
                        .find(|it| it.field_key() == key)
                        .map(|it| it.display_value()),
                )
            }
        }
    }
}

/// Таблица выгрузки списка клиентов [clients]: «Имя» первой колонкой, дальше [fields] в порядке передачи;
/// ключи не из стандартных полей и не из кастомных [definitions] молча пропускаются.
fn clients_table(
    clients: &[ClientListItem],
    fields: &[String],
    definitions: &[CustomFieldDefinition],
) -> ExportTable {
    let resolved: Vec<ExportField> = fields
        .iter()
        .filter_map(|key| match key.as_str() {
            "birthday" => Some(ExportField::Birthday),
            "gender" => Some(ExportField::Gender),
            "groups" => Some(ExportField::Groups),
            "balance" => Some(ExportField::Balance),
            _ => definitions
                .iter()
                .find(|it| it.common().field_key.as_str() == key)
                .map(ExportField::Custom),
        })
        .collect();
    ExportTable {
        headers: std::iter::once("Имя".to_owned())
            .chain(resolved.iter().map(ExportField::header))
            .collect(),
        rows: clients
            .iter()
            .map(|client| {
                std::iter::once(ExportCell::Text(client.name.clone()))
                    .chain(resolved.iter().map(|it| it.value(client)))
                    .collect()
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции раздела по спеке — то, что nginx отправляет на Rust (`location`-ы раздела 3; импорт —
    /// `client_import.rs`).
    const OPERATIONS: [(Method, &str); 22] = [
        (Method::POST, "/api/clients/add-to-group"),
        (Method::POST, "/api/clients/add-to-groups"),
        (Method::POST, "/api/clients/archive"),
        (Method::POST, "/api/clients/create"),
        (Method::GET, "/api/clients/detail"),
        (Method::POST, "/api/clients/docs/attach"),
        (Method::POST, "/api/clients/docs/delete"),
        (Method::POST, "/api/clients/docs/rename"),
        (Method::POST, "/api/clients/edit"),
        (Method::POST, "/api/clients/export"),
        (Method::POST, "/api/clients/list"),
        (Method::POST, "/api/clients/medical-certificate/clear"),
        (Method::POST, "/api/clients/medical-certificate/confirm"),
        (Method::POST, "/api/clients/medical-certificate/reject"),
        (Method::POST, "/api/clients/medical-certificate/set"),
        (Method::POST, "/api/clients/remove-from-group"),
        (Method::POST, "/api/clients/restore"),
        (Method::POST, "/api/clients/unpaid-sessions"),
        (Method::POST, "/api/clients/notes/add"),
        (Method::POST, "/api/clients/notes/delete"),
        (Method::POST, "/api/clients/notes/edit"),
        (Method::GET, "/api/clients/notes/list"),
    ];

    async fn status(method: Method, path: &str) -> StatusCode {
        let config = Config::from_lookup(|_| None).unwrap();
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        crate::app(Arc::new(AppState::new(&config, db).unwrap()))
            .oneshot(request)
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_employee_token() {
        for (method, path) in OPERATIONS {
            assert_eq!(
                status(method, path).await,
                StatusCode::UNAUTHORIZED,
                "{path}"
            );
        }
    }

    fn request(value: serde_json::Value) -> ClientListRequest {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn list_query_normalizes_paging_and_sort() {
        let ctx = athletica_core::testing::employee_ctx(athletica_core::ids::OrgId::generate());
        let today = jiff::civil::date(2026, 3, 1);
        let query = list_query(
            &ctx,
            request(serde_json::json!({"name": "  ", "limit": 500, "offset": -3, "sortField": "BALANCE", "sortDirection": "Desc"})),
            today,
        )
        .unwrap();
        assert_eq!(query.search, None);
        assert_eq!(query.limit, Some(MAX_CLIENT_PAGE_SIZE));
        assert_eq!(query.offset, 0);
        assert_eq!(
            query.sort,
            vec![ClientSortCriterion {
                column: ClientSortColumn::Balance,
                ascending: false
            }]
        );
        let query = list_query(
            &ctx,
            request(serde_json::json!({"limit": 0, "sort": [{"field": "BIRTHDAY"}, {"field": "NAME", "direction": "Desc"}]})),
            today,
        )
        .unwrap();
        assert_eq!(query.limit, Some(1));
        assert_eq!(query.sort.len(), 2);
    }

    #[test]
    fn duplicate_sort_or_next_birthday_without_range_is_invalid() {
        let ctx = athletica_core::testing::employee_ctx(athletica_core::ids::OrgId::generate());
        let today = jiff::civil::date(2026, 3, 1);
        for body in [
            serde_json::json!({"sort": [{"field": "NAME"}, {"field": "NAME", "direction": "Desc"}]}),
            serde_json::json!({"sortField": "NEXT_BIRTHDAY"}),
        ] {
            let error = list_query(&ctx, request(body), today).unwrap_err();
            assert_eq!(error.code(), "INVALID_CLIENT_SORT");
        }
        let ranged = serde_json::json!({"sortField": "NEXT_BIRTHDAY", "birthday": {"from": "2026-03-01", "to": "2026-03-31"}});
        assert!(list_query(&ctx, request(ranged), today).is_ok());
    }

    #[test]
    fn export_table_keeps_field_order_and_skips_unknown_keys() {
        let item: ClientListItem = serde_json::from_value(serde_json::json!({
            "id": ClientId::generate(), "name": "Анна", "birthday": "2015-04-01", "gender": "FEMALE",
            "groups": [{"id": athletica_core::ids::GroupId::generate(), "name": "Самбо"},
                       {"id": athletica_core::ids::GroupId::generate(), "name": "Мини"}],
            "balance": {"minorUnits": -100000, "currency": "RUB"},
            "customFields": [{"type": "text", "fieldKey": "size", "value": "XL"}],
            "memberships": [], "unpaidSessions": 0
        }))
        .unwrap();
        let definition: CustomFieldDefinition = serde_json::from_value(serde_json::json!({
            "fieldType": "text", "fieldKey": "size", "label": "Размер"
        }))
        .unwrap();
        let fields =
            ["balance", "unknown", "size", "gender", "groups", "birthday"].map(String::from);
        let table = clients_table(std::slice::from_ref(&item), &fields, &[definition]);
        assert_eq!(
            table.headers,
            ["Имя", "Баланс", "Размер", "Пол", "Группы", "Дата рождения"]
        );
        assert_eq!(
            table.rows,
            [vec![
                ExportCell::Text("Анна".into()),
                ExportCell::Amount(item.balance),
                ExportCell::Text("XL".into()),
                ExportCell::Text("Ж".into()),
                ExportCell::Text("Самбо; Мини".into()),
                ExportCell::Day(jiff::civil::date(2015, 4, 1)),
            ]]
        );
    }

    /// Клиент [name] организации фикстуры [p] в группе фикстуры; баланс — только через главную книгу.
    async fn member(p: &domain::testing::FinanceFixture, name: &str) -> ClientId {
        let id = ClientId::generate();
        sqlx::query("INSERT INTO clients (id, org_id, name, gender) VALUES ($1, $2, $3, 'MALE')")
            .bind(id)
            .bind(p.f.ctx.org_id)
            .bind(name)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO enrollments (client_id, group_id) VALUES ($1, $2)")
            .bind(id)
            .bind(p.f.group_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        id
    }

    /// Аванс клиента [client] на видимую сумму [minor] копеек корректировкой главной книги.
    async fn adjust(p: &domain::testing::FinanceFixture, client: ClientId, minor: i64) {
        use domain::ledger::{LedgerOwner, RecordDetails, entries};
        let ctx = &p.f.ctx;
        let ledger = domain::testing::FinanceFixture::ledger().unwrap();
        let mut tx = p.f.db.pool.begin().await.unwrap();
        let advance = ledger
            .account(ctx, &mut tx, LedgerOwner::Advance(client))
            .await
            .unwrap();
        let adjustment = ledger
            .account(ctx, &mut tx, LedgerOwner::Adjustment)
            .await
            .unwrap();
        let amount = athletica_core::money::Money::new(minor, ctx.currency);
        let entry = entries::adjustment(ctx, advance, adjustment, amount).unwrap();
        ledger
            .record(
                ctx,
                &mut tx,
                &entry,
                domain::testing::FinanceFixture::today(),
                RecordDetails::default(),
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }

    #[tokio::test]
    async fn debt_filter_balance_sort_card_and_roster_read_ledger_balance() {
        use athletica_core::money::Money;
        use domain::testing::FinanceFixture;

        let p = FinanceFixture::new().await.unwrap();
        let ctx = &p.f.ctx;
        let rub = |minor| Money::new(minor, ctx.currency);
        let ivan = p.client;
        sqlx::query("INSERT INTO enrollments (client_id, group_id) VALUES ($1, $2)")
            .bind(ivan)
            .bind(p.f.group_id)
            .execute(&p.f.db.pool)
            .await
            .unwrap();
        p.sale(rub(450_000)).await.unwrap();
        let anna = member(&p, "Анна").await;
        adjust(&p, anna, 100_000).await;
        member(&p, "Борис").await;
        member(&p, "Алла").await;

        let mut conn = p.f.db.pool.acquire().await.unwrap();
        let today = FinanceFixture::today();
        let page = async |conn: &mut PgConnection, change: fn(&mut ClientListQuery)| {
            let mut query = ClientListQuery::on(today);
            change(&mut query);
            read::clients::client_list(ctx, conn, &query).await.unwrap()
        };
        let names = |response: &ClientListResponse| -> Vec<String> {
            response.clients.iter().map(|it| it.name.clone()).collect()
        };
        let debtors = page(&mut conn, |q| q.has_debt = true).await;
        assert_eq!(debtors.total, 1);
        assert_eq!(names(&debtors), ["Иван"]);
        assert_eq!(debtors.clients[0].balance, rub(-450_000));
        let by_balance = |ascending| ClientSortCriterion {
            column: ClientSortColumn::Balance,
            ascending,
        };
        let mut ascending = ClientListQuery::on(today);
        ascending.sort = vec![by_balance(true)];
        let response = read::clients::client_list(ctx, &mut conn, &ascending)
            .await
            .unwrap();
        assert_eq!(names(&response)[0], "Иван");
        assert_eq!(names(&response)[3], "Анна");
        ascending.sort = vec![
            by_balance(false),
            ClientSortCriterion {
                column: ClientSortColumn::Name,
                ascending: true,
            },
        ];
        let response = read::clients::client_list(ctx, &mut conn, &ascending)
            .await
            .unwrap();
        assert_eq!(
            names(&response),
            ["Анна", "Алла", "Борис", "Иван"],
            "равные балансы — по имени"
        );
        assert_eq!(
            read::clients::client_balance(ctx, &mut conn, anna)
                .await
                .unwrap(),
            rub(100_000)
        );
        let roster = read::groups::group_roster(
            ctx,
            &mut conn,
            p.f.group_id,
            domain::testing::MembershipFixture::noon(today).unwrap(),
        )
        .await
        .unwrap()
        .clients;
        let balance_of = |id| roster.iter().find(|it| it.id == id).unwrap().balance;
        assert_eq!(balance_of(ivan), rub(-450_000));
        assert_eq!(balance_of(anna), rub(100_000));
        let ivan_row = roster.iter().find(|it| it.id == ivan).unwrap();
        assert_eq!(
            ivan_row.attention,
            Some(api::generated::models::GroupClientAttention::Debt),
            "долг по продаже без неоплаченных занятий — тоже внимание «долг»"
        );
        assert!(!ivan_row.can_repay);
    }
}
