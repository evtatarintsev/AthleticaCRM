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
import org.athletica.crm.core.ClientAccountContext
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
 * данных из [config] доступна без токена. «Сейчас» для данных профиля — из [clock].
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
    private val clock: Clock,
) : ClientAppApi {
    context(ctx: ClientAccountContext)
    override suspend fun invitations(call: RoutingCall): ClientAppInvitationsResponse = db.transaction { views.clientAppInvitations.invitations() }

    context(ctx: ClientAccountContext)
    override suspend fun connect(
        call: RoutingCall,
        body: ClientAppInvitationRequest,
    ) {
        connections.connect(body.orgId)
    }

    context(ctx: ClientAccountContext)
    override suspend fun notMe(
        call: RoutingCall,
        body: ClientAppInvitationRequest,
    ) {
        connections.notMe(body.orgId)
    }

    context(ctx: ClientAccountContext)
    override suspend fun profiles(call: RoutingCall): ClientAppProfilesResponse = db.transaction { views.clientAppProfiles.profiles() }

    override suspend fun privacyPolicy(call: RoutingCall): ClientAppDocumentResponse = ClientAppDocumentResponse(config.privacyPolicy)

    context(ctx: ClientAccountContext)
    override suspend fun home(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppHomeResponse = profile(orgId, clientId) { views.clientAppHome.home() }

    context(ctx: ClientAccountContext)
    override suspend fun balance(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppBalanceResponse = profile(orgId, clientId) { views.clientAppBalance.balance() }

    context(ctx: ClientAccountContext)
    override suspend fun memberships(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppMembershipsResponse = profile(orgId, clientId) { views.clientAppMemberships.memberships(ClientAppMembershipsQuery(clock.now())) }

    context(ctx: ClientAccountContext)
    override suspend fun schedule(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
        weekOf: LocalDate?,
    ): ClientAppScheduleResponse = profile(orgId, clientId) { views.clientAppSchedule.schedule(ClientAppScheduleQuery(weekOf, clock.now())) }

    context(ctx: ClientAccountContext)
    override suspend fun visits(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
        monthOf: LocalDate?,
    ): ClientAppVisitsResponse = profile(orgId, clientId) { views.clientAppVisits.visits(ClientAppVisitsQuery(monthOf, clock.now())) }

    context(ctx: ClientAccountContext)
    override suspend fun medicalCertificate(
        call: RoutingCall,
        orgId: OrgId,
        clientId: ClientId,
    ): ClientAppMedicalCertificateResponse =
        profile(orgId, clientId) {
            ClientAppMedicalCertificateResponse(views.clientAppMedicalCertificate.certificate(clock.now())?.toSchema(minio))
        }

    context(ctx: ClientAccountContext)
    override suspend fun medicalCertificateUpload(call: RoutingCall) {
        val upload = call.medicalCertificateUpload(ctx.lang)
        val profile = db.transaction { ClientProfileContexts.profile(upload.orgId, upload.clientId) }
        context(profile) {
            certificates.upload(upload.bytes, upload.originalName, upload.contentType)
            db.transaction { accesses.touch(clock.now()) }
        }
    }

    context(ctx: ClientAccountContext)
    override suspend fun absenceNoticesCreate(
        call: RoutingCall,
        body: ClientAppAbsenceNoticeRequest,
    ) {
        profile(body.orgId, body.clientId) { notices.notify(body.sessionId, clock.now()) }
    }

    context(ctx: ClientAccountContext)
    override suspend fun absenceNoticesCancel(
        call: RoutingCall,
        body: ClientAppAbsenceNoticeRequest,
    ) {
        profile(body.orgId, body.clientId) { notices.cancel(body.sessionId, clock.now()) }
    }

    /**
     * Результат [body] над профилем [orgId]/[clientId] аккаунта запроса: нет подключённого доступа —
     * `CLIENT_NOT_FOUND`; после успешного [body] отмечает активность доступа в [accesses] отдельной транзакцией.
     */
    context(ctx: ClientAccountContext)
    private suspend fun <T> profile(
        orgId: OrgId,
        clientId: ClientId,
        body: suspend context(ClientProfileContext, Transaction) () -> T,
    ): T {
        val (profile, result) =
            db.transaction {
                val profile = ClientProfileContexts.profile(orgId, clientId)
                profile to context(profile) { body() }
            }
        context(profile) { db.transaction { accesses.touch(clock.now()) } }
        return result
    }
}
