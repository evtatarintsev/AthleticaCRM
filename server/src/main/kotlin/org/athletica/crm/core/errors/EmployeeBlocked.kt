package org.athletica.crm.core.errors

/** Запрос от заблокированного сотрудника: маршрут отвечает HTTP 401, как при недействительном токене. */
class EmployeeBlocked : AppError("EMPLOYEE_BLOCKED", "Employee is blocked")
