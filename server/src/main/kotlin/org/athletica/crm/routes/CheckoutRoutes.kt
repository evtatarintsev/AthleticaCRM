package org.athletica.crm.routes

import io.ktor.http.HttpStatusCode
import io.ktor.server.request.receiveText
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.post
import io.ktor.util.logging.KtorSimpleLogger
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.domain.orgbalance.OrgBalances
import org.athletica.crm.domain.payment.PaymentAlreadyProcessed
import org.athletica.crm.domain.payment.PaymentGateway
import org.athletica.crm.domain.payment.PaymentNotConfirmed
import org.athletica.crm.domain.payment.Payments
import org.athletica.crm.storage.Database
import org.athletica.crm.usecases.payments.confirmPayment
import org.athletica.infra.yookassa.YookassaWebhook

private val logger = KtorSimpleLogger("org.athletica.crm.routes.CheckoutRoutes")
private val webhookJson = Json { ignoreUnknownKeys = true }

/**
 * Маршруты webhook-уведомлений от платёжных шлюзов (ЮKassa — `POST /api/checkout/yookassa`).
 * Не входят в спеку API: это контракт шлюза. ЮKassa уведомления не подписывает, поэтому телу не доверяем:
 * платёж из уведомления запрашивается у [gateway], и зачисляется только подтверждённая им оплата.
 * Регистрировать внутри `route("/api")` без аутентификации — вызываются ЮKassa напрямую.
 */
fun Route.checkoutRoutes(
    db: Database,
    payments: Payments,
    orgBalances: OrgBalances,
    gateway: PaymentGateway,
) {
    post("/checkout/yookassa") {
        val payload = call.receiveText()

        // 1. Парсинг тела webhook
        val webhook =
            try {
                webhookJson.decodeFromString<YookassaWebhook>(payload)
            } catch (e: SerializationException) {
                logger.warn("Не удалось распарсить webhook ЮKassa: ${e.message}")
                call.respond(HttpStatusCode.BadRequest)
                return@post
            } catch (e: IllegalArgumentException) {
                logger.warn("Не удалось распарсить webhook ЮKassa: ${e.message}")
                call.respond(HttpStatusCode.BadRequest)
                return@post
            }

        // 2. Обрабатываем только событие успешной оплаты; прочие события игнорируем
        if (webhook.event != "payment.succeeded") {
            call.respond(HttpStatusCode.OK)
            return@post
        }

        val externalId = webhook.paymentObject.id

        // 3. Платёж по данным шлюза; сбой шлюза — 500, чтобы ЮKassa повторила доставку
        val gatewayPayment = gateway.payment(externalId)

        // 4. Подтверждение и зачисление атомарны; при отказе зачисления — 500, чтобы ЮKassa повторила доставку
        try {
            confirmPayment(db, payments, orgBalances, "yookassa", externalId, gatewayPayment)
        } catch (error: PaymentAlreadyProcessed) {
            logger.warn("Webhook обработан ранее или платёж не найден: ${error.message}")
        } catch (error: PaymentNotConfirmed) {
            logger.warn("Уведомление ЮKassa не подтверждено шлюзом: ${error.message}")
        } catch (error: DomainError) {
            throw IllegalStateException("Зачисление платежа $externalId не удалось: ${error.code}", error)
        }

        call.respond(HttpStatusCode.OK)
    }
}
