package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.serialization.json.Json
import org.athletica.crm.api.generated.UserDisplaySettingsApi
import org.athletica.crm.api.generated.models.DisplaySettings
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.domain.settings.UserDisplaySettings
import org.athletica.crm.storage.Database

/** Реализация [UserDisplaySettingsApi]: настройки отображения пользователя. */
context(db: Database)
fun displaySettingsApi(userSettings: UserDisplaySettings): UserDisplaySettingsApi =
    object : UserDisplaySettingsApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun get(call: RoutingCall): DisplaySettings = db.transaction { userSettings.get().toDisplaySettings() }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: DisplaySettings): DisplaySettings =
            db.transaction {
                userSettings.save(Json.encodeToString(body))
                userSettings.get().toDisplaySettings()
            }
    }

/** Схема настроек из сохранённого JSON-документа; без документа — настройки по умолчанию. */
private fun String?.toDisplaySettings(): DisplaySettings = this?.let { Json.decodeFromString<DisplaySettings>(it) } ?: DisplaySettings()
