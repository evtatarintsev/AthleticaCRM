//! Раздел 7 «Кабинет клиента» — реализации `ClientAppApi` (аналог `routes/ClientAppRoutes.kt`,
//! `routes/MedicalCertificateUploads.kt`) и `ClientAppAdminApi` (`routes/ClientAppAdminRoutes.kt`).
//!
//! Запрос по профилю строит [`ClientProfileCtx`] только по подключённому доступу (`CLIENT_NOT_FOUND` иначе), и
//! проекция ещё раз проверяет доступ в своём SQL; после успешного запроса активность доступа отмечается отдельной
//! командой. Вход в кабинет, сеансы и удаление аккаунта (`ClientAppAuthApi`) — `client_app_auth`. «Сейчас» —
//! `self.clock.now()`.

use std::sync::Arc;

use api::generated::client_app::{ClientAppApi, client_app_routes};
use api::generated::client_app_admin::{ClientAppAdminApi, client_app_admin_routes};
use api::generated::models::{
    ClientAppAbsenceNoticeRequest, ClientAppBalanceResponse, ClientAppBulkInviteRequest,
    ClientAppBulkInviteResponse, ClientAppClientAccessResponse, ClientAppClientRequest,
    ClientAppDocumentResponse, ClientAppHomeResponse, ClientAppInvitationRequest,
    ClientAppInvitationsResponse, ClientAppInvitePreviewResponse, ClientAppInviteResponse,
    ClientAppMedicalCertificateResponse, ClientAppMembershipsResponse, ClientAppPhoneAccessSchema,
    ClientAppPhoneRequest, ClientAppProfilesResponse, ClientAppScheduleResponse,
    ClientAppSettingsResponse, ClientAppVisitsResponse, SetClientAppEnabledRequest,
};
use api::support::Call;
use athletica_core::auth::{AuthResolver, ClientAccountCtx, ClientProfileCtx, EmployeeCtx};
use athletica_core::errors::AppError;
use athletica_core::ids::{ClientId, OrgId, parse_uuid};
use athletica_core::lang::Lang;
use athletica_core::time::{Instant, LocalDate};
use athletica_core::values::kotlin_trim;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Multipart};
use domain::client_contacts::PhoneDigits;
use domain::clientapp::{self, ClientAppAccess, admin, connections, notices};
use domain::{medical_certificates, uploads};
use i18n::clientapp::{
    CLIENT_APP_INVALID_PHONE, CLIENT_NOT_FOUND, INVALID_MEDICAL_CERTIFICATE_FILE,
};
use sqlx::PgConnection;

use crate::auth::client_profile;
use crate::state::AppState;

/// Политика обработки персональных данных кабинета в markdown, встроенная в бинарник.
const PRIVACY_POLICY: &str = include_str!("../../../resources/client-app/privacy-policy.md");

/// Наибольший размер файла справки, загружаемого клиентом: 10 МБ.
const MAX_MEDICAL_CERTIFICATE_BYTES: usize = 10 * 1024 * 1024;

/// Наибольшее тело запроса кабинета с файлом: 50 МиБ, как у загрузок CRM (`formFieldLimit` Ktor); nginx режет
/// тело раньше.
const MAX_UPLOAD_BODY_BYTES: usize = 50 * 1024 * 1024;

/// Маршруты кабинета клиента и управления им над состоянием [state].
pub fn routes(state: &Arc<AppState>) -> Router {
    router(state.clone(), state.clone())
}

/// Маршруты кабинета с проверкой токена [auth]; тело запроса кабинета — до [`MAX_UPLOAD_BODY_BYTES`], чтобы
/// слишком большой файл справки получил `INVALID_FILE`, а не отказ разбора формы.
fn router<R: AuthResolver>(state: Arc<AppState>, auth: Arc<R>) -> Router {
    client_app_routes(state.clone(), auth.clone())
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BODY_BYTES))
        .merge(client_app_admin_routes(state, auth))
}

impl AppState {
    /// Профиль [org_id]/[client_id] аккаунта [ctx] по соединению [conn]: нет подключённого доступа —
    /// `CLIENT_NOT_FOUND`.
    async fn profile(
        &self,
        conn: &mut PgConnection,
        ctx: &ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
    ) -> Result<ClientProfileCtx, AppError> {
        client_profile(conn, ctx, org_id, client_id).await
    }

