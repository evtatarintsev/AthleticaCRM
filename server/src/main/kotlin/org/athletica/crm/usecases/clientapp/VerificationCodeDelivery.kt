package org.athletica.crm.usecases.clientapp

import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.clientapp.auth.ClientAppCodes
import org.athletica.crm.domain.clientapp.auth.CodeOutcome
import org.athletica.crm.domain.clientapp.codes.CodeChannel
import org.athletica.crm.domain.clientapp.codes.CodeDeliveryError
import org.athletica.crm.domain.clientapp.codes.VerificationCode
import org.athletica.crm.domain.clientapp.codes.VerificationCodeSender
import org.athletica.crm.domain.clientcontacts.PhoneDigits
import org.athletica.crm.storage.Database
import org.slf4j.LoggerFactory
import kotlin.uuid.Uuid

/**
 * Доставка кода входа в Telegram: запускается в фоне после ответа на запрос кода, поэтому время ответа
 * не зависит от номера и провайдера. Плательщика выбирает [billing]; нет плательщика — код не отправляется.
 * Исход записывается в строку кода, а отправленный код оплачивает плательщик.
 */
class VerificationCodeDelivery(
    private val db: Database,
    private val codes: ClientAppCodes,
    private val billing: VerificationBilling,
    private val sender: VerificationCodeSender,
) {
    private val logger = LoggerFactory.getLogger(VerificationCodeDelivery::class.java)

    /** Доставляет код [code] строки [codeId] на [phone]. */
    suspend fun deliver(
        phone: PhoneDigits,
        codeId: Uuid,
        code: VerificationCode,
    ) {
        try {
            val payer = db.transaction { billing.payer(phone) }
            if (payer == null) {
                db.transaction { codes.recordOutcome(codeId, CodeOutcome.NO_PAYER) }
                logger.info("Код входа в кабинет на *{} не отправлен: нет организации-плательщика", phone.value.takeLast(4))
                return
            }
            val error =
                try {
                    sender.send(phone, code)
                    null
                } catch (e: CodeDeliveryError) {
                    e
                }
            when (error) {
                null ->
                    db.transaction {
                        codes.recordOutcome(codeId, CodeOutcome.SENT)
                        billing.charge(codeId, payer, CodeChannel.TELEGRAM)
                    }
                is CodeDeliveryError.Undeliverable -> db.transaction { codes.recordOutcome(codeId, CodeOutcome.UNDELIVERABLE) }
                is CodeDeliveryError.Failed -> db.transaction { codes.recordOutcome(codeId, CodeOutcome.PROVIDER_ERROR, error.reason) }
            }
        } catch (e: AppError) {
            logger.error("Доставка кода входа в кабинет на *{}: {} {}", phone.value.takeLast(4), e.code, e.message)
        }
    }
}
