package org.athletica.crm.domain.org

import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.toOrgId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.toCurrency
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asUuid

class DbOrganizations : Organizations {
    context(ctx: RequestContext, tr: Transaction)
    override suspend fun current(): Organization =
        tr
            .sql("SELECT id, name, timezone, currency FROM organizations WHERE id = :orgId")
            .bind("orgId", ctx.orgId)
            .firstOrNull { row ->
                DbOrganization(
                    id = row.asUuid("id").toOrgId(),
                    name = row.asString("name"),
                    timezone = row.asString("timezone"),
                    currency = row.asString("currency").trim().toCurrency(),
                )
            } ?: throw CommonDomainError("ORG_NOT_FOUND", Messages.OrgNotFound.localize())
}
