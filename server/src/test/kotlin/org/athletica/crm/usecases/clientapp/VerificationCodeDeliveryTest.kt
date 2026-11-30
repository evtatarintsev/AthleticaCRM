package org.athletica.crm.usecases.clientapp

import kotlinx.coroutines.test.runTest
import org.athletica.crm.TestPostgres
import org.athletica.crm.clientapp.ClientAppFixture
import org.athletica.crm.clientapp.RecordingSender
import org.athletica.crm.core.errors.orThrow
import org.athletica.crm.core.money.Currency
import org.athletica.crm.core.money.Money
import org.athletica.crm.domain.clientapp.auth.CodeIssue
import org.athletica.crm.domain.clientapp.auth.DbClientAppCodes
import org.athletica.crm.domain.clientapp.codes.CodeDeliveryError
import org.athletica.crm.domain.clientapp.codes.VerificationCodeSender
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.storage.asString
import org.athletica.crm.storage.asStringOrNull
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Clock

/** Тесты доставки кода входа в Telegram ([VerificationCodeDelivery]): плательщик, исход и списание. */
class VerificationCodeDeliveryTest {
    private val phone = "+7 903 123-45-67"
    private val digits = checkNotNull(PhoneDigits.from(phone))
    private val codes = DbClientAppCodes()
    private val price = Money(1_50, Currency.RUB)

    @Before
    fun setUp() {
        TestPostgres.truncate()
    }

    /** Исход доставки: способ, исход, причина ошибки и плательщик строки кода. */
    private data class Delivered(
        val channel: String,
        val outcome: String,
        val reason: String?,
        val chargedOrg: String?,
    )

    /** Выпускает код на [digits] и доставляет его отправителем [sender]; возвращает записанный исход. */
    private suspend fun deliver(sender: VerificationCodeSender): Delivered =
        orThrow {
            val issued = TestPostgres.db.transaction { codes.issue(digits, Clock.System.now()) } as CodeIssue.Issued
            VerificationCodeDelivery(TestPostgres.db, codes, ClientAppFixture.billing(telegram = price), sender).deliver(digits, issued.id, issued.code)
            TestPostgres.db.sql("SELECT channel, outcome, failure_reason, charged_org_id::text AS org FROM client_app_codes WHERE id = :id").bind("id", issued.id)
                .firstOrNull { Delivered(it.asString("channel"), it.asString("outcome"), it.asStringOrNull("failure_reason"), it.asStringOrNull("org")) }
                ?: error("нет строки кода")
        }

    /** Описания операций журнала баланса. */
    private suspend fun charges(): List<String> = orThrow { TestPostgres.db.sql("SELECT description FROM org_balance_journal").list { it.asString("description") } }

    @Test
    fun `нет плательщика — код не отправляется`() =
        runTest {
            val sender = RecordingSender()

            assertEquals(Delivered("TELEGRAM", "NO_PAYER", null, null), deliver(sender))
            assertTrue(sender.sent.isEmpty())
        }

    @Test
    fun `нельзя доставить — исход записан, списания нет`() =
        runTest {
            orThrow { ClientAppFixture.client(ClientAppFixture.org("Динамо"), phone) }

            assertEquals(Delivered("TELEGRAM", "UNDELIVERABLE", null, null), deliver(RecordingSender(CodeDeliveryError.Undeliverable)))
            assertEquals(emptyList(), charges())
        }

    @Test
    fun `ошибка провайдера — исход с причиной, списания нет`() =
        runTest {
            orThrow { ClientAppFixture.client(ClientAppFixture.org("Динамо"), phone) }

            assertEquals(Delivered("TELEGRAM", "PROVIDER_ERROR", "BALANCE_NOT_ENOUGH", null), deliver(RecordingSender(CodeDeliveryError.Failed("BALANCE_NOT_ENOUGH"))))
            assertEquals(emptyList(), charges())
        }

    @Test
    fun `отправлено — списание с плательщика`() =
        runTest {
            val volna = orThrow { ClientAppFixture.org("Волна").also { ClientAppFixture.client(it, phone) } }
            val sender = RecordingSender()

            assertEquals(Delivered("TELEGRAM", "SENT", null, volna.toString()), deliver(sender))
            assertEquals(listOf(digits), sender.sent)
            assertEquals(listOf("Код входа в кабинет, Telegram"), charges())
        }
}