    /// Отмечает активность профиля [profile] после успешного запроса (`accesses.touch`).
    async fn touched(&self, profile: &ClientProfileCtx) -> Result<(), AppError> {
        let mut conn = self.db.acquire().await?;
        clientapp::touch(profile, &mut conn, self.clock.now()).await
    }
}

impl ClientAppApi for AppState {
    async fn absence_notices_cancel(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        body: ClientAppAbsenceNoticeRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let profile = self
            .profile(&mut tx, &ctx, body.org_id, body.client_id)
            .await?;
        notices::cancel(&profile, &mut tx, body.session_id, self.clock.now()).await?;
        tx.commit().await?;
        self.touched(&profile).await
    }

    async fn absence_notices_create(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        body: ClientAppAbsenceNoticeRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        let profile = self
            .profile(&mut tx, &ctx, body.org_id, body.client_id)
            .await?;
        notices::notify(&profile, &mut tx, body.session_id, self.clock.now()).await?;
        tx.commit().await?;
        self.touched(&profile).await
    }

    async fn balance(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
    ) -> Result<ClientAppBalanceResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let profile = self.profile(&mut conn, &ctx, org_id, client_id).await?;
        let response = read::clientapp::balance(&profile, &mut conn).await?;
        drop(conn);
        self.touched(&profile).await?;
        Ok(response)
    }

    async fn connect(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        body: ClientAppInvitationRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        connections::connect(&ctx, &mut tx, body.org_id, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn home(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
    ) -> Result<ClientAppHomeResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let profile = self.profile(&mut conn, &ctx, org_id, client_id).await?;
        let response = read::clientapp::home(&profile, &mut conn).await?;
        drop(conn);
        self.touched(&profile).await?;
        Ok(response)
    }

    async fn invitations(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
    ) -> Result<ClientAppInvitationsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::clientapp::invitations(&ctx, &mut conn).await
    }

    async fn medical_certificate(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
    ) -> Result<ClientAppMedicalCertificateResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let profile = self.profile(&mut conn, &ctx, org_id, client_id).await?;
        let row =
            read::clientapp::medical_certificate(&profile, &mut conn, self.clock.now()).await?;
        drop(conn);
        let certificate = match row {
            Some(row) => Some(self.certificate_schema(row).await?),
            None => None,
        };
        self.touched(&profile).await?;
        Ok(ClientAppMedicalCertificateResponse { certificate })
    }

    async fn medical_certificate_upload(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        body: Multipart,
    ) -> Result<(), AppError> {
        let upload = certificate_upload(body, ctx.lang).await?;
        let mut conn = self.db.acquire().await?;
        let profile = self
            .profile(&mut conn, &ctx, upload.org_id, upload.client_id)
            .await?;
        medical_certificates::ensure_client_upload_enabled(&profile, &mut conn).await?;
        drop(conn);
        let stored = uploads::stored_upload(
            &*self.storage,
            profile.org_id,
            upload.bytes,
            upload.original_name,
            upload.content_type.to_owned(),
            profile.lang,
        )
        .await?;
        let mut tx = self.db.begin().await?;
        medical_certificates::accept_client_upload(&profile, &mut tx, &stored, self.clock.now())
            .await?;
        tx.commit().await?;
        self.touched(&profile).await
    }

    async fn memberships(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
    ) -> Result<ClientAppMembershipsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let profile = self.profile(&mut conn, &ctx, org_id, client_id).await?;
        let response = read::clientapp::memberships(&profile, &mut conn, self.clock.now()).await?;
        drop(conn);
        self.touched(&profile).await?;
        Ok(response)
    }

    async fn not_me(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        body: ClientAppInvitationRequest,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        connections::not_me(&ctx, &mut tx, body.org_id, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn privacy_policy(&self, _: &mut Call) -> Result<ClientAppDocumentResponse, AppError> {
        Ok(ClientAppDocumentResponse {
            markdown: PRIVACY_POLICY.to_owned(),
        })
    }

    async fn profiles(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
    ) -> Result<ClientAppProfilesResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        read::clientapp::profiles(&ctx, &mut conn).await
    }

    async fn schedule(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
        week_of: Option<LocalDate>,
    ) -> Result<ClientAppScheduleResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let profile = self.profile(&mut conn, &ctx, org_id, client_id).await?;
        let response = read::clientapp::schedule(
            &profile,
            &mut conn,
            week_of.map(|it| it.0),
            self.clock.now(),
        )
        .await?;
        drop(conn);
        self.touched(&profile).await?;
        Ok(response)
    }

    async fn visits(
        &self,
        _: &mut Call,
        ctx: ClientAccountCtx,
        org_id: OrgId,
        client_id: ClientId,
        month_of: Option<LocalDate>,
    ) -> Result<ClientAppVisitsResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let profile = self.profile(&mut conn, &ctx, org_id, client_id).await?;
        let response = read::clientapp::visits(
            &profile,
            &mut conn,
            month_of.map(|it| it.0),
            self.clock.now(),
        )
        .await?;
        drop(conn);
        self.touched(&profile).await?;
        Ok(response)
    }
}

