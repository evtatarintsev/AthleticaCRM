package org.athletica.infra.yookassa

import io.ktor.serialization.ContentConvertException
import org.athletica.crm.core.money.Money
import org.athletica.crm.core.money.toCurrency
import org.athletica.crm.domain.payment.GatewayPayment
import org.athletica.crm.domain.payment.PaymentCreateRequest
import org.athletica.crm.domain.payment.PaymentCreateResult
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.PaymentGatewayError
import org.athletica.crm.storage.toDbDecimal
import java.io.IOException
import java.math.BigDecimal

/**
 * Адаптер [PaymentGateway] для ЮKassa.
 * Преобразует доменный [PaymentCreateRequest] в HTTP-вызов к API ЮKassa.
 * Исключения HTTP-клиента — стык с инфраструктурой: здесь они превращаются в [PaymentGatewayError].
 */
class YookassaPaymentGateway(
    private val api: YookassaApi,
) : PaymentGateway {
    override suspend fun createPayment(request: PaymentCreateRequest): PaymentCreateResult {
        val response =
            try {
                api.createPayment(
                    idempotencyKey = request.idempotencyKey,
                    // toDbDecimal() → BigDecimal с нужным масштабом (копейки → рубли.копейки),
                    // toPlainString() гарантирует формат без экспоненты ("1200.50", а не "1.2E+3")
                    amountValue = request.amount.toDbDecimal().toPlainString(),
                    currency = request.amount.currency.name,
                    description = request.description,
                )
            } catch (e: YookassaApiException) {
                throw PaymentGatewayError("ЮKassa ответила ошибкой HTTP ${e.httpStatus}: ${e.message}")
            } catch (e: IOException) {
                throw PaymentGatewayError("ЮKassa недоступна: ${e.message}")
            } catch (e: ContentConvertException) {
                throw PaymentGatewayError("Некорректный ответ ЮKassa: ${e.message}")
            }

        return PaymentCreateResult(
            externalPaymentId = response.id,
            confirmationUrl =
                response.confirmation?.confirmationUrl
                    ?: throw PaymentGatewayError("ЮKassa не вернула confirmation_url для платежа ${response.id}"),
        )
    }

    override suspend fun payment(externalPaymentId: String): GatewayPayment? {
        val response =
            try {
                api.payment(externalPaymentId)
            } catch (e: YookassaApiException) {
                throw PaymentGatewayError("ЮKassa ответила ошибкой HTTP ${e.httpStatus}: ${e.message}")
            } catch (e: IOException) {
                throw PaymentGatewayError("ЮKassa недоступна: ${e.message}")
            } catch (e: ContentConvertException) {
                throw PaymentGatewayError("Некорректный ответ ЮKassa: ${e.message}")
            } ?: return null
        val currency = response.amount.currency.toCurrency()
        val minorUnits = BigDecimal(response.amount.value).movePointRight(currency.fractionDigits).longValueExact()
        return GatewayPayment(succeeded = response.status == "succeeded", amount = Money(minorUnits, currency))
    }
}
