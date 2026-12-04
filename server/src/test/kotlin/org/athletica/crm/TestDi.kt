package org.athletica.crm

import org.athletica.crm.clientapp.StubCallCheck
import org.athletica.crm.core.time.TestClock
import org.athletica.crm.domain.audit.PostgresAuditLog
import org.athletica.crm.domain.branch.DbBranches
import org.athletica.crm.domain.clients.DbClients
import org.athletica.crm.domain.customfields.DbCustomFieldDefinitions
import org.athletica.crm.domain.mail.DbOrgEmails
import org.athletica.crm.domain.mail.EmailDispatcher
import org.athletica.crm.domain.org.DbOrganizations
import org.athletica.crm.domain.orgbalance.DbOrgBalances
import org.athletica.crm.domain.payment.DbPayments
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.PaymentCreateRequest
import org.athletica.crm.domain.payment.PaymentCreateResult
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.security.ClientAppJwtConfig
import org.athletica.crm.security.JwtConfig
import org.athletica.crm.security.PasswordHasher
import org.athletica.infra.yookassa.YookassaConfig
import kotlin.time.Clock

/** Ключ подписи токенов в тестах — общий для CRM и кабинета, как в проде: контуры различает аудитория. */
private const val TEST_JWT_SECRET = "test-secret-key-for-unit-tests"

/** JWT-конфиг для тестовой среды. */
val testJwtConfig =
    JwtConfig(
        secret = TEST_JWT_SECRET,
        accessTokenTtlMinutes = 15L,
        refreshTokenTtlDays = 30L,
    )

/**
 * Создаёт [Di] с тестовой БД и заглушками инфраструктурных сервисов; можно подменить [payments],
 * [emailDispatcher] и [testHooksToken] (пусто — тестовых маршрутов нет).
 */
fun testDi(
    payments: Payments = DbPayments(Clock.System),
    emailDispatcher: EmailDispatcher = FakeEmailDispatcher(),
    testHooksToken: String = "",
    clock: Clock = if (testHooksToken.isBlank()) Clock.System else TestClock(),
    paymentGateway: PaymentGateway =
        object : PaymentGateway {
            override suspend fun createPayment(request: PaymentCreateRequest): PaymentCreateResult = throw UnsupportedOperationException("PaymentGateway not available in tests")

            override suspend fun payment(externalPaymentId: String): GatewayPayment? = null
        },
): Di {
    val audit = PostgresAuditLog()
    return Di(
        databaseConfig = TestPostgres.dbConfig,
        database = TestPostgres.db,
        mailbox = TestMailbox(),
        jwtConfig = testJwtConfig,
        clientAppJwtConfig = ClientAppJwtConfig(TEST_JWT_SECRET, accessTokenTtlMinutes = 15L, refreshTokenTtlDays = 60L),
        minio = TestMinio.minioService,
        passwordHasher = PasswordHasher(),
        audit = audit,
        orgEmails = DbOrgEmails(),
        emailDispatcher = emailDispatcher,
        orgBalances = DbOrgBalances(),
        organizations = DbOrganizations(),
        clients = DbClients(),
        branches = DbBranches(),
        customFieldDefinitions = DbCustomFieldDefinitions(),
        yookassaConfig = YookassaConfig(shopId = "test", secretKey = "test", testMode = true, returnUrl = "https://test.example.com/return"),
        payments = payments,
        paymentGateway = paymentGateway,
        callCheck = StubCallCheck(),
        testHooksToken = testHooksToken,
        clock = clock,
    )
}
