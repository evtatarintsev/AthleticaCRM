package org.athletica.crm.domain.orgbalance

import arrow.core.raise.context.Raise
import arrow.core.raise.context.ensure
import org.athletica.crm.core.AdminRequestContext
import org.athletica.crm.core.RequestContext
import org.athletica.crm.core.SystemRequestContext
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.orgbalance.OrgBalanceOperationType
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asMoney
import kotlin.uuid.Uuid

/** Реализация [OrgBalance] с поддержкой записи через [adjust], [replenish] и [charge]. */
data class DbOrgBalance(
    override val totalAmount: Money,
    override val history: List<OrgBalanceEntry>,
) : OrgBalance {
    context(ctx: AdminRequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun adjust(amount: Money, description: String): OrgBalance {
        ensure(amount.currency == ctx.currency) {
            CommonDomainError("BALANCE_CURRENCY_MISMATCH", Messages.BalanceCurrencyMismatch.localize())
        }
        ensure(!amount.isZero) {
            CommonDomainError("BALANCE_AMOUNT_ZERO", Messages.BalanceAmountZero.localize())
        }
        ensure(description.isNotBlank()) {
            CommonDomainError("BALANCE_DESCRIPTION_REQUIRED", Messages.BalanceNoteRequired.localize())
        }
        val operationType = if (amount.isPositive) OrgBalanceOperationType.ADMIN_CREDIT else OrgBalanceOperationType.ADMIN_DEBIT
        return DbOrgBalance(journaled(amount, operationType, description), history)
    }

    context(ctx: SystemRequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun replenish(amount: Money, description: String): OrgBalance {
        ensure(amount.currency == ctx.currency) {
            CommonDomainError("BALANCE_CURRENCY_MISMATCH", Messages.BalanceCurrencyMismatch.localize())
        }
        ensure(amount.isPositive) {
            CommonDomainError("BALANCE_AMOUNT_NOT_POSITIVE", "Сумма пополнения должна быть положительной")
        }
        ensure(description.isNotBlank()) {
            CommonDomainError("BALANCE_DESCRIPTION_REQUIRED", Messages.BalanceNoteRequired.localize())
        }
        return DbOrgBalance(journaled(amount, OrgBalanceOperationType.REPLENISHMENT, description), history)
    }

    context(ctx: SystemRequestContext, tr: Transaction, raise: Raise<AppError>)
    override suspend fun charge(amount: Money, description: String): OrgBalance {
        ensure(amount.currency == ctx.currency) {
            CommonDomainError("BALANCE_CURRENCY_MISMATCH", Messages.BalanceCurrencyMismatch.localize())
        }
        ensure(amount.isPositive) {
            CommonDomainError("BALANCE_AMOUNT_NOT_POSITIVE", "Сумма списания должна быть положительной")
        }
        return DbOrgBalance(journaled(-amount, OrgBalanceOperationType.LOGIN_VERIFICATION, description), history)
    }

    /**
     * Пишет в журнал операцию [amount] типа [type] с описанием [description] и возвращает баланс после неё.
     * Записи одной организации идут по очереди под `pg_advisory_xact_lock`, поэтому `balance_after`
     * каждой записи учитывает все предыдущие, даже параллельные.
     */
    context(ctx: RequestContext, tr: Transaction, raise: Raise<AppError>)
    private suspend fun journaled(amount: Money, type: OrgBalanceOperationType, description: String): Money {
        tr.sql("SELECT pg_advisory_xact_lock(hashtext('org_balance'), hashtext(:orgId::text))").bind("orgId", ctx.orgId).firstOrNull { true }
        return checkNotNull(
            tr
                .sql(
                    """
                    INSERT INTO org_balance_journal
                        (id, org_id, amount, balance_after, operation_type, description)
                    VALUES (
                        :id, :orgId, :amount,
                        COALESCE((SELECT SUM(j.amount) FROM org_balance_journal j WHERE j.org_id = :orgId), 0) + :amount,
                        :operationType::org_balance_operation_type, :description
                    )
                    RETURNING balance_after
                    """.trimIndent(),
                )
                .bind("id", Uuid.generateV7())
                .bind("orgId", ctx.orgId)
                .bind("amount", amount)
                .bind("operationType", type.code)
                .bind("description", description)
                .firstOrNull { it.asMoney("balance_after", ctx.currency) },
        )
    }
}
