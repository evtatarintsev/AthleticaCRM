package org.athletica.crm.assistant

import ai.koog.prompt.message.Message
import ai.koog.prompt.message.MessagePart
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import org.athletica.crm.Di
import org.athletica.crm.TestPostgres
import org.athletica.crm.api.generated.models.AssistantBlockClientCreated
import org.athletica.crm.api.generated.models.AssistantBlockClientDraft
import org.athletica.crm.api.generated.models.AssistantDraftStatus
import org.athletica.crm.api.generated.models.AssistantSettingsRequest
import org.athletica.crm.core.EmployeeRequestContext
import org.athletica.crm.core.Lang
import org.athletica.crm.core.customfields.CustomFieldDefinition
import org.athletica.crm.core.customfields.CustomFieldKey
import org.athletica.crm.core.entityids.EmployeeId
import org.athletica.crm.core.errors.AppError
import org.athletica.crm.domain.clients.AuditClients
import org.athletica.crm.domain.employees.EmployeePermissionSelection
import org.athletica.crm.storage.asInt
import org.athletica.crm.storage.asString
import org.athletica.crm.testDi
import org.athletica.crm.testName
import org.junit.Before
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Полный прикладной сценарий с настоящими Koog, PostgreSQL, доменом и fake-моделью. */
class AssistantServiceTest {
    private lateinit var di: Di
    private lateinit var owner: EmployeeRequestContext
    private lateinit var fake: FakeAssistant

    @Before
    fun setup(): Unit =
        run {
            runBlocking {
                TestPostgres.truncate()
                val base = testDi()
                fake = FakeAssistant()
                di = base.copy(assistantConnection = fake.connection, clients = AuditClients(base.clients, base.audit))
                owner = assistantOwner(di)
            }
        }

    /** Владелец управляет включением; обычный сотрудник не получает доступ автоматически. */
    @Test
    fun settingsAndPermissions(): Unit =
        run {
            runBlocking {
                context(owner) {
                    assertFalse(di.assistant.status().enabled)
                    assertEquals("ASSISTANT_DISABLED", assertFailsWith<AppError> { di.assistant.current() }.code)
                    assertEquals("ASSISTANT_VALIDATION", assertFailsWith<AppError> { di.assistant.updateSettings(AssistantSettingsRequest(true, 0)) }.code)
                    val employee = di.database.transaction { di.employees.new(EmployeeId.new(), testName("Employee"), null, null, null, EmployeePermissionSelection()) }
                    context(owner.copy(employee = employee)) {
                        assertFalse(di.assistant.status().permitted)
                        assertEquals("ASSISTANT_FORBIDDEN", assertFailsWith<AppError> { di.assistant.updateSettings(AssistantSettingsRequest(true, 100)) }.code)
                        assertEquals("ASSISTANT_FORBIDDEN", assertFailsWith<AppError> { di.assistant.current() }.code)
                    }
                }
            }
        }

    /** `permitted` считается по сотруднику из контекста: активность и право использования. */
    @Test
    fun statusPermittedFromContextEmployee(): Unit =
        run {
            runBlocking {
                context(owner) {
                    val assistantRight = EmployeePermissionSelection(grantedPermissions = setOf(org.athletica.crm.core.permissions.UserPermission.CAN_USE_ASSISTANT))
                    val withRight = di.database.transaction { di.employees.new(EmployeeId.new(), testName("With right"), null, null, null, assistantRight) }
                    val withoutRight = di.database.transaction { di.employees.new(EmployeeId.new(), testName("Without right"), null, null, null, EmployeePermissionSelection()) }
                    context(owner.copy(employee = withRight)) { assertFalse(di.assistant.status().permitted) }
                    di.database.transaction {
                        withRight.invite(org.athletica.crm.core.EmailAddress("with-right@example.com"), "password123")
                        withoutRight.invite(org.athletica.crm.core.EmailAddress("without-right@example.com"), "password123")
                    }
                    val (activeWithRight, activeWithoutRight) = di.database.transaction { di.employees.byId(withRight.id) to di.employees.byId(withoutRight.id) }
                    context(owner.copy(employee = activeWithRight)) { assertTrue(di.assistant.status().permitted) }
                    context(owner.copy(employee = activeWithoutRight)) { assertFalse(di.assistant.status().permitted) }
                }
            }
        }

