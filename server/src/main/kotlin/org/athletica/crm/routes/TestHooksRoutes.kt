package org.athletica.crm.routes

import io.ktor.http.HttpStatusCode
import io.ktor.server.request.receive
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.RoutingCall
import io.ktor.server.routing.post
import io.ktor.server.routing.route
import kotlinx.serialization.Serializable
import org.athletica.crm.Di
import org.athletica.crm.api.generated.models.ErrorResponse
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.time.TestClock
import org.athletica.crm.syncAllSchedules
import kotlin.time.Instant

/** Заголовок, в котором стенд e2e передаёт токен тестовых хуков. */
const val TEST_HOOKS_HEADER = "X-Test-Hooks-Token"

/** Предел кругов дожима: временные ошибки доставки не должны зациклить [drainOutbox]. */
private const val MAX_DRAIN_ROUNDS = 50

/**
 * Тестовые маршруты стенда e2e (`/api/test/…`, openspec-изменение `regression-suite`).
 * Не входят в спеку API и регистрируются, только если задан [token]; запрос без заголовка
 * [TEST_HOOKS_HEADER] с этим значением получает 404, как будто маршрута нет. `clock` переводит бизнес-часы
 * ([TestClock]), `jobs/run` выполняет один проход фоновой задачи ([runJobOnce]), `drain` дожимает outbox.
 */
context(di: Di)
fun Route.testHooksRoutes(token: String) {
    route("/api/test") {
        post("/drain") {
            if (call.hasTestHooksToken(token)) {
                di.drainOutbox()
                call.respond(HttpStatusCode.OK)
            }
        }
        post("/clock") {
            if (call.hasTestHooksToken(token)) {
                val clock = di.clock as? TestClock ?: throw CommonDomainError("TEST_CLOCK_UNAVAILABLE", "Часы сервера не тестовые")
                clock.set(call.receive<TestClockRequest>().now)
                call.respond(HttpStatusCode.OK)
            }
        }
        post("/jobs/run") {
            if (call.hasTestHooksToken(token)) {
                di.runJobOnce(call.receive<TestJobRequest>().job)
                call.respond(HttpStatusCode.OK)
            }
        }
    }
}

/** Тело `POST /api/test/clock`: новый момент бизнес-часов. */
@Serializable
private data class TestClockRequest(
    /** Момент, на который переводятся часы (ISO-8601). */
    val now: Instant,
)

/** Тело `POST /api/test/jobs/run`: имя фоновой задачи. */
@Serializable
private data class TestJobRequest(
    /** `memberships`, `overdue-journals` или `schedule-sync`. */
    val job: String,
)

/**
 * Синхронно выполняет один проход фоновой задачи [job] — тот же, что делает её периодический цикл.
 * Неизвестное имя — ошибка `TEST_JOB_UNKNOWN`.
 */
suspend fun Di.runJobOnce(job: String) {
    when (job) {
        "memberships" -> membershipScheduler.processDue()
        "overdue-journals" -> overdueJournalScheduler.processDue()
        "schedule-sync" -> syncAllSchedules()
        else -> throw CommonDomainError("TEST_JOB_UNKNOWN", "Неизвестная фоновая задача: $job")
    }
}

/** Проверяет токен тестовых хуков [token] в запросе; при несовпадении отвечает 404. */
private suspend fun RoutingCall.hasTestHooksToken(token: String): Boolean {
    if (request.headers[TEST_HOOKS_HEADER] == token) {
        return true
    }
    respond(HttpStatusCode.NotFound, ErrorResponse(code = "NOT_FOUND", message = "Resource not found"))
    return false
}

/**
 * Синхронно обрабатывает отложенные эффекты: доменные события, затем письма, затем доставки в каналы —
 * по кругу, пока за круг ничего не обработано (не больше [MAX_DRAIN_ROUNDS] кругов).
 */
suspend fun Di.drainOutbox() {
    repeat(MAX_DRAIN_ROUNDS) {
        val processed = eventWorker.processBatch() + emailDispatcher.pollOnce() + messageDispatcher.pollOnce()
        if (processed == 0) {
            return
        }
    }
}