/// Файл справки из формы кабинета: профиль клиента и проверенное содержимое.
struct CertificateUpload {
    /// Организация профиля.
    org_id: OrgId,
    /// Клиент профиля.
    client_id: ClientId,
    /// Содержимое файла.
    bytes: Vec<u8>,
    /// Исходное имя файла.
    original_name: String,
    /// MIME-тип, определённый по сигнатуре файла.
    content_type: &'static str,
}

/// Читает форму загрузки справки: поля `orgId`, `clientId` и файл `file`. Нет поля профиля или оно не UUID —
/// `CLIENT_NOT_FOUND`; нет файла, файл больше 10 МБ или не фото и не PDF по сигнатуре — `INVALID_FILE` на языке
/// [lang] (`medicalCertificateUpload`).
async fn certificate_upload(
    mut body: Multipart,
    lang: Lang,
) -> Result<CertificateUpload, AppError> {
    let (mut org_id, mut client_id, mut file) = (None, None, None);
    while let Some(field) = body.next_field().await? {
        match field.file_name().map(str::to_owned) {
            Some(name) => {
                let name = if kotlin_trim(&name).is_empty() {
                    "certificate".to_owned()
                } else {
                    name
                };
                file = Some((name, field.bytes().await?.to_vec()));
            }
            None => {
                let name = field.name().map(str::to_owned);
                let value = field.text().await?;
                match name.as_deref() {
                    Some("orgId") => org_id = parse_uuid(&value).map(OrgId),
                    Some("clientId") => client_id = parse_uuid(&value).map(ClientId),
                    _ => {}
                }
            }
        }
    }
    let (Some(org_id), Some(client_id)) = (org_id, client_id) else {
        return Err(AppError::domain(
            "CLIENT_NOT_FOUND",
            CLIENT_NOT_FOUND.get(lang),
        ));
    };
    let invalid_file =
        || AppError::domain("INVALID_FILE", INVALID_MEDICAL_CERTIFICATE_FILE.get(lang));
    let (original_name, bytes) = file.ok_or_else(invalid_file)?;
    athletica_core::ensure!(bytes.len() <= MAX_MEDICAL_CERTIFICATE_BYTES, invalid_file());
    let content_type = certificate_content_type(&bytes).ok_or_else(invalid_file)?;
    Ok(CertificateUpload {
        org_id,
        client_id,
        bytes,
        original_name,
        content_type,
    })
}

/// Бренды контейнера ISO BMFF, под которыми пишутся фото HEIC/HEIF.
const HEIC_BRANDS: [&[u8]; 10] = [
    b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"hevm", b"hevs", b"mif1", b"msf1",
];

/// MIME-тип фото или PDF по сигнатуре [bytes]: `image/jpeg`, `image/png`, `image/heic`, `application/pdf`; иначе
/// `None` (`certificateContentType`).
fn certificate_content_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else if bytes.get(4..8) == Some(b"ftyp")
        && bytes
            .get(8..12)
            .is_some_and(|brand| HEIC_BRANDS.contains(&brand))
    {
        Some("image/heic")
    } else {
        None
    }
}

impl ClientAppAdminApi for AppState {
    async fn bulk_invite(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientAppBulkInviteRequest,
    ) -> Result<ClientAppBulkInviteResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let result = admin::bulk_invite(
            &ctx,
            &mut tx,
            &self.client_app,
            body.group_ids.as_deref(),
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(ClientAppBulkInviteResponse {
            invited: result.invited,
            notified: result.notified,
        })
    }

