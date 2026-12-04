package org.athletica.crm.domain.discipline

import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.NonBlankName
import org.athletica.crm.core.entityids.DisciplineId
import org.athletica.crm.storage.Transaction

/** Дисциплина (вид спорта). */
interface Discipline {
    /** Идентификатор дисциплины. */
    val id: DisciplineId

    /** Название дисциплины. */
    val name: String

    /** Сохраняет дисциплину: INSERT при создании либо UPDATE существующей. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun save()

    /** Удаляет дисциплину. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    suspend fun delete()

    /** Возвращает копию с новым именем (без записи в БД). */
    fun withNew(name: NonBlankName): Discipline
}
