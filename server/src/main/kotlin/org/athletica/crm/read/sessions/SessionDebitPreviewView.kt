package org.athletica.crm.read.sessions

import org.athletica.crm.api.generated.models.SessionDebitPreviewResponse
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.SessionId
import org.athletica.crm.storage.Transaction
import kotlin.time.Instant

/**
 * Read-проекция списаний абонементов для участников занятия: для проведённого — фактическое
 * списание, для запланированного — абонемент, который подберётся при проведении. Правило подбора —
 * то же, что у списания (`MembershipCandidateSql`).
 */
interface SessionDebitPreviewView {
    /**
     * Списания участников занятия [sessionId]; «сегодня» — дата момента [now] в поясе организации.
     * Ошибка, если занятие не найдено в организации.
     */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun preview(sessionId: SessionId, now: Instant): SessionDebitPreviewResponse
}
