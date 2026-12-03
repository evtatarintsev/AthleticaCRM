package org.athletica.crm.routes

import io.ktor.server.routing.RoutingCall
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import org.athletica.crm.api.generated.ProfileApi
import org.athletica.crm.api.generated.models.AuthMeResponse
import org.athletica.crm.api.generated.models.BranchDetailResponse
import org.athletica.crm.api.generated.models.ChangePasswordRequest
import org.athletica.crm.api.generated.models.OrgInfo
import org.athletica.crm.api.generated.models.ResendEmailConfirmationResponse
import org.athletica.crm.api.generated.models.ResendEmailStatus
import org.athletica.crm.api.generated.models.UpdateMeRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.permissions.UserPermission
import org.athletica.crm.domain.auth.Auth
import org.athletica.crm.domain.auth.EmailVerifications
import org.athletica.crm.domain.auth.ResendResult
import org.athletica.crm.domain.org.Organizations
import org.athletica.crm.domain.orgbalance.OrgBalances
import org.athletica.crm.read.auth.profile
import org.athletica.crm.storage.Database

/**
 * Реализация [ProfileApi]: данные текущего пользователя, смена имени, аватара и пароля,
 * повторная отправка письма подтверждения. [demo] — признак демо-режима экземпляра, который
 * `/auth/me` сообщает клиенту.
 */
context(db: Database)
fun profileApi(
    auth: Auth,
    organizations: Organizations,
    orgBalances: OrgBalances,
    emailVerifications: EmailVerifications,
    demo: Boolean,
): ProfileApi =
    object : ProfileApi {
        context(ctx: EmployeeRequestContext)
        override suspend fun get(call: RoutingCall): AuthMeResponse {
            val user = profile()
            val info =
                db.transaction {
                    coroutineScope {
                        val balance =
                            async {
                                if (ctx.hasPermission(UserPermission.CAN_MANAGE_ORG_BALANCE)) {
                                    orgBalances.current().totalAmount
                                } else {
                                    null
                                }
                            }
                        val org = async { organizations.current() }
                        OrgInfo(org.await().name, balance.await(), org.await().timezone)
                    }
                }

            return AuthMeResponse(
                id = user.id,
                employeeId = user.employeeId,
                username = user.username,
                name = user.name,
                avatarId = user.avatarId,
                orgInfo = info,
                currentBranch = BranchDetailResponse(user.currentBranchId, user.currentBranchName),
                permissions = grantedPermissions().toList(),
                emailVerificationPending = db.transaction { emailVerifications.pending(user.id) },
                demo = demo,
                isOwner = ctx.employee.isOwner,
            )
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun update(call: RoutingCall, body: UpdateMeRequest) {
            db.transaction { auth.updateMe(body.name, body.avatarId) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun changePassword(call: RoutingCall, body: ChangePasswordRequest) {
            db.transaction { auth.changePassword(body.oldPassword, body.newPassword) }
        }

        context(ctx: EmployeeRequestContext)
        override suspend fun resendEmailConfirmation(call: RoutingCall): ResendEmailConfirmationResponse = db.transaction { emailVerifications.resend() }.toResponse()
    }

/** Права, эффективно выданные сотруднику из [ctx] (роли и точечные правки). */
context(ctx: EmployeeRequestContext)
private fun grantedPermissions(): Set<UserPermission> = UserPermission.entries.filterTo(mutableSetOf()) { ctx.hasPermission(it) }

/** Ответ API на итог повторной отправки письма подтверждения. */
private fun ResendResult.toResponse(): ResendEmailConfirmationResponse =
    when (this) {
        is ResendResult.Queued -> ResendEmailConfirmationResponse(ResendEmailStatus.QUEUED, retryAfterSeconds)
        ResendResult.AlreadyConfirmed -> ResendEmailConfirmationResponse(ResendEmailStatus.ALREADY_CONFIRMED, 0)
        is ResendResult.RateLimited -> ResendEmailConfirmationResponse(ResendEmailStatus.RATE_LIMITED, retryAfterSeconds)
    }
