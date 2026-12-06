package org.athletica.crm.domain.enrollments

import kotlinx.datetime.LocalDate
import kotlinx.datetime.toJavaLocalDate
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EnrollmentId
import org.athletica.crm.core.entityids.GroupId
import org.athletica.crm.core.entityids.toClientId
import org.athletica.crm.core.entityids.toEnrollmentId
import org.athletica.crm.core.entityids.toGroupId
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asInstant
import org.athletica.crm.storage.asInstantOrNull
import org.athletica.crm.storage.asUuid
import kotlin.time.Clock

/** Реализация [Enrollments] с доступом к PostgreSQL через R2DBC; моменты записи в группу и выхода из неё — по [clock]. */
class DbEnrollments(private val clock: Clock) : Enrollments {
    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun add(groupId: GroupId, clientIds: List<ClientId>) {
        verifyGroupOwnership(groupId)

        clientIds.forEach { clientId ->
            verifyClientOwnership(clientId)
            tr
                .sql(
                    """
                    INSERT INTO enrollments (group_id, client_id, enrolled_at)
                    VALUES (:groupId, :clientId, :now)
                    ON CONFLICT (client_id, group_id) WHERE left_at IS NULL DO NOTHING
                    """.trimIndent(),
                )
                .bind("groupId", groupId)
                .bind("clientId", clientId)
                .bind("now", clock.now())
                .onViolation("enrollments_client_id_fkey") { CommonDomainError("CLIENT_NOT_FOUND", Messages.ClientNotFound.localize()) }
                .execute()
        }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun remove(groupId: GroupId, clientIds: List<ClientId>) {
        verifyGroupOwnership(groupId)

        clientIds.forEach { clientId ->
            tr
                .sql(
                    """
                    UPDATE enrollments
                    SET left_at = :now
                    WHERE group_id = :groupId AND client_id = :clientId AND left_at IS NULL
                    """.trimIndent(),
                )
                .bind("groupId", groupId)
                .bind("clientId", clientId)
                .bind("now", clock.now())
                .execute()
        }
    }

    context(ctx: EmployeeRequestContext, tr: Transaction)
    override suspend fun activeIn(
        groupId: GroupId,
        from: LocalDate,
        to: LocalDate,
    ): List<Enrollment> =
        tr
            .sql(
                """
                SELECT id, group_id, client_id, enrolled_at, left_at
                FROM enrollments
                WHERE group_id = :groupId
                  AND enrolled_at::date <= :to
                  AND (left_at IS NULL OR left_at::date >= :from)
                ORDER BY enrolled_at
                """.trimIndent(),
            )
            .bind("groupId", groupId)
            .bind("to", to.toJavaLocalDate())
            .bind("from", from.toJavaLocalDate())
            .list { row ->
                Enrollment(
                    id = row.asUuid("id").toEnrollmentId(),
                    groupId = row.asUuid("group_id").toGroupId(),
                    clientId = row.asUuid("client_id").toClientId(),
                    enrolledAt = row.asInstant("enrolled_at"),
                    leftAt = row.asInstantOrNull("left_at"),
                )
            }

    /** Проверяет, что клиент [clientId] принадлежит организации из контекста: FK на `clients` организацию не видит. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    private suspend fun verifyClientOwnership(clientId: ClientId) {
        tr
            .sql("SELECT 1 FROM clients WHERE id = :clientId AND org_id = :orgId")
            .bind("clientId", clientId)
            .bind("orgId", ctx.orgId)
            .firstOrNull { 1 }
            ?: throw CommonDomainError("CLIENT_NOT_FOUND", Messages.ClientNotFound.localize())
    }

    /** Проверяет, что группа [groupId] принадлежит организации из контекста. */
    context(ctx: EmployeeRequestContext, tr: Transaction)
    private suspend fun verifyGroupOwnership(groupId: GroupId) {
        tr
            .sql("SELECT id FROM groups WHERE id = :groupId AND org_id = :orgId")
            .bind("groupId", groupId)
            .bind("orgId", ctx.orgId)
            .firstOrNull { _ -> EnrollmentId.new() }
            ?: throw CommonDomainError("GROUP_NOT_FOUND", Messages.GroupNotFound.localize())
    }
}
