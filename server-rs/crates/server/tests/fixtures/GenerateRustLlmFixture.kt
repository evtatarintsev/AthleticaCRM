package org.athletica.crm.assistant.provider

import ai.koog.agents.core.tools.Tool
import ai.koog.agents.core.tools.ToolRegistry
import ai.koog.prompt.executor.clients.LLMClient
import ai.koog.prompt.executor.clients.anthropic.AnthropicClientSettings
import ai.koog.prompt.executor.clients.anthropic.AnthropicLLMClient
import ai.koog.prompt.executor.clients.deepseek.DeepSeekClientSettings
import ai.koog.prompt.executor.clients.openrouter.OpenRouterClientSettings
import ai.koog.prompt.executor.clients.openrouter.OpenRouterLLMClient
import ai.koog.prompt.executor.llms.MultiLLMPromptExecutor
import ai.koog.serialization.typeToken
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.athletica.crm.assistant.imports.KoogPhotoRecognizer
import java.io.File
import java.net.InetSocketAddress
import kotlin.test.Test

/** Аргументы инструмента `greet` фикстуры. */
@Serializable
data class GreetArgs(val name: String, val times: Int = 1)

/**
 * Генератор `kotlin_llm.json` — тела запросов Koog к провайдерам (OpenAI, OpenRouter, DeepSeek, Anthropic), ответ
 * и история хода `AssistantRunner`, запрос распознавания фото (OpenAI). Не входит в сборку: для перегенерации скопировать
 * в `server/src/test/kotlin/org/athletica/crm/assistant/provider/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.assistant.provider.GenerateRustLlmFixture"` в `server/` и удалить копию.
 */
class GenerateRustLlmFixture {
    /** Ход: текст и два вызова (`greet` и неизвестный `missing`), затем текст. */
    private fun replies(provider: String): List<String> =
        if (provider == "anthropic") {
            listOf(
                """{"id":"msg_1","type":"message","role":"assistant","model":"fake-model","content":[{"type":"text","text":"Сейчас"},{"type":"tool_use","id":"toolu_1","name":"greet","input":{"name":"Иван"}},{"type":"tool_use","id":"toolu_2","name":"missing","input":{}}],"stop_reason":"tool_use","usage":{"input_tokens":10,"output_tokens":5}}""",
                """{"id":"msg_2","type":"message","role":"assistant","model":"fake-model","content":[{"type":"text","text":"Готово"}],"stop_reason":"end_turn","usage":{"input_tokens":20,"output_tokens":3}}""",
            )
        } else {
            listOf(
                """{"id":"chatcmpl_1","object":"chat.completion","system_fingerprint":"fp","created":0,"model":"fake-model","choices":[{"index":0,"message":{"role":"assistant","content":"Сейчас","tool_calls":[{"id":"call_1","type":"function","function":{"name":"greet","arguments":"{\"name\": \"Иван\"}"}},{"id":"call_2","type":"function","function":{"name":"missing","arguments":""}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}""",
                """{"id":"chatcmpl_2","object":"chat.completion","system_fingerprint":"fp","created":0,"model":"fake-model","choices":[{"index":0,"message":{"role":"assistant","content":"Готово"},"finish_reason":"stop"}],"usage":{"prompt_tokens":20,"completion_tokens":3,"total_tokens":23}}""",
                """{"id":"chatcmpl_3","object":"chat.completion","system_fingerprint":"fp","created":0,"model":"fake-model","choices":[{"index":0,"message":{"role":"assistant","content":"Ещё"},"finish_reason":"stop"}],"usage":{"prompt_tokens":30,"completion_tokens":1,"total_tokens":31}}""",
            )
        }

    /** Принятый заглушкой запрос. */
    class Seen(val path: String, val headers: Map<String, String?>, val body: String)

