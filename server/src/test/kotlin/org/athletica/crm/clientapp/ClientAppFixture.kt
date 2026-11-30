package org.athletica.crm.clientapp

import arrow.core.raise.context.Raise
import org.athletica.crm.TestPostgres
import org.athletica.crm.core.ClientAccountContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.clientapp.ClientAppAccessStatus
import org.athletica.crm.core.entityids.ClientAppAccountId
import org.athletica.crm.core.entityids.ClientAppSessionId
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.entityids.OrgId
import org.athletica.crm.core.entityids.UserId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.core.messaging.ChannelConfig
import org.athletica.crm.core.messaging.toJson
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.clientapp.codes.CallCheck
import org.athletica.crm.domain.clientapp.codes.CallCheckStart
import org.athletica.crm.domain.clientapp.codes.CallCheckStatus
import org.athletica.crm.domain.clientapp.codes.CodeDeliveryError
import org.athletica.crm.domain.clientapp.codes.VerificationCode
import org.athletica.crm.domain.clientapp.codes.VerificationCodeSender
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.domain.notifications.DbNotifications
import org.athletica.crm.domain.orgbalance.DbOrgBalances
import org.athletica.crm.usecases.clientapp.VerificationBilling
import org.athletica.crm.usecases.clientapp.VerificationPrices
import kotlin.time.Clock
import kotlin.time.Instant
import kotlin.uuid.Uuid

/** Данные кабинета клиента для тестов — прямыми SQL-вставками. */
object ClientAppFixture {
    /** Порог долга в тестах: 500 ₽. */
    val THRESHOLD = Money(500_00, Currency.RUB)

    /** Оплата входа с ценами [telegram] и [call] (по умолчанию бесплатно) и порогом [THRESHOLD]. */
    fun billing(
        telegram: Money = Money.zero(Currency.RUB),
        call: Money = Money.zero(Currency.RUB),
    ) = VerificationBilling(DbOrgBalances(), DbNotifications(), VerificationPrices(telegram, call, THRESHOLD))

    /** SMS-канал для тестов. */
    val SMS_CONFIG = ChannelConfig.SmsAeroSms(email = "sms@example.com", apiKey = "key", sign = "Club")

    /** Организация [name] с валютой [currency]; [cabinet] — кабинет включён, [sms] — включён SMS-канал для приглашений. */
    context(raise: Raise<AppError>)
    suspend fun org(
        name: String,
        cabinet: Boolean = true,
        sms: Boolean = false,
        currency: Currency = Currency.RUB,
    ): OrgId {
        val id = OrgId.new()
        TestPostgres.db.sql("INSERT INTO organizations (id, name, client_app_enabled, currency) VALUES (:id, :name, :cabinet, :currency)")
            .bind("id", id).bind("name", name).bind("cabinet", cabinet).bind("currency", currency.name).execute()
        if (sms) {
            TestPostgres.db.sql("INSERT INTO channel_integrations (id, org_id, name, config, enabled) VALUES (:cid, :id, 'SMS', :config::jsonb, true)")
                .bind("cid", Uuid.generateV7()).bind("id", id).bind("config", SMS_CONFIG.toJson()).execute()
        }
        return id
    }

    /** Административная операция на [amount] рублей (например `-500.00`) в журнале баланса организации [orgId]. */
    context(raise: Raise<AppError>)
    suspend fun balance(orgId: OrgId, amount: String) {
        TestPostgres.db.sql(
            """
            INSERT INTO org_balance_journal (org_id, amount, balance_after, operation_type, description)
            VALUES (:orgId, :amount::numeric, :amount::numeric, (CASE WHEN :amount::numeric > 0 THEN 'admin_credit' ELSE 'admin_debit' END)::org_balance_operation_type, 'тест')
            """.trimIndent(),
        ).bind("orgId", orgId).bind("amount", amount).execute()
    }

