package org.athletica.crm.assistant

import io.ktor.server.routing.RoutingCall
import org.athletica.crm.api.generated.AssistantApi
import org.athletica.crm.api.generated.models.AssistantConfirmRequest
import org.athletica.crm.api.generated.models.AssistantConfirmResponse
import org.athletica.crm.api.generated.models.AssistantDialogResponse
import org.athletica.crm.api.generated.models.AssistantImportConfirmRequest
import org.athletica.crm.api.generated.models.AssistantImportConfirmResponse
import org.athletica.crm.api.generated.models.AssistantSendRequest
import org.athletica.crm.api.generated.models.AssistantSettingsRequest
import org.athletica.crm.api.generated.models.AssistantSettingsResponse
import org.athletica.crm.api.generated.models.AssistantStatusResponse
import org.athletica.crm.core.EmployeeRequestContext

/** Реализация [AssistantApi]: аутентифицированный API помощника; вся прикладная логика остаётся в его модуле. */
fun assistantApi(assistant: AssistantService): AssistantApi =
    object : AssistantApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun status(call: RoutingCall): AssistantStatusResponse = assistant.status()

        context(ctx: EmployeeRequestContext)
        override suspend fun settings(call: RoutingCall): AssistantSettingsResponse = assistant.settings()

        context(ctx: EmployeeRequestContext)
        override suspend fun settingsUpdate(call: RoutingCall, body: AssistantSettingsRequest): AssistantSettingsResponse = assistant.updateSettings(body)

        context(ctx: EmployeeRequestContext)
        override suspend fun dialogsCurrent(call: RoutingCall): AssistantDialogResponse = assistant.current()

        context(ctx: EmployeeRequestContext)
        override suspend fun dialogsCreate(call: RoutingCall): AssistantDialogResponse = assistant.create()

        context(ctx: EmployeeRequestContext)
        override suspend fun messagesSend(call: RoutingCall, body: AssistantSendRequest): AssistantDialogResponse = assistant.send(body.dialogId, body.text, body.attachments)

        context(ctx: EmployeeRequestContext)
        override suspend fun draftsConfirm(call: RoutingCall, body: AssistantConfirmRequest): AssistantConfirmResponse = AssistantConfirmResponse(assistant.confirm(body.clientId).clientId)

        context(ctx: EmployeeRequestContext)
        override suspend fun importsConfirm(call: RoutingCall, body: AssistantImportConfirmRequest): AssistantImportConfirmResponse = AssistantImportConfirmResponse(assistant.confirmImport(body.draftId).created)
    }
