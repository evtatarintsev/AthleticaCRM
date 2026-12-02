package org.athletica.crm.assistant

import org.athletica.crm.api.generated.models.AssistantConfirmRequest
import org.athletica.crm.api.generated.models.AssistantConfirmResponse
import org.athletica.crm.api.generated.models.AssistantDialogResponse
import org.athletica.crm.api.generated.models.AssistantImportConfirmRequest
import org.athletica.crm.api.generated.models.AssistantImportConfirmResponse
import org.athletica.crm.api.generated.models.AssistantSendRequest
import org.athletica.crm.api.generated.models.AssistantSettingsRequest
import org.athletica.crm.api.generated.models.AssistantSettingsResponse
import org.athletica.crm.api.generated.models.AssistantStatusResponse
import org.athletica.crm.routes.RouteWithContext

/** Аутентифицированный API помощника; вся прикладная логика остаётся в его модуле. */
fun RouteWithContext.assistantRoutes(assistant: AssistantService) {
    get<Unit, AssistantStatusResponse>("/assistant/status") { assistant.status() }
    get<Unit, AssistantSettingsResponse>("/assistant/settings") { assistant.settings() }
    post<AssistantSettingsRequest, AssistantSettingsResponse>("/assistant/settings/update") { assistant.updateSettings(it) }
    get<Unit, AssistantDialogResponse>("/assistant/dialogs/current") { assistant.current() }
    post<Unit, AssistantDialogResponse>("/assistant/dialogs/create") { assistant.create() }
    post<AssistantSendRequest, AssistantDialogResponse>("/assistant/messages/send") { assistant.send(it.dialogId, it.text, it.attachments) }
    post<AssistantConfirmRequest, AssistantConfirmResponse>("/assistant/drafts/confirm") { AssistantConfirmResponse(assistant.confirm(it.clientId).clientId) }
    post<AssistantImportConfirmRequest, AssistantImportConfirmResponse>("/assistant/imports/confirm") { AssistantImportConfirmResponse(assistant.confirmImport(it.draftId).created) }
}
