package org.athletica.crm.read.sessions

import org.athletica.crm.api.schemas.sessions.SessionDetailResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.storage.Transaction

fun interface SessionDetailView {
    /** Карточка занятия в текущей организации. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun detail(id: SessionId): SessionDetailResponse
}