    /** Локальная заглушка API: ответы [replies] по очереди; [block] получает адрес. */
    private inline fun <T> stub(replies: List<String>, seen: MutableList<Seen>, block: (String) -> T): T {
        val queue = ArrayDeque(replies)
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { exchange ->
            val headers = listOf("Authorization", "x-api-key", "anthropic-version", "Content-Type").associateWith { exchange.requestHeaders.getFirst(it) }
            seen.add(Seen(exchange.requestURI.path, headers, exchange.requestBody.bufferedReader().use { it.readText() }))
            exchange.responseHeaders.set("Content-Type", "application/json")
            val bytes = queue.removeFirst().toByteArray()
            exchange.sendResponseHeaders(200, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        server.start()
        return try {
            block("http://127.0.0.1:${server.address.port}")
        } finally {
            server.stop(0)
        }
    }

    /** Подключение провайдера [provider] к заглушке [baseUrl]. */
    private fun connection(provider: String, baseUrl: String): AssistantConnection {
        val configured = AssistantConnection.create(provider, "fake-model", "test-key", if (provider == "openai") baseUrl else "")
        val model = checkNotNull(configured.model)
        val client: LLMClient =
            when (provider) {
                "openai" -> return configured
                "openrouter" -> OpenRouterLLMClient("test-key", OpenRouterClientSettings(baseUrl = baseUrl))
                "deepseek" -> AssistantConnection.deepSeekClient("test-key", DeepSeekClientSettings(baseUrl = baseUrl))
                "anthropic" -> AnthropicLLMClient("test-key", AnthropicClientSettings(modelVersionsMap = mapOf(model to model.id), baseUrl = baseUrl))
                else -> error(provider)
            }
        configured.close()
        return AssistantConnection(MultiLLMPromptExecutor(client.llmProvider() to client), model)
    }

    /** Инструменты хода: `greet` и `help_article`. */
    private fun registry(): ToolRegistry =
        ToolRegistry {
            tool(
                object : Tool<GreetArgs, String>(typeToken<GreetArgs>(), typeToken<String>(), "greet", "Greets a person by name") {
                    override suspend fun execute(args: GreetArgs): String = "Привет, ${args.name}"
                },
            )
            tool(
                object : Tool<GreetArgs, String>(typeToken<GreetArgs>(), typeToken<String>(), "help_article", "Read a help article") {
                    override suspend fun execute(args: GreetArgs): String = "статья"
                },
            )
        }

    /** Запросы как JSON: путь, заголовки, тело. */
    private fun requests(seen: List<Seen>): JsonArray =
        JsonArray(
            seen.map { request ->
                buildJsonObject {
                    put("path", request.path)
                    put("headers", JsonObject(request.headers.mapValues { JsonPrimitive(it.value) }))
                    put("body", Json.parseToJsonElement(request.body))
                }
            },
        )

    @Test
    fun generate() =
        runBlocking {
            val turns = mutableMapOf<String, JsonElement>()
            listOf("openai", "openrouter", "deepseek", "anthropic").forEach { provider ->
                val seen = mutableListOf<Seen>()
                val runs =
                    stub(replies(provider), seen) { baseUrl ->
                        connection(provider, baseUrl).use { connection ->
                            val runner = AssistantRunner(connection)
                            val first = runner.run("Добавь Ивана", "ru", emptyList(), registry(), "[]", "client-extra-info — Доп. поля", "help_article")
                            val second =
                                if (provider == "anthropic") {
                                    null
                                } else {
                                    runner.run("Спасибо", "ru", listOf(first.history), registry(), "[]", "client-extra-info — Доп. поля", "help_article", AssistantRunner.ATTACHMENTS_MAX_TOKENS)
                                }
                            listOfNotNull(first, second)
                        }
                    }
                turns[provider] =
                    buildJsonObject {
                        put("responses", JsonArray(replies(provider).take(seen.size).map { Json.parseToJsonElement(it) }))
                        put("requests", requests(seen))
                        put("answers", JsonArray(runs.map { JsonPrimitive(it.text) }))
                        put("histories", JsonArray(runs.map { Json.parseToJsonElement(it.history) }))
                    }
            }
            val recognition = mutableMapOf<String, JsonElement>()
            // Anthropic не попадает: копия модели распознавания не совпадает с ключом modelVersionsMap — Koog
            // отвечает «Unsupported model» (ошибка Kotlin, в Rust исправлена).
            listOf("openai").forEach { provider ->
                val table = """{"rows":[["Иванов"]],"uncertain":[]}"""
                val reply =
                    if (provider == "anthropic") {
                        """{"id":"msg_1","type":"message","role":"assistant","model":"fake-model","content":[{"type":"text","text":${JsonPrimitive(table)}}],"stop_reason":"end_turn","usage":{"input_tokens":1,"output_tokens":1}}"""
                    } else {
                        """{"id":"chatcmpl_1","object":"chat.completion","created":0,"model":"fake-model","choices":[{"index":0,"message":{"role":"assistant","content":${JsonPrimitive(table)}},"finish_reason":"stop"}]}"""
                    }
                val seen = mutableListOf<Seen>()
                stub(listOf(reply), seen) { baseUrl ->
                    connection(provider, baseUrl).use { connection ->
                        KoogPhotoRecognizer(checkNotNull(connection.executor), checkNotNull(connection.model)).rows(byteArrayOf(1, 2, 3, -1), "image/png")
                    }
                }
                recognition[provider] =
                    buildJsonObject {
                        put("response", Json.parseToJsonElement(reply))
                        put("requests", requests(seen))
                    }
            }
            val json =
                buildJsonObject {
                    put("turns", JsonObject(turns))
                    put("recognition", JsonObject(recognition))
                }
            File("../server-rs/crates/server/tests/fixtures/kotlin_llm.json")
                .writeText(Json { prettyPrint = true }.encodeToString(JsonElement.serializer(), json) + "\n")
        }
}
