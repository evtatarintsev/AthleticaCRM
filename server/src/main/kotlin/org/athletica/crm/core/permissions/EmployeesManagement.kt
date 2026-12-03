package org.athletica.crm.core.permissions

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.ensure
import org.athletica.crm.i18n.LocalizationKey

/**
 * Проверяет, что сотрудник из [ctx] — владелец организации: только он управляет сотрудниками,
 * их ролями, доступом и сессиями; иначе ошибка `PERMISSION_DENIED`.
 */
context(ctx: EmployeeRequestContext)
fun requireManageEmployees() {
    ensure(ctx.employee.isOwner) {
        CommonDomainError("PERMISSION_DENIED", EmployeesManageDenied.localize())
    }
}

private object EmployeesManageDenied : LocalizationKey {
    override val ru = "Управлять сотрудниками может только владелец организации"
    override val en = "Only the organization owner can manage employees"
}
