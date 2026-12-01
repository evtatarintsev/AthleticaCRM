package org.athletica.crm.core.permissions

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.i18n.Messages

/** Проверяет у сотрудника из [ctx] право `CAN_MANAGE_CLIENT_APP`; иначе ошибка `PERMISSION_DENIED`. */
context(ctx: EmployeeRequestContext)
fun requireManageClientApp() {
    ensure(ctx.hasPermission(UserPermission.CAN_MANAGE_CLIENT_APP)) {
        CommonDomainError("PERMISSION_DENIED", Messages.ClientAppManageDenied.localize())
    }
}
