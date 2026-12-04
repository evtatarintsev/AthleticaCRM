package org.athletica.crm.core.permissions

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.i18n.LocalizationKey

/**
 * Проверяет у сотрудника из [ctx] право [UserPermission.CAN_MANAGE_ORG_BALANCE]: только с ним видят
 * баланс организации и пополняют его (у владельца право есть всегда); иначе ошибка `PERMISSION_DENIED`.
 */
context(ctx: EmployeeRequestContext)
fun requireOrgBalanceAccess() {
    ensure(ctx.hasPermission(UserPermission.CAN_MANAGE_ORG_BALANCE)) {
        CommonDomainError("PERMISSION_DENIED", OrgBalanceAccessDenied.localize())
    }
}

private object OrgBalanceAccessDenied : LocalizationKey {
    override val ru = "Недостаточно прав для баланса организации"
    override val en = "You do not have permission to manage the organization balance"
}
