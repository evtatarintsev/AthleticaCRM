package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.datetime.LocalDate
import org.athletica.crm.api.generated.ClientAppApi
import org.athletica.crm.api.generated.models.ClientAppAbsenceNoticeRequest
import org.athletica.crm.api.generated.models.ClientAppBalanceResponse
import org.athletica.crm.api.generated.models.ClientAppDocumentResponse
import org.athletica.crm.api.generated.models.ClientAppHomeResponse
import org.athletica.crm.api.generated.models.ClientAppInvitationRequest
import org.athletica.crm.api.generated.models.ClientAppInvitationsResponse
import org.athletica.crm.api.generated.models.ClientAppMedicalCertificateResponse
import org.athletica.crm.api.generated.models.ClientAppMembershipsResponse
import org.athletica.crm.api.generated.models.ClientAppProfilesResponse
import org.athletica.crm.api.generated.models.ClientAppScheduleResponse
import org.athletica.crm.api.generated.models.ClientAppVisitsResponse
import org.athletica.crm.core.ClientProfileContext
import org.athletica.crm.core.ClientProfileContexts
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.domain.clientapp.ClientAppAbsenceNotices
import org.athletica.crm.domain.clientapp.ClientAppAccesses
import org.athletica.crm.domain.clientapp.ClientAppConfig
import org.athletica.crm.read.ReadViews
import org.athletica.crm.read.clientapp.ClientAppMembershipsQuery
import org.athletica.crm.read.clientapp.ClientAppScheduleQuery
import org.athletica.crm.read.clientapp.ClientAppVisitsQuery
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.MinioService
import org.athletica.crm.storage.Transaction
import org.athletica.crm.usecases.clientapp.ClientAppConnections
import org.athletica.crm.usecases.medicalcertificates.MedicalCertificateActions
import kotlin.time.Clock

/**
 * Клиентское API кабинета `/client-app/...` (маршруты генерируются из спеки, аутентификация — [CLIENT_JWT]):
 * приглашения и ответ на них, профили аккаунта, данные выбранного профиля (главная, баланс, абонементы,
 * расписание, посещения) и «Не придём» через [notices]. Запрос по профилю отвечает только по подключённому
 * доступу (`CLIENT_NOT_FOUND` иначе) и отмечает активность доступа в [accesses]. Медицинская справка: чтение
 * и загрузка фото через [certificates], ссылки на файлы подписывает [minio]. Политика обработки персональных
 * данных из [config] доступна без токена.
 */
class ClientAppRoutes(
    private val db: Database,
    private val views: ReadViews,
    private val connections: ClientAppConnections,
    private val accesses: ClientAppAccesses,
    private val notices: ClientAppAbsenceNotices,
    private val certificates: MedicalCertificateActions,
    private val minio: MinioService,
    private val config: ClientAppConfig,
) : ClientAppApi {
    override suspend fun invitations(call: RoutingCall): ClientAppInvitationsResponse = context(call.clientAccountContext()) { db.transaction { views.clientAppInvitations.invitations() } }

    override suspend fun connect(
        call: RoutingCall,
        body: ClientAppInvitationRequest,
    ) {
        context(call.clientAccountContext()) { connections.connect(body.orgId) }
    }

    override suspend fun notMe(
        call: RoutingCall,
        body: ClientAppInvitationRequest,
    ) {
        context(call.clientAccountContext()) { connections.notMe(body.orgId) }
    }

    override suspend fun profiles(call: RoutingCall): ClientAppProfilesResponse = context(call.clientAccountContext()) { db.transaction { views.clientAppProfiles.profiles() } }

    override suspend fun privacyPolicy(call: RoutingCall): ClientAppDocumentResponse = ClientAppDocumentResponse(config.privacyPolicy)

    override suspend fun home(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppHomeResponse = call.profile(orgId, clientId) { views.clientAppHome.home() }

    override suspend fun balance(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppBalanceResponse = call.profile(orgId, clientId) { views.clientAppBalance.balance() }

    override suspend fun memberships(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppMembershipsResponse = call.profile(orgId, clientId) { views.clientAppMemberships.memberships(ClientAppMembershipsQuery(Clock.System.now())) }

    override suspend fun schedule(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
        weekOf: LocalDate?,
    ): ClientAppScheduleResponse = call.profile(orgId, clientId) { views.clientAppSchedule.schedule(ClientAppScheduleQuery(weekOf, Clock.System.now())) }

    override suspend fun visits(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
        monthOf: LocalDate?,
    ): ClientAppVisitsResponse = call.profile(orgId, clientId) { views.clientAppVisits.visits(ClientAppVisitsQuery(monthOf, Clock.System.now())) }

    override suspend fun medicalCertificate(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppMedicalCertificateResponse =
        call.profile(orgId, clientId) {
            ClientAppMedicalCertificateResponse(views.clientAppMedicalCertificate.certificate(Clock.System.now())?.toSchema(minio))
        }

    override suspend fun medicalCertificateUpload(call: RoutingCall) {
        val account = call.clientAccountContext()
        context(account) {
            val upload = call.medicalCertificateUpload(account.lang)
            val profile = db.transaction { ClientProfileContexts.profile(upload.orgId, upload.clientId) }
            context(profile) {
                certificates.upload(upload.bytes, upload.originalName, upload.contentType)
                db.transaction { accesses.touch(Clock.System.now()) }
            }
        }
    }

    override suspend fun absenceNoticesCreate(
        call: RoutingCall,
        body: ClientAppAbsenceNoticeRequest,
    ) {
        call.profile(body.orgId, body.clientId) { notices.notify(body.sessionId, Clock.System.now()) }
    }

    override suspend fun absenceNoticesCancel(
        call: RoutingCall,
        body: ClientAppAbsenceNoticeRequest,
    ) {
        call.profile(body.orgId, body.clientId) { notices.cancel(body.sessionId, Clock.System.now()) }
    }

    /**
     * Результат [body] над профилем [orgId]/[clientId] аккаунта запроса в одной транзакции: нет подключённого
     * доступа — `CLIENT_NOT_FOUND`; иначе отмечает активность доступа в [accesses].
     */
    private suspend fun <T> RoutingCall.profile(
        orgId: OrgId,
        clientId: ClientId,
        body: suspend context(ClientProfileContext, Transaction) () -> T,
    ): T =
        context(clientAccountContext()) {
            db.transaction {
                context(ClientProfileContexts.profile(orgId, clientId)) {
                    body().also { accesses.touch(Clock.System.now()) }
                }
            }
        }
}
