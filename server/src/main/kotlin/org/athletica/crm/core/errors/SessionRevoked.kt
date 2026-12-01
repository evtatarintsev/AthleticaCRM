package org.athletica.crm.core.errors

/** Сессия токена завершена или не существует: запрос отклоняется с HTTP 401, как при недействительном токене. */
class SessionRevoked : AppError("SESSION_REVOKED", "Session is revoked")