    async fn client(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        client_id: ClientId,
    ) -> Result<ClientAppClientAccessResponse, AppError> {
        let mut conn = self.db.acquire().await?;
        let enabled = clientapp::settings::enabled(&mut conn, ctx.org_id).await?;
        let phones = clientapp::by_client(&ctx, &mut conn, client_id).await?;
        Ok(ClientAppClientAccessResponse {
            enabled,
            phones: phones.iter().map(phone_access_schema).collect(),
        })
    }

    async fn disable(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientAppPhoneRequest,
    ) -> Result<(), AppError> {
        let phone = phone(&ctx, &body.phone)?;
        let mut tx = self.db.begin().await?;
        admin::disable(&ctx, &mut tx, body.client_id, &phone, self.clock.now()).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn invite(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientAppClientRequest,
    ) -> Result<ClientAppInviteResponse, AppError> {
        let mut tx = self.db.begin().await?;
        let notified = admin::invite(
            &ctx,
            &mut tx,
            &self.client_app,
            body.client_id,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(ClientAppInviteResponse { notified })
    }

    async fn invite_preview(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientAppBulkInviteRequest,
    ) -> Result<ClientAppInvitePreviewResponse, AppError> {
        admin::require_manage(&ctx)?;
        let mut conn = self.db.acquire().await?;
        read::clientapp_admin::invite_preview(&ctx, &mut conn, body.group_ids.as_deref()).await
    }

    async fn remind(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: ClientAppPhoneRequest,
    ) -> Result<ClientAppInviteResponse, AppError> {
        let phone = phone(&ctx, &body.phone)?;
        let mut tx = self.db.begin().await?;
        let notified = admin::remind(
            &ctx,
            &mut tx,
            &self.client_app,
            body.client_id,
            &phone,
            self.clock.now(),
        )
        .await?;
        tx.commit().await?;
        Ok(ClientAppInviteResponse { notified })
    }

    async fn set_enabled(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
        body: SetClientAppEnabledRequest,
    ) -> Result<ClientAppSettingsResponse, AppError> {
        let mut tx = self.db.begin().await?;
        admin::set_enabled(&ctx, &mut tx, &self.client_app, body.enabled).await?;
        let response = self.settings_response(&ctx, &mut tx).await?;
        tx.commit().await?;
        Ok(response)
    }

    async fn settings(
        &self,
        _: &mut Call,
        ctx: EmployeeCtx,
    ) -> Result<ClientAppSettingsResponse, AppError> {
        admin::require_manage(&ctx)?;
        let mut conn = self.db.acquire().await?;
        self.settings_response(&ctx, &mut conn).await
    }
}

impl AppState {
    /// Настройки кабинета организации [ctx]: включён ли и не приостановлен ли вход из-за долга.
    async fn settings_response(
        &self,
        ctx: &EmployeeCtx,
        conn: &mut PgConnection,
    ) -> Result<ClientAppSettingsResponse, AppError> {
        Ok(ClientAppSettingsResponse {
            enabled: clientapp::settings::enabled(conn, ctx.org_id).await?,
            login_suspended: admin::login_suspended(ctx, conn, &self.client_app).await?,
        })
    }
}

/// Номер из запроса; не номер — `INVALID_PHONE`.
fn phone(ctx: &EmployeeCtx, value: &str) -> Result<PhoneDigits, AppError> {
    PhoneDigits::from(value)
        .ok_or_else(|| AppError::domain("INVALID_PHONE", CLIENT_APP_INVALID_PHONE.get(ctx.lang)))
}

/// Доступ номера для карточки клиента.
fn phone_access_schema(access: &ClientAppAccess) -> ClientAppPhoneAccessSchema {
    let stored = access.record();
    ClientAppPhoneAccessSchema {
        phone: access.phone().as_str().to_owned(),
        status: access.status(),
        invited_at: stored.map(|it| Instant(it.invited_at)),
        invite_channel: stored.and_then(|it| it.invite_channel.clone()),
        status_changed_at: stored.map(|it| Instant(it.status_changed_at)),
        last_seen_at: stored.and_then(|it| it.last_seen_at.map(Instant)),
        remind_available_at: match access {
            ClientAppAccess::Invited(it) => Some(Instant(it.remind_available_at())),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "тесты")]

    use athletica_core::testing::clientapp::{ClientAppFixture, MOM};
    use axum::body::Body;
    use axum::extract::FromRequest;
    use axum::http::{Method, Request, StatusCode};
    use jiff::Timestamp;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;

    use super::*;
    use crate::config::Config;

    /// Все операции `ClientAppApi` и `ClientAppAdminApi` по спеке, кроме открытой политики.
    const OPERATIONS: [(Method, &str); 21] = [
        (Method::POST, "/api/client-app/absence-notices/cancel"),
        (Method::POST, "/api/client-app/absence-notices/create"),
        (Method::GET, "/api/client-app/balance"),
        (Method::POST, "/api/client-app/connect"),
        (Method::GET, "/api/client-app/home"),
        (Method::GET, "/api/client-app/invitations"),
        (Method::GET, "/api/client-app/medical-certificate"),
        (Method::POST, "/api/client-app/medical-certificate/upload"),
        (Method::GET, "/api/client-app/memberships"),
        (Method::POST, "/api/client-app/not-me"),
        (Method::GET, "/api/client-app/profiles"),
        (Method::GET, "/api/client-app/schedule"),
        (Method::GET, "/api/client-app/visits"),
        (Method::POST, "/api/client-app-admin/bulk-invite"),
        (Method::GET, "/api/client-app-admin/client"),
        (Method::POST, "/api/client-app-admin/disable"),
        (Method::POST, "/api/client-app-admin/invite"),
        (Method::POST, "/api/client-app-admin/invite-preview"),
        (Method::POST, "/api/client-app-admin/remind"),
        (Method::POST, "/api/client-app-admin/set-enabled"),
        (Method::GET, "/api/client-app-admin/settings"),
    ];

    /// Момент часов сервера в тестах: 07.01.2030, 09:00 UTC.
    const NOW: Timestamp = Timestamp::constant(1_894_006_800, 0);

    /// Часы, стоящие на [`NOW`].
    struct FixedClock;

    impl athletica_core::clock::Clock for FixedClock {
        fn now(&self) -> Timestamp {
            NOW
        }
    }

    fn call() -> Call {
        Call::new(Request::new(Body::empty())).0
    }

    fn state(db: sqlx::PgPool) -> AppState {
        AppState {
            clock: Arc::new(FixedClock),
            ..AppState::new(&Config::from_lookup(|_| None).unwrap(), db).unwrap()
        }
    }

    /// Форма загрузки из частей [parts]: имя поля, имя файла (`None` — простое поле) и содержимое.
    async fn form(parts: &[(&str, Option<&str>, &[u8])]) -> Multipart {
        let mut body = Vec::new();
        parts.iter().for_each(|(name, file, content)| {
            let file = file.map_or(String::new(), |it| format!("; filename=\"{it}\""));
            body.extend_from_slice(
                format!("--b\r\nContent-Disposition: form-data; name=\"{name}\"{file}\r\n\r\n")
                    .as_bytes(),
            );
            body.extend_from_slice(content);
            body.extend_from_slice(b"\r\n");
        });
        body.extend_from_slice(b"--b--\r\n");
        let request = Request::builder()
            .header("content-type", "multipart/form-data; boundary=b")
            .body(Body::from(body))
            .unwrap();
        Multipart::from_request(request, &()).await.unwrap()
    }

    fn code<T>(result: Result<T, AppError>) -> String {
        result.err().unwrap().code().to_owned()
    }

    #[tokio::test]
    async fn every_operation_is_routed_and_needs_token_except_privacy_policy() {
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let app = crate::app(Arc::new(state(db)));
        for (method, path) in OPERATIONS {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .body(Body::empty())
                .unwrap();
            let status = app.clone().oneshot(request).await.unwrap().status();
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        }
        let request = Request::builder()
            .uri("/api/client-app/privacy-policy")
            .body(Body::empty())
            .unwrap();
        assert_eq!(app.oneshot(request).await.unwrap().status(), StatusCode::OK);
    }

    #[test]
    fn certificate_type_by_signature() {
        let heic = [b"\0\0\0\x18ftypheic".as_slice(), b"rest"].concat();
        assert_eq!(
            certificate_content_type(b"\xFF\xD8\xFF\xE0"),
            Some("image/jpeg")
        );
        assert_eq!(
            certificate_content_type(b"\x89PNG\r\n\x1A\n...."),
            Some("image/png")
        );
        assert_eq!(
            certificate_content_type(b"%PDF-1.7"),
            Some("application/pdf")
        );
        assert_eq!(certificate_content_type(&heic), Some("image/heic"));
        assert_eq!(certificate_content_type(b"\0\0\0\x18ftypisom"), None);
        assert_eq!(certificate_content_type(b"GIF89a"), None);
        assert_eq!(certificate_content_type(b""), None);
    }

    #[tokio::test]
    async fn upload_form_needs_profile_and_photo_or_pdf() {
        let (org, client) = (OrgId::generate(), ClientId::generate());
        let (org_text, client_text) = (org.to_string(), client.to_string());
        let ids = [
            ("orgId", None, org_text.as_bytes()),
            ("clientId", None, client_text.as_bytes()),
        ];
        let jpeg: &[u8] = b"\xFF\xD8\xFF\xE0data";
        let with = |file: (&'static str, Option<&'static str>, &'static [u8])| {
            let mut parts = ids.to_vec();
            parts.push(file);
            parts
        };

        let upload = certificate_upload(
            form(&with(("file", Some(" "), b"\xFF\xD8\xFF\xE0data"))).await,
            Lang::Ru,
        )
        .await
        .unwrap();
        assert_eq!((upload.org_id, upload.client_id), (org, client));
        assert_eq!(
            (upload.original_name.as_str(), upload.content_type),
            ("certificate", "image/jpeg")
        );
        assert_eq!(upload.bytes, jpeg);

        let no_client = form(&[ids[0], ("file", Some("a.jpg"), jpeg)]).await;
        assert_eq!(
            code(certificate_upload(no_client, Lang::Ru).await),
            "CLIENT_NOT_FOUND"
        );
        let bad_id = form(&[("orgId", None, b"not-a-uuid".as_slice()), ids[1]]).await;
        assert_eq!(
            code(certificate_upload(bad_id, Lang::Ru).await),
            "CLIENT_NOT_FOUND"
        );
        let no_file = form(&ids).await;
        assert_eq!(
            code(certificate_upload(no_file, Lang::Ru).await),
            "INVALID_FILE"
        );
        let gif = form(&with(("file", Some("a.gif"), b"GIF89a"))).await;
        assert_eq!(
            code(certificate_upload(gif, Lang::Ru).await),
            "INVALID_FILE"
        );
    }

    /// Аккаунт кабинета для маршрутов без токена.
    struct Account(ClientAccountCtx);

    impl AuthResolver for Account {
        async fn employee(&self, _: &axum::http::request::Parts) -> Result<EmployeeCtx, AppError> {
            Err(AppError::Unauthorized)
        }

        async fn client_account(
            &self,
            _: &axum::http::request::Parts,
        ) -> Result<ClientAccountCtx, AppError> {
            Ok(self.0)
        }
    }

    #[tokio::test]
    async fn too_big_certificate_is_invalid_file_not_broken_form() {
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        let account = ClientAccountCtx {
            account_id: athletica_core::ids::ClientAppAccountId::generate(),
            session_id: athletica_core::ids::ClientAppSessionId::generate(),
            lang: Lang::Ru,
        };
        let app = router(Arc::new(state(db)), Arc::new(Account(account)));
        let mut body = Vec::new();
        for (name, value) in [
            ("orgId", OrgId::generate().to_string()),
            ("clientId", ClientId::generate().to_string()),
        ] {
            body.extend(
                format!(
                    "--b\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
                )
                .as_bytes(),
            );
        }
        body.extend(
            b"--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.jpg\"\r\n\r\n",
        );
        body.extend(vec![0xFF; MAX_MEDICAL_CERTIFICATE_BYTES + 1]);
        body.extend(b"\r\n--b--\r\n");
        let request = Request::post("/api/client-app/medical-certificate/upload")
            .header("content-type", "multipart/form-data; boundary=b")
            .body(Body::from(body))
            .unwrap();

        let response = app.oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let error: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(error["code"], "INVALID_FILE");
    }

    #[tokio::test]
    async fn profile_requests_check_access_and_mark_activity() {
        let fixture = ClientAppFixture::new().await;
        let org = fixture.org("Динамо", true).await;
        let ivan = fixture.client(org, MOM, Some("CONNECTED"), "Иван").await;
        let stranger = fixture
            .client(org, "+7 999 000-00-00", Some("CONNECTED"), "Чужой")
            .await;
        let account = fixture.account(MOM).await;
        let state = state(fixture.db.pool.clone());

        let home = state.home(&mut call(), account, org, ivan).await.unwrap();
        let foreign = state.home(&mut call(), account, org, stranger).await;

        assert_eq!(
            (home.client_name.as_str(), home.org_name.as_str()),
            ("Иван", "Динамо")
        );
        assert_eq!(code(foreign), "CLIENT_NOT_FOUND");
        let seen: Vec<Option<jiff_sqlx::Timestamp>> = sqlx::query_scalar(
            "SELECT last_seen_at FROM client_app_access ORDER BY client_id = $1 DESC",
        )
        .bind(ivan)
        .fetch_all(&fixture.db.pool)
        .await
        .unwrap();
        assert_eq!(
            seen.into_iter()
                .map(|it| it.map(|it| it.to_jiff()))
                .collect::<Vec<_>>(),
            vec![Some(NOW), None]
        );
    }

    #[tokio::test]
    async fn client_card_shows_phone_accesses_with_remind_time_for_invited() {
        let fixture = ClientAppFixture::new().await;
        let org = fixture.org("Динамо", true).await;
        let ctx = fixture.owner(org).await;
        let ivan = fixture.client(org, MOM, Some("INVITED"), "Иван").await;
        fixture.phone(org, ivan, "+7 903 765-43-21").await;
        let state = state(fixture.db.pool.clone());

        let card = state.client(&mut call(), ctx, ivan).await.unwrap();

        assert_eq!(
            serde_json::to_value(&card).unwrap(),
            serde_json::json!({"enabled": true, "phones": [
                {"phone": "79031234567", "status": "INVITED", "invitedAt": "2030-01-01T00:00:00Z",
                 "inviteChannel": null, "statusChangedAt": "2030-01-01T00:00:00Z", "lastSeenAt": null,
                 "remindAvailableAt": "2030-01-02T00:00:00Z"},
                {"phone": "79037654321", "status": "NOT_INVITED", "invitedAt": null, "inviteChannel": null,
                 "statusChangedAt": null, "lastSeenAt": null, "remindAvailableAt": null},
            ]})
        );
    }

    #[tokio::test]
    async fn balance_shows_adjustment_kind_and_amount_without_comment() {
        use domain::ledger::{Ledger, LedgerOwner, RecordDetails, entries};

        let fixture = ClientAppFixture::new().await;
        let dynamo = fixture.org("Динамо", true).await;
        let ivan = fixture.client(dynamo, MOM, Some("CONNECTED"), "Иван").await;
        let owner = fixture.owner(dynamo).await;
        let ledger = Ledger::new(NOW);
        let mut tx = fixture.db.pool.begin().await.unwrap();
        let advance = ledger
            .account(&owner, &mut tx, LedgerOwner::Advance(ivan))
            .await
            .unwrap();
        let adjustment = ledger
            .account(&owner, &mut tx, LedgerOwner::Adjustment)
            .await
            .unwrap();
        let amount = athletica_core::money::Money::new(50_000, owner.currency);
        let entry = entries::adjustment(&owner, advance, adjustment, amount).unwrap();
        let details = RecordDetails {
            comment: Some("компенсация за отмену".into()),
            ..RecordDetails::default()
        };
        ledger
            .record(
                &owner,
                &mut tx,
                &entry,
                jiff::civil::date(2030, 1, 5),
                details,
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let account = fixture.account(MOM).await;

        let mut conn = fixture.db.pool.acquire().await.unwrap();
        let response = read::clientapp::balance(
            &ClientAppFixture::profile(&account, dynamo, ivan),
            &mut conn,
        )
        .await
        .unwrap();

        let value = serde_json::to_value(&response).unwrap();
        assert_eq!(
            value["balance"],
            serde_json::json!({"minorUnits": 50_000, "currency": "RUB"})
        );
        assert_eq!(value["unpaidSessions"], serde_json::json!(0));
        assert_eq!(
            value["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|it| (
                    it["kind"].clone(),
                    it["occurredOn"].clone(),
                    it["amount"]["minorUnits"].clone()
                ))
                .collect::<Vec<_>>(),
            vec![(
                serde_json::json!("ADJUSTMENT"),
                serde_json::json!("2030-01-05"),
                serde_json::json!(50_000)
            )]
        );
        assert!(!value.to_string().contains("компенсация"));
    }
}
