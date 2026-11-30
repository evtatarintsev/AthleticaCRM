package org.athletica.crm.usecases.clientapp

import arrow.core.raise.context.Raise
import org.athletica.crm.core.SystemContexts
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.toEmployeeId
import org.athletica.crm.core.entityids.toOrgId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.clientapp.codes.CodeChannel
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.domain.notifications.ClientAppLoginSuspended
import org.athletica.crm.domain.notifications.Notifications
import org.athletica.crm.domain.orgbalance.OrgBalances
import org.athletica.crm.i18n.Messages
import org.athletica.crm.storage.Transaction
import org.athletica.crm.storage.asBoolean
import org.athletica.crm.storage.asUuid
import kotlin.uuid.Uuid

/**
 * Цены подтверждения входа в рублях и порог долга из `clientApp.verification` в `application.conf`.
 * Порог строго больше нуля: при пороге 0 новая организация с балансом 0 не смогла бы включить кабинет,
 * поэтому сервер с таким порогом не стартует.
 */
data class VerificationPrices(
    /** Себестоимость и наценка кода в Telegram. */
    val telegram: Money,
    /** Себестоимость и наценка подтверждённого звонка. */
    val call: Money,
    /** Порог долга: организация с балансом не выше минус порога за вход не платит. */
    val debtThreshold: Money,
) {
    init {
        require(listOf(telegram, call, debtThreshold).all { it.currency == Currency.RUB }) { "Цены подтверждения входа задаются в рублях" }
        require(!telegram.isNegative && !call.isNegative) { "Цена подтверждения входа не может быть отрицательной" }
        require(debtThreshold.isPositive) { "clientApp.verification.debtThreshold должен быть больше нуля" }
    }

    /** Цена способа [channel]. */
    fun of(channel: CodeChannel): Money =
        when (channel) {
            CodeChannel.TELEGRAM -> telegram
            CodeChannel.CALL -> call
        }
}

/**
 * Оплата подтверждений входа в кабинет клиента организациями: выбор плательщика и списание с его баланса.
 * Платит организация с включённым кабинетом и валютой рубль, где у номера доступ `приглашён` или `подключён`
 * (клиент не в архиве, номер в контактах), а баланс выше минус порога долга; из подходящих —
 * с самым свежим приглашением номера. Когда списание доводит долг до порога, владельцу уходит уведомление.
 */
class VerificationBilling(
    private val balances: OrgBalances,
    private val notifications: Notifications,
    private val prices: VerificationPrices,
) {
    /** Организация, которая платит за подтверждение входа номера [phone]; `null` — платить некому. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun payer(phone: PhoneDigits): OrgId? =
        tr.sql(
            """
            SELECT a.org_id
            $ELIGIBLE_ACCESS
            WHERE $ELIGIBLE_WHERE AND o.currency = 'RUB' AND ${balanceSum("a.org_id")} > -:threshold
            GROUP BY a.org_id
            ORDER BY max(a.invited_at) DESC, a.org_id
            LIMIT 1
            """.trimIndent(),
        )
            .bind("phone", phone.value)
            .bind("threshold", prices.debtThreshold)
            .firstOrNull { it.asUuid("org_id").toOrgId() }

    /** Есть ли у номера [phone] доступ `приглашён` или `подключён` в организации с включённым кабинетом, независимо от баланса. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun accessible(phone: PhoneDigits): Boolean =
        tr.sql("SELECT EXISTS (SELECT 1 $ELIGIBLE_ACCESS WHERE $ELIGIBLE_WHERE) AS found")
            .bind("phone", phone.value)
            .firstOrNull { it.asBoolean("found") } ?: false

    /** Выше ли баланс организации [orgId] минус порога долга: только тогда её клиенты могут входить в кабинет. */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun solvent(orgId: OrgId): Boolean =
        tr.sql("SELECT ${balanceSum(":orgId")} > -:threshold AS solvent")
            .bind("orgId", orgId)
            .bind("threshold", prices.debtThreshold)
            .firstOrNull { it.asBoolean("solvent") } ?: false

    /**
     * Списывает с организации [orgId] цену подтверждения способом [channel] за попытку [codeId]. Повторный вызов
     * для той же попытки ничего не делает: плательщик записывается в `charged_org_id` один раз. При нулевой цене
     * операции в журнале нет. Если баланс до списания был выше минус порога, а после — нет, владельцу уходит
     * [ClientAppLoginSuspended].
     */
    context(tr: Transaction, raise: Raise<AppError>)
    suspend fun charge(codeId: Uuid, orgId: OrgId, channel: CodeChannel) {
        val claimed =
            tr.sql("UPDATE client_app_codes SET charged_org_id = :orgId WHERE id = :id AND charged_org_id IS NULL")
                .bind("orgId", orgId)
                .bind("id", codeId)
                .execute()
        val price = prices.of(channel)
        if (claimed == 0L || price.isZero) {
            return
        }
        context(SystemContexts.forOrg(orgId)) {
            val after = balances.current().charge(price, description(channel)).totalAmount
            val limit = -prices.debtThreshold
            if (after + price > limit && after <= limit) {
                notifications.new(ClientAppLoginSuspended, owners(orgId)).save()
            }
        }
    }

    /** Владельцы организации [orgId]. */
    context(tr: Transaction, raise: Raise<AppError>)
    private suspend fun owners(orgId: OrgId) =
        tr.sql("SELECT id FROM employees WHERE org_id = :orgId AND is_owner")
            .bind("orgId", orgId)
            .list { it.asUuid("id").toEmployeeId() }

    /** Описание операции в журнале баланса для способа [channel]. */
    private fun description(channel: CodeChannel): String =
        when (channel) {
            CodeChannel.TELEGRAM -> Messages.LoginVerificationTelegramCharge
            CodeChannel.CALL -> Messages.LoginVerificationCallCharge
        }.ru

    private companion object {
        /** Доступы номера в организациях с включённым кабинетом. */
        const val ELIGIBLE_ACCESS = """
            FROM client_app_access a
            JOIN organizations o ON o.id = a.org_id AND o.client_app_enabled
            JOIN clients c ON c.id = a.client_id AND c.org_id = a.org_id AND c.state = 'ACTIVE'
        """

        /** Условие на доступы [ELIGIBLE_ACCESS]: номер запроса, статус и номер всё ещё в контактах. */
        const val ELIGIBLE_WHERE = """
            a.phone_digits = :phone AND a.status IN ('INVITED', 'CONNECTED')
            AND EXISTS (
                SELECT 1 FROM client_contacts cc
                WHERE cc.org_id = a.org_id AND cc.client_id = a.client_id AND cc.type = 'PHONE'
                  AND normalized_phone(cc.value) = a.phone_digits
            )
        """

        /**
         * Баланс организации из выражения [org] суммой журнала: `balance_after` последней строки бывает неверен
         * у записей, сделанных до блокировки журнала.
         */
        fun balanceSum(org: String) = "COALESCE((SELECT SUM(j.amount) FROM org_balance_journal j WHERE j.org_id = $org), 0)"
    }
}
