package org.athletica.crm.api.schemas.clientapp

import kotlinx.serialization.Serializable
import org.athletica.crm.api.schemas.auth.DevicePlatform
import org.athletica.crm.core.entityids.ClientAppSessionId
import kotlin.time.Instant

/**
 * Сеанс аккаунта [id] — браузер [browser] с мажорной версией на системе [os] (`null` — не распознано),
 * платформа для значка [platform], IP последнего обращения [ip]: вход [createdAt], последняя активность
 * [lastSeenAt]; [current] — сеанс, из которого сделан запрос.
 */
@Serializable
data class ClientAppSessionSchema(
    val id: ClientAppSessionId,
    val browser: String?,
    val os: String?,
    val platform: DevicePlatform,
    val ip: String?,
    val createdAt: Instant,
    val lastSeenAt: Instant,
    val current: Boolean,
)

/** Сеансы аккаунта [sessions], от недавних к давним, и номер входа аккаунта цифрами [phone] (`79031234567`). */
@Serializable
data class ClientAppSessionsResponse(
    val sessions: List<ClientAppSessionSchema>,
    val phone: String,
)

/** Завершение сеанса [sessionId] другого устройства аккаунта. */
@Serializable
data class ClientAppTerminateSessionRequest(
    val sessionId: ClientAppSessionId,
)