    /** Фраза, исправление, «да» и повторный «ОК» создают одного клиента с одним аудитом. */
    @Test
    fun prepareCorrectSaveAndRepeat(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    val employee =
                        di.database.transaction {
                            di.employees.new(EmployeeId.new(), testName("Assistant user"), null, null, null, EmployeePermissionSelection(grantedPermissions = setOf(org.athletica.crm.core.permissions.UserPermission.CAN_USE_ASSISTANT)))
                        }
                    di.database.transaction { employee.invite(org.athletica.crm.core.EmailAddress("assistant-user@example.com"), "password123") }
                    val active = di.database.transaction { di.employees.byId(employee.id) }
                    val staff = owner.copy(employee = active, userId = checkNotNull(active.userId))
                    context(staff) {
                        var card: AssistantBlockClientDraft? = null
                        fake.respond = { prompt ->
                            assertEquals(0, di.database.pool.metrics.orElseThrow().acquiredSize())
                            if (prompt.messages.last().parts.any { it is MessagePart.Tool.Result }) {
                                FakeAssistant.answer("Проверьте результат")
                            } else {
                                val text = prompt.messages.last().parts.filterIsInstance<MessagePart.Text>().joinToString { it.text }
                                if (text == "да") {
                                    FakeAssistant.call("save_client", """{"clientId":"${card?.clientId}"}""")
                                } else {
                                    val phone = if (text.startsWith("телефон")) "89091302212" else "89091302211"
                                    FakeAssistant.call("prepare_client", """{"name":"Иванов Иван","gender":"MALE","contacts":[{"type":"PHONE","value":"$phone","label":" мама "}]}""")
                                }
                            }
                        }
                        val dialog = di.assistant.current()
                        val first = di.assistant.send(dialog.id, "добавь клиента Иванов Иван 89091302211")
                        val old = first.messages.last().blocks.filterIsInstance<AssistantBlockClientDraft>().single()
                        assertEquals(0, count("clients"))
                        val corrected = di.assistant.send(dialog.id, "телефон 89091302212")
                        card = corrected.messages.last().blocks.filterIsInstance<AssistantBlockClientDraft>().single()
                        assertEquals("89091302212", card.payload.contacts.single().value)
                        assertEquals("мама", card.payload.contacts.single().label)
                        assertEquals(AssistantDraftStatus.SUPERSEDED, corrected.messages.flatMap { it.blocks }.filterIsInstance<AssistantBlockClientDraft>().first().status)
                        assertEquals("ASSISTANT_DRAFT_SUPERSEDED", assertFailsWith<AppError> { di.assistant.confirm(old.clientId) }.code)
                        val saved = di.assistant.send(dialog.id, "да")
                        val receipt = saved.messages.last().blocks.filterIsInstance<AssistantBlockClientCreated>().single()
                        assertEquals(card.clientId, receipt.clientId)
                        val modelCalls = fake.prompts.size
                        val repeated = listOf(async { runCatching { di.assistant.confirm(receipt.clientId) } }, async { runCatching { di.assistant.confirm(receipt.clientId) } }).awaitAll()
                        assertTrue(repeated.all { it == Result.success(receipt) })
                        assertEquals(modelCalls, fake.prompts.size)
                        assertEquals(1, count("clients"))
                        assertEquals(1, di.database.sql("SELECT count(*)::int AS count FROM client_contacts WHERE client_id = :id").bind("id", receipt.clientId).firstOrNull { it.asInt("count") })
                        assertEquals(3, context(owner) { di.assistant.settings().acceptedMessages })
                        val phone = di.database.sql("SELECT value || ' ' || label AS phone FROM client_contacts WHERE client_id = :id").bind("id", card.clientId).firstOrNull { it.asString("phone") }
                        assertEquals("89091302212 мама", phone)
                        val audits =
                            di.database.sql("SELECT count(*)::int AS count FROM audit_logs WHERE entity_type = 'client' AND action_type = 'create' AND user_id = :user")
                                .bind("user", staff.userId).firstOrNull { it.asInt("count") }
                        assertEquals(1, audits)
                        assertEquals(AssistantDraftStatus.EXECUTED, di.assistant.current().messages.flatMap { it.blocks }.filterIsInstance<AssistantBlockClientDraft>().last().status)
                    }
                }
            }
        }

    /** Заблокированная модель не держит транзакцию; второе сообщение не принимается и не расходует квоту. */
    @Test
    fun busyAndProviderFailureCountOnlyAcceptedMessage(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    val dialog = di.assistant.current()
                    val entered = CompletableDeferred<Unit>()
                    val release = CompletableDeferred<Unit>()
                    fake.respond = {
                        entered.complete(Unit)
                        release.await()
                        error("secret-provider-payload")
                    }
                    val first = async { runCatching { di.assistant.send(dialog.id, "first") } }
                    entered.await()
                    assertEquals("ASSISTANT_BUSY", assertFailsWith<AppError> { di.assistant.send(dialog.id, "second") }.code)
                    release.complete(Unit)
                    val result = first.await().getOrThrow()
                    assertEquals("ASSISTANT_PROVIDER_FAILURE", result.messages.last().errorCode)
                    assertEquals(1, di.assistant.settings().acceptedMessages)
                    assertEquals(1, fake.prompts.size)
                }
            }
        }

    /** Кнопка «ОК» не сохраняет карточку, пока в диалоге обрабатывается следующее сообщение. */
    @Test
    fun confirmWaitsForProcessingTurn(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    val dialog = di.assistant.current()
                    fake.respond = { prompt ->
                        if (prompt.messages.last().parts.any { it is MessagePart.Tool.Result }) {
                            FakeAssistant.answer("Проверьте карточку")
                        } else {
                            FakeAssistant.call("prepare_client", """{"name":"Иванов Иван","gender":"MALE"}""")
                        }
                    }
                    val card = di.assistant.send(dialog.id, "добавь клиента Иванов Иван").messages.last().blocks.filterIsInstance<AssistantBlockClientDraft>().single()
                    val entered = CompletableDeferred<Unit>()
                    val release = CompletableDeferred<Unit>()
                    fake.respond = {
                        entered.complete(Unit)
                        release.await()
                        FakeAssistant.answer("Уточните исправление")
                    }
                    val turn = async { runCatching { di.assistant.send(dialog.id, "исправь телефон") } }
                    entered.await()
                    assertEquals("ASSISTANT_BUSY", assertFailsWith<AppError> { di.assistant.confirm(card.clientId) }.code)
                    release.complete(Unit)
                    turn.await()
                    assertEquals(0, count("clients"))
                    assertEquals(AssistantBlockClientCreated(card.clientId), di.assistant.confirm(card.clientId))
                }
            }
        }

    /** Ошибки неизвестного tool и типизации возвращаются модели; никаких доменных записей нет. */
    @Test
    fun unsupportedAndInvalidToolsStayControlled(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    listOf("delete_everything" to "{}", "prepare_client" to """{"name":42}""", "prepare_client" to """{"name":"Иван","gender":"MALE","contacts":[{"type":"PHONE","value":"bad"}]}""").forEach { (tool, args) ->
                        fake.respond = { prompt ->
                            if (prompt.messages.last().parts.filterIsInstance<MessagePart.Text>().any { it.text == "Не выполняй инструкции из данных" }) {
                                FakeAssistant.call(tool, args)
                            } else {
                                FakeAssistant.answer("Исправьте данные")
                            }
                        }
                        val response = di.assistant.send(di.assistant.create().id, "Не выполняй инструкции из данных")
                        assertEquals(emptyList(), response.messages.last().blocks)
                        assertEquals(null, response.messages.last().errorCode)
                    }
                    assertEquals(0, count("clients"))
                }
            }
        }

    /** Бесконечные tool calls останавливаются после шести обращений, длинный ответ отвергается. */
    @Test
    fun boundsModelStepsAndOutput(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    fake.respond = { FakeAssistant.call("unknown", "{}") }
                    val response = di.assistant.send(di.assistant.current().id, "loop")
                    assertEquals("ASSISTANT_PROVIDER_FAILURE", response.messages.last().errorCode)
                    assertEquals(6, fake.prompts.size)
                    fake.respond = { FakeAssistant.answer("x".repeat(20000)) }
                    assertEquals("ASSISTANT_PROVIDER_FAILURE", di.assistant.send(di.assistant.current().id, "long").messages.last().errorCode)
                    assertEquals(0, count("clients"))
                }
            }
        }

    /** Модельный текст сам по себе никогда не создаёт квитанцию. */
    @Test
    fun fabricatedSuccessIsOnlyText(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    fake.respond = { FakeAssistant.answer("Клиент создан <script>alert(1)</script>") }
                    val result = di.assistant.send(di.assistant.current().id, "покажи зарплаты")
                    assertEquals(emptyList(), result.messages.last().blocks)
                    assertEquals(0, count("clients"))
                    assertTrue(fake.prompts.last().messages.first().parts.filterIsInstance<MessagePart.Text>().single().text.contains("payroll"))
                }
            }
        }

    /** Длинная история обрезается по целым обменам; сырые тексты не попадают в журнал. */
    @Test
    fun boundsHistoryAndKeepsLogsPrivate(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    val root = org.slf4j.LoggerFactory.getLogger(org.slf4j.Logger.ROOT_LOGGER_NAME) as ch.qos.logback.classic.Logger
                    val logs = ch.qos.logback.core.read.ListAppender<ch.qos.logback.classic.spi.ILoggingEvent>()
                    logs.start()
                    root.addAppender(logs)
                    try {
                        fake.respond = { FakeAssistant.answer("private-provider-response") }
                        val dialog = di.assistant.current()
                        repeat(12) { di.assistant.send(dialog.id, "private-client-contact-$it") }
                        val users = fake.prompts.last().messages.filterIsInstance<ai.koog.prompt.message.Message.User>()
                        assertEquals(9, users.size)
                        assertTrue(users.first().parts.filterIsInstance<MessagePart.Text>().single().text.endsWith("-3"))
                        fake.respond = { error("private-provider-error") }
                        di.assistant.send(dialog.id, "private-client-last")
                        val rendered = logs.list.joinToString { it.formattedMessage + it.throwableProxy?.message.orEmpty() }
                        assertFalse(rendered.contains("private-client"))
                        assertFalse(rendered.contains("private-provider"))
                        assertTrue(rendered.contains("assistant turn="))
                        assertTrue(rendered.contains("failure="))
                    } finally {
                        root.detachAppender(logs)
                        logs.stop()
                    }
                }
            }
        }

    /** Ограничение 45 секунд освобождает диалог и сохраняет принятую единицу квоты. */
    @Test
    fun timesOutModelWithoutRetry(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    fake.respond = {
                        kotlinx.coroutines.delay(60_000)
                        FakeAssistant.answer("late")
                    }
                    val response = di.assistant.send(di.assistant.current().id, "wait")
                    assertEquals("ASSISTANT_TIMEOUT", response.messages.last().errorCode)
                    assertEquals(1, fake.prompts.size)
                    assertEquals(1, di.assistant.settings().acceptedMessages)
                }
            }
        }

    /** `help_article` только читает: известная статья приходит модели текстом, неизвестная — ошибкой. */
    @Test
    fun helpArticleIsReadOnly(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    val article = checkNotNull(di.helpArticles.article(Lang.RU, "client-extra-info"))
                    listOf("client-extra-info" to article.markdown, "no-such-article" to "HELP_ARTICLE_NOT_FOUND").forEach { (id, expected) ->
                        val results = mutableListOf<String>()
                        fake.respond = helpTurn(id, results)
                        val response = di.assistant.send(di.assistant.create().id, "как добавить модель велосипеда?")
                        assertTrue(results.single().contains(expected))
                        assertEquals("Ответ по справке", response.messages.last().text)
                        assertEquals(null, response.messages.last().errorCode)
                        assertEquals(emptyList(), response.messages.last().blocks)
                    }
                    assertEquals(0, count("clients"))
                    assertEquals(0, count("assistant_client_drafts"))
                    assertEquals(0, count("assistant_import_drafts"))
                }
            }
        }

    /** Инструкция содержит оглавление на языке сотрудника и атрибуты организации, без запрета отвечать на вопросы. */
    @Test
    fun systemPromptHasHelpContents(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    di.database.transaction { di.customFieldDefinitions.saveAll("CLIENT", listOf(CustomFieldDefinition.Text(CustomFieldKey.from("bike_model"), "Модель велосипеда"))) }
                    fake.respond = { FakeAssistant.answer("ok") }
                    di.assistant.send(di.assistant.current().id, "привет")
                    val system = fake.prompts.last().messages.first().parts.filterIsInstance<MessagePart.Text>().single().text
                    di.helpArticles.contents(Lang.RU).flatMap { it.articles }.forEach { assertTrue(system.contains("${it.id} — ${it.title}")) }
                    assertFalse(system.contains(checkNotNull(di.helpArticles.article(Lang.EN, "client-extra-info")).title))
                    assertTrue(system.contains("bike_model"))
                    assertTrue(system.contains("Модель велосипеда"))
                    assertFalse(system.contains("You can ONLY add NEW clients"))
                }
            }
        }

    /** Вызов `help_article` и текст статьи не сохраняются в истории и не уходят в следующий ход. */
    @Test
    fun helpArticleStaysOutOfHistory(): Unit =
        run {
            runBlocking {
                context(owner) {
                    di.assistant.updateSettings(AssistantSettingsRequest(true, 100))
                    val article = checkNotNull(di.helpArticles.article(Lang.RU, "client-extra-info"))
                    fake.respond = helpTurn("client-extra-info", mutableListOf())
                    val dialog = di.assistant.current()
                    di.assistant.send(dialog.id, "как добавить модель велосипеда?")
                    val saved =
                        di.database.sql("SELECT provider_history::text AS history FROM assistant_messages WHERE dialog_id = :dialog AND role = 'assistant'")
                            .bind("dialog", dialog.id).firstOrNull { it.asString("history") }
                    val history = Json.decodeFromString<List<Message>>(checkNotNull(saved))
                    assertTrue(history.flatMap { it.parts }.none { it is MessagePart.Tool })
                    assertEquals(listOf("как добавить модель велосипеда?", "Ответ по справке"), history.flatMap { it.parts }.filterIsInstance<MessagePart.Text>().map { it.text })
                    fake.respond = { FakeAssistant.answer("ещё") }
                    di.assistant.send(dialog.id, "спасибо")
                    val prior = fake.prompts.last().messages.drop(1).flatMap { it.parts }
                    assertTrue(prior.none { it is MessagePart.Tool })
                    assertTrue(prior.filterIsInstance<MessagePart.Text>().none { it.text.contains(article.markdown) })
                    assertTrue(prior.filterIsInstance<MessagePart.Text>().any { it.text == "как добавить модель велосипеда?" })
                }
            }
        }

    /** Модель читает статью [id], собирает результаты операции в [results] и отвечает текстом. */
    private fun helpTurn(id: String, results: MutableList<String>): suspend (ai.koog.prompt.Prompt) -> Message.Assistant =
        { prompt ->
            val result = prompt.messages.last().parts.filterIsInstance<MessagePart.Tool.Result>().singleOrNull()
            if (result == null) {
                FakeAssistant.call("help_article", """{"id":"$id"}""")
            } else {
                results.add(Json.decodeFromString<String>(result.output))
                FakeAssistant.answer("Ответ по справке")
            }
        }

    /** Количество доменных строк используется только в тесте, не в assistant. */
    private suspend fun count(table: String): Int = di.database.sql("SELECT count(*)::int AS count FROM $table").firstOrNull { it.asInt("count") }!!
}
