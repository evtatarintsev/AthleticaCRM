package org.athletica.crm.domain.orgbalance

import org.athletica.crm.core.RequestContext
import org.athletica.crm.storage.Transaction

interface OrgBalances {
    context(ctx: RequestContext, tr: Transaction)
    suspend fun current(): OrgBalance
}