    /** Сотрудник-владелец организации [orgId]. */
    context(raise: Raise<AppError>)
    suspend fun owner(orgId: OrgId): EmployeeId {
        val userId = UserId.new()
        val employeeId = EmployeeId.new()
        TestPostgres.db.sql("INSERT INTO users (id, login, password_hash) VALUES (:id, :login, 'hash')")
            .bind("id", userId).bind("login", "u$userId@example.com").execute()
        TestPostgres.db.sql("INSERT INTO employees (id, user_id, org_id, name, is_owner) VALUES (:id, :userId, :orgId, 'Владелец', true)")
            .bind("id", employeeId).bind("userId", userId).bind("orgId", orgId).execute()
        return employeeId
    }

    /**
     * Клиент [name] организации [orgId] с телефоном [phone] в контактах и доступом в статусе [status],
     * приглашённым в [invitedAt].
     */
    context(raise: Raise<AppError>)
    suspend fun client(
        orgId: OrgId,
        phone: String,
        status: ClientAppAccessStatus? = ClientAppAccessStatus.INVITED,
        invitedAt: Instant = Clock.System.now(),
        name: String = "Иван",
    ): ClientId {
        val id = ClientId.new()
        TestPostgres.db.sql("INSERT INTO clients (id, org_id, name, gender) VALUES (:id, :orgId, :name, 'MALE'::gender)")
            .bind("id", id).bind("orgId", orgId).bind("name", name).execute()
        TestPostgres.db.sql("INSERT INTO client_contacts (id, org_id, client_id, type, value, position, is_primary) VALUES (:cid, :orgId, :id, 'PHONE', :phone, 0, true)")
            .bind("cid", Uuid.generateV7()).bind("orgId", orgId).bind("id", id).bind("phone", phone).execute()
        if (status != null) {
            TestPostgres.db.sql(
                """
                INSERT INTO client_app_access (id, org_id, client_id, phone_digits, status, invited_at, status_changed_at)
                VALUES (:aid, :orgId, :id, :digits, :status, :at, :at)
                """.trimIndent(),
            )
                .bind("aid", Uuid.generateV7()).bind("orgId", orgId).bind("id", id)
                .bind("digits", checkNotNull(PhoneDigits.from(phone)).value).bind("status", status.name).bind("at", invitedAt)
                .execute()
        }
        return id
    }

    /** Аккаунт кабинета номера [phone], принявший условия. */
    context(raise: Raise<AppError>)
    suspend fun account(phone: String): ClientAppAccountId {
        val id = ClientAppAccountId.new()
        TestPostgres.db.sql("INSERT INTO client_app_accounts (id, phone_digits, created_at, terms_accepted_at, terms_version) VALUES (:id, :phone, now(), now(), 'v1')")
            .bind("id", id).bind("phone", checkNotNull(PhoneDigits.from(phone)).value).execute()
        return id
    }

    /** Контекст аккаунта [id] с новым сеансом. */
    fun accountContext(id: ClientAppAccountId) = ClientAccountContext(id, ClientAppSessionId.new(), Lang.RU)
}

/** Отправитель-заглушка: запоминает отправки и отвечает ошибкой [error], если она задана. */
class RecordingSender(
    private val error: CodeDeliveryError? = null,
) : VerificationCodeSender {
    /** Номера, на которые пытались отправить код. */
    val sent = mutableListOf<PhoneDigits>()

    context(raise: Raise<CodeDeliveryError>)
    override suspend fun send(
        phone: PhoneDigits,
        code: VerificationCode,
    ) {
        sent += phone
        error?.let { raise.raise(it) }
    }
}

/**
 * Проверка звонком-заглушка: запуск отвечает [start], статус — [status]. Запоминает номера и IP запусков
 * и число запросов статуса.
 */
class StubCallCheck(
    var start: CallCheckStart = CallCheckStart.Started("check-1", "78005008275", null),
    var status: CallCheckStatus = CallCheckStatus.Pending,
) : CallCheck {
    /** Номера и IP, для которых запускалась проверка. */
    val started = mutableListOf<Pair<PhoneDigits, String?>>()

    /** Сколько раз спрашивали статус. */
    var statusRequests = 0

    override suspend fun start(phone: PhoneDigits, ip: String?): CallCheckStart {
        started += phone to ip
        return start
    }

    override suspend fun status(checkId: String): CallCheckStatus {
        statusRequests++
        return status
    }
}
