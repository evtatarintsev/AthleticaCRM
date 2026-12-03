package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.ClientAppAdminApi
import org.athletica.crm.api.generated.models.ClientAppBulkInviteRequest
import org.athletica.crm.api.generated.models.ClientAppBulkInviteResponse
import org.athletica.crm.api.generated.models.ClientAppClientAccessResponse
import org.athletica.crm.api.generated.models.ClientAppClientRequest
import org.athletica.crm.api.generated.models.ClientAppInvitePreviewResponse
import org.athletica.crm.api.generated.models.ClientAppInviteResponse
import org.athletica.crm.api.generated.models.ClientAppPhoneAccessSchema
import org.athletica.crm.api.generated.models.ClientAppPhoneRequest
import org.athletica.crm.api.generated.models.ClientAppSettingsResponse
import org.athletica.crm.api.generated.models.SetClientAppEnabledRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.permissions.requireManageClientApp
import org.athletica.crm.domain.clientapp.ClientAppAccess
import org.athletica.crm.domain.clientapp.ClientAppAccesses
import org.athletica.crm.domain.clientapp.ClientAppSettings
import org.athletica.crm.domain.clientapp.InvitedClientAppAccess
import org.athletica.crm.domain.clientapp.StoredClientAppAccess
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.i18n.Messages
import org.athletica.crm.read.ReadViews
import org.athletica.crm.storage.Database
import org.athletica.crm.storage.Transaction
import org.athletica.crm.usecases.clientapp.ClientAppAdmin

/**
 * Реализация [ClientAppAdminApi]: управление клиентским кабинетом для сотрудников. Настройки и массовое
 * приглашение требуют права `CAN_MANAGE_CLIENT_APP`, блок карточки клиента и действия с номером — любой
 * сотрудник организации.
 */
context(db: Database)
fun clientAppAdminApi(
    admin: ClientAppAdmin,
    settings: ClientAppSettings,
    accesses: ClientAppAccesses,
    views: ReadViews,
): ClientAppAdminApi =
    object : ClientAppAdminApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun settings(call: RoutingCall): ClientAppSettingsResponse {
            requireManageClientApp()
            return db.transaction { settingsResponse(admin, settings) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun setEnabled(call: RoutingCall, body: SetClientAppEnabledRequest): ClientAppSettingsResponse =
            db.transaction {
                admin.setEnabled(body.enabled)
                settingsResponse(admin, settings)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun invitePreview(call: RoutingCall, body: ClientAppBulkInviteRequest): ClientAppInvitePreviewResponse {
            requireManageClientApp()
            return db.transaction { views.clientAppInvitePreview.preview(body.groupIds) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun bulkInvite(call: RoutingCall, body: ClientAppBulkInviteRequest): ClientAppBulkInviteResponse =
            db.transaction {
                val result = admin.bulkInvite(body.groupIds)
                ClientAppBulkInviteResponse(result.invited, result.notified)
            }

        context(ctx: EmployeeRequestContext)
        override suspend fun client(call: RoutingCall, clientId: ClientId): ClientAppClientAccessResponse = db.transaction { ClientAppClientAccessResponse(settings.enabled(), accesses.byClient(clientId).map { it.toSchema() }) }

        context(ctx: EmployeeRequestContext)
        override suspend fun invite(call: RoutingCall, body: ClientAppClientRequest): ClientAppInviteResponse = db.transaction { ClientAppInviteResponse(admin.invite(body.clientId)) }

        context(ctx: EmployeeRequestContext)
        override suspend fun remind(call: RoutingCall, body: ClientAppPhoneRequest): ClientAppInviteResponse = db.transaction { ClientAppInviteResponse(admin.remind(body.clientId, phone(body.phone))) }

        context(ctx: EmployeeRequestContext)
        override suspend fun disable(call: RoutingCall, body: ClientAppPhoneRequest) {
            db.transaction { admin.disable(body.clientId, phone(body.phone)) }
        }
    }

/** Настройки кабинета организации запроса. */
context(ctx: EmployeeRequestContext, tr: Transaction)
private suspend fun settingsResponse(
    admin: ClientAppAdmin,
    settings: ClientAppSettings,
) = ClientAppSettingsResponse(settings.enabled(), admin.loginSuspended())

/** Номер из запроса; не номер — `INVALID_PHONE`. */
context(ctx: EmployeeRequestContext)
private fun phone(value: String): PhoneDigits = PhoneDigits.from(value) ?: throw CommonDomainError("INVALID_PHONE", Messages.ClientAppInvalidPhone.localize())

/** Доступ номера для карточки клиента. */
private fun ClientAppAccess.toSchema(): ClientAppPhoneAccessSchema {
    val stored = this as? StoredClientAppAccess
    return ClientAppPhoneAccessSchema(
        phone = phone.value,
        status = status,
        invitedAt = stored?.invitedAt,
        inviteChannel = stored?.inviteChannel,
        statusChangedAt = stored?.statusChangedAt,
        lastSeenAt = stored?.lastSeenAt,
        remindAvailableAt = (this as? InvitedClientAppAccess)?.remindAvailableAt,
    )
}
