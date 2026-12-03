package org.athletica.crm.domain.org

import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.storage.Transaction

class DbOrganization(
    override val id: OrgId,
    override val name: String,
    override val timezone: String,
    override val currency: Currency,
) : Organization {
    context(ctx: RequestContext)
    override suspend fun withNew(newName: NonBlankName, newTimezone: String) = DbOrganization(id, newName.value, newTimezone, currency)

    context(ctx: RequestContext, tr: Transaction)
    override suspend fun save() {
        tr
            .sql("UPDATE organizations SET name = :name, timezone = :timezone WHERE id = :id")
            .bind("id", id)
            .bind("name", name)
            .bind("timezone", timezone)
            .onViolation("ck_organizations_timezone") { CommonDomainError("INVALID_TIMEZONE", "Неизвестный часовой пояс") }
            .execute()
    }
}
