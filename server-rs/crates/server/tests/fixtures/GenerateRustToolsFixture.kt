package org.athletica.crm.assistant.provider

import ai.koog.agents.core.tools.Tool
import ai.koog.agents.core.tools.ToolRegistry
import ai.koog.prompt.executor.clients.anthropic.AnthropicClientSettings
import ai.koog.prompt.executor.clients.anthropic.AnthropicLLMClient
import ai.koog.prompt.executor.llms.MultiLLMPromptExecutor
import ai.koog.serialization.typeToken
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import org.athletica.crm.assistant.HelpArticleArgs
import org.athletica.crm.assistant.SaveImportArgs
import org.athletica.crm.assistant.imports.PrepareImportArgs
import org.athletica.crm.assistant.tools.PrepareClientArgs
import org.athletica.crm.assistant.tools.SaveClientArgs
import java.io.File
import java.net.InetSocketAddress
import kotlin.test.Test

/**
 * Генератор `kotlin_assistant_tools.json` — описания инструментов ассистента в телах запросов Koog к OpenAI и Anthropic
 * (те же имена, описания и типы аргументов, что в `AssistantService`). Не входит в сборку: для перегенерации
 * скопировать в `server/src/test/kotlin/org/athletica/crm/assistant/provider/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.assistant.provider.GenerateRustToolsFixture"` в `server/` и удалить копию.
 */
class GenerateRustToolsFixture {
    /** Инструменты хода ассистента. */
    private fun registry(): ToolRegistry =
        ToolRegistry {
            tool(object : Tool<HelpArticleArgs, String>(typeToken<HelpArticleArgs>(), typeToken<String>(), "help_article", "Read a help article by its id from <help_contents>; returns the article markdown. Read-only.") {
                override suspend fun execute(args: HelpArticleArgs) = ""
            })
            tool(object : Tool<PrepareClientArgs, String>(typeToken<PrepareClientArgs>(), typeToken<String>(), "prepare_client", "Validate all data and display a NEW client confirmation card; never writes a client. Custom field values are strings keyed by field key; ask for missing required fields.") {
                override suspend fun execute(args: PrepareClientArgs) = ""
            })
            tool(object : Tool<SaveClientArgs, String>(typeToken<SaveClientArgs>(), typeToken<String>(), "save_client", "Save the last pending client card ONLY after explicit user confirmation in a later exchange. Use clientId returned by prepare_client.") {
                override suspend fun execute(args: SaveClientArgs) = ""
            })
            tool(object : Tool<PrepareImportArgs, String>(typeToken<PrepareImportArgs>(), typeToken<String>(), "prepare_import", "Map columns of an attached import source to client fields and display a NEW import card; never writes clients. Returns only a summary: counts, error codes with row numbers, possible duplicate rows and first names without gender.") {
                override suspend fun execute(args: PrepareImportArgs) = ""
            })
            tool(object : Tool<SaveImportArgs, String>(typeToken<SaveImportArgs>(), typeToken<String>(), "save_import", "Create all ready clients of the last pending import card ONLY after explicit user confirmation in a later exchange. Use draftId returned by prepare_import.") {
                override suspend fun execute(args: SaveImportArgs) = ""
            })
        }

    /** Описания инструментов `tools` из запроса Koog к провайдеру [provider]. */
    private fun capture(provider: String): JsonElement {
        val seen = mutableListOf<String>()
        val reply =
            if (provider == "anthropic") {
                """{"id":"msg_1","type":"message","role":"assistant","model":"fake-model","content":[{"type":"text","text":"ok"}],"stop_reason":"end_turn","usage":{"input_tokens":1,"output_tokens":1}}"""
            } else {
                """{"id":"chatcmpl_1","object":"chat.completion","created":0,"model":"fake-model","choices":[{"index":0,"message":{"role":"assistant","content":"ok"},"finish_reason":"stop"}]}"""
            }
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { exchange ->
            seen.add(exchange.requestBody.bufferedReader().use { it.readText() })
            val bytes = reply.toByteArray()
            exchange.responseHeaders.set("Content-Type", "application/json")
            exchange.sendResponseHeaders(200, bytes.size.toLong())
            exchange.responseBody.use { it.write(bytes) }
        }
        server.start()
        try {
            val baseUrl = "http://127.0.0.1:${server.address.port}"
            val configured = AssistantConnection.create(provider, "fake-model", "test-key", if (provider == "openai") baseUrl else "")
            val connection =
                if (provider == "anthropic") {
                    val model = checkNotNull(configured.model)
                    val client = AnthropicLLMClient("test-key", AnthropicClientSettings(modelVersionsMap = mapOf(model to model.id), baseUrl = baseUrl))
                    configured.close()
                    AssistantConnection(MultiLLMPromptExecutor(client.llmProvider() to client), model)
                } else {
                    configured
                }
            connection.use { runBlocking { AssistantRunner(it).run("x", "ru", emptyList(), registry(), "[]", "", "help_article") } }
        } finally {
            server.stop(0)
        }
        return checkNotNull(Json.parseToJsonElement(seen.first()).jsonObject["tools"])
    }

    @Test
    fun generate() {
        val json = buildJsonObject {
            put("openai", capture("openai"))
            put("anthropic", capture("anthropic"))
        }
        File("../server-rs/crates/server/tests/fixtures/kotlin_assistant_tools.json").writeText(Json { prettyPrint = true }.encodeToString(JsonElement.serializer(), json) + "\n")
    }
}
