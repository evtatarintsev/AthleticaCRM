package org.athletica.crm.domain.auth

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.storage.Transaction

interface Users {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun new(login: String, password: String): User
}
