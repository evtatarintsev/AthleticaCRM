package org.athletica.crm

import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.serializer
import org.athletica.crm.api.generated.models.AdjustAdvanceRequest
import org.athletica.crm.api.generated.models.AssistantBlock
import org.athletica.crm.api.generated.models.AssistantClientPayload
import org.athletica.crm.api.generated.models.AttendanceSessionSchema
import org.athletica.crm.api.generated.models.AuditLogItem
import org.athletica.crm.api.generated.models.ClientAppSessionSchema
import org.athletica.crm.api.generated.models.ClientContactInput
import org.athletica.crm.api.generated.models.CreateScheduleWidgetRequest
import org.athletica.crm.api.generated.models.DisplaySettings
import org.athletica.crm.api.generated.models.MedicalCertificateSchema
import org.athletica.crm.core.entityids.ClientId
import java.io.File
import kotlin.test.Test
import kotlin.time.Instant

/**
 * Генератор `kotlin_json.json` — как `serverJson` разбирает и пишет скаляры и модели спеки: на каждый вход —
 * JSON после разбора и обратной записи или `null`, если Kotlin отвечает на такой вход 400.
 * Не входит в сборку: для перегенерации скопировать в `server/src/test/kotlin/org/athletica/crm/`, выполнить
 * `./gradlew test --tests "org.athletica.crm.GenerateRustJsonFixture"` в `server/` и удалить копию.
 */
class GenerateRustJsonFixture {
    private val dates =
        listOf(
            "2026-03-01", "2026-3-1", "20260301", "2026-03-01T10:00", "2026-03-01T00:00:00+00", "+2026-03-01",
            "2026-02-29", "2024-02-29", " 2026-03-01", "2026-03-01 ", "0000-01-01", "-0001-01-01", "9999-12-31",
            "+10000-01-01", "10000-01-01", "2026-03-01Z", "2026-W09-7", "2026-060", "2026-03-01[Europe/Moscow]",
        )
    private val times =
        listOf(
            "10:00", "10:00:00", "10:00:05", "10:00:00.5", "10:00:00.000", "10:00:00.123456789", "10:00:00.1234567891",
            "1000", "100000", "10:00:60", "24:00", "23:59:59.999999999", "10:0", "10", "T10:00", "10:00Z",
            "10:00:00+03:00", "10:00:00,5", "10:00:5", "1:00",
        )
    private val instants =
        listOf(
            "2026-03-01T10:00:00Z", "2026-03-01T10:00Z", "2026-03-01T10:00:00+03:00", "2026-03-01T10:00:00+0300",
            "2026-03-01T10:00:00+03", "2026-03-01T10:00:00", "2026-03-01 10:00:00Z", "2026-03-01t10:00:00z",
            "2026-03-01T10:00:00.1Z", "2026-03-01T10:00:00.123Z", "2026-03-01T10:00:00.1234Z",
            "2026-03-01T10:00:00.123456789Z", "2026-03-01T10:00:00.1234567891Z", "20260301T100000Z",
            "2026-03-01T10:00:00Z[Europe/Moscow]", "2026-03-01T10:00:00+03:00[Europe/Moscow]",
            "2026-03-01T10:00:60Z", "2026-03-01T24:00:00Z", "2026-03-01T10:00:00-00:00", "2026-03-01T10:00:00+03:00:30",
            "2026-03-01T10:00:00.Z", "2026-03-01T10:00:00,5Z", "2026-03-01T10:00:00+18:00", "2026-03-01T10:00:00+19:00",
        )
    private val uuids =
        listOf(
            "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", "0190A1B2-C3D4-7E5F-8A9B-0C1D2E3F4A5B", "0190a1b2c3d47e5f8a9b0c1d2e3f4a5b",
            "{0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b}", "urn:uuid:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b",
            " 0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", "0190a1b2-c3d47e5f-8a9b-0c1d2e3f4a5b", "0190a1b2-c3d4-7e5f-8a9b",
            "00000000-0000-0000-0000-000000000000", "ffffffff-ffff-ffff-ffff-ffffffffffff", "0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5g",
        )

    private val models: List<Pair<String, Pair<KSerializer<*>, List<String>>>> =
        listOf(
            "ClientContactInput" to (
                ClientContactInput.serializer() to
                    listOf(
                        """{"type":"PHONE","value":"+7 900"}""",
                        """{"value":"a@b.c","type":"EMAIL","label":"work","isPrimary":true,"extra":{"x":[1]}}""",
                        """{"type":"PHONE","value":"1","label":null}""",
                        """{"type":"PHONE","value":"1","isPrimary":null}""",
                        """{"type":"PHONE","value":"1","isPrimary":"true"}""",
                        """{"type":"PHONE","value":"1","isPrimary":TRUE}""",
                        """{"type":"PHONE"}""",
                        """{"type":"phone","value":"1"}""",
                        """{"type":"PHONE","value":1}""",
                        """{"type":"PHONE","value":"1","value":"2"}""",
                    )
            ),
            "AdjustAdvanceRequest" to (
                AdjustAdvanceRequest.serializer() to
                    listOf(
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","amount":{"minorUnits":120050,"currency":"RUB"},"comment":"c"}""",
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","amount":{"minorUnits":"100","currency":"RUB"},"comment":"c"}""",
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","amount":{"minorUnits":1.0,"currency":"RUB"},"comment":"c"}""",
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","amount":{"minorUnits":1e2,"currency":"RUB"},"comment":"c"}""",
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","amount":{"minorUnits":1,"currency":"XXX"},"comment":"c"}""",
                        """{"clientId":"0190a1b2c3d47e5f8a9b0c1d2e3f4a5b","amount":{"minorUnits":1,"currency":"USD"},"comment":"c"}""",
                    )
            ),
            "AssistantClientPayload" to (
                AssistantClientPayload.serializer() to
                    listOf(
                        """{"name":"Ann","gender":"FEMALE"}""",
                        """{"name":"Ann","gender":"FEMALE","birthday":"2010-05-07","contacts":[{"type":"PHONE","value":"1"}],"customFields":[{"type":"number","fieldKey":"weight","value":40},{"fieldKey":"dob","type":"date","value":"2020-01-02"},{"type":"bool","fieldKey":"ok","value":true}],"customFieldLabels":{"z":"Z","a":"A"}}""",
                        """{"name":"Ann","gender":"FEMALE","birthday":"2010-05-07T00:00"}""",
                        """{"name":"Ann","gender":"FEMALE","customFields":[{"type":"color","fieldKey":"x","value":"red"}]}""",
                        """{"name":"Ann","gender":"FEMALE","customFields":[{"type":"text","fieldKey":"Bad Key","value":"x"}]}""",
                    )
            ),
            "AssistantBlock" to (
                AssistantBlock.serializer() to
                    listOf(
                        """{"type":"client_created","clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"}""",
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","type":"client_created","more":1}""",
                        """{"type":"unknown","clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"}""",
                        """{"clientId":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"}""",
                    )
            ),
            "MedicalCertificateSchema" to (
                MedicalCertificateSchema.serializer() to
                    listOf(
                        """{"state":{"type":"missing"}}""",
                        """{"state":{"type":"valid","until":"2026-12-31","expiringSoon":false},"document":{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","url":"u","originalName":"a.pdf","contentType":"application/pdf","sizeBytes":9007199254740993},"pendingDocument":null}""",
                        """{"state":{"type":"expired"}}""",
                    )
            ),
            "AttendanceSessionSchema" to (
                AttendanceSessionSchema.serializer() to
                    listOf(
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","date":"2026-03-01","startTime":"10:00:00"}""",
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","date":"2026-03-01","startTime":"09:30:15.250"}""",
                    )
            ),
            "AuditLogItem" to (
                AuditLogItem.serializer() to
                    listOf(
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","userId":null,"username":"u","actionType":"a","description":"d","entityType":null,"entityId":null,"subject":{"type":"client","id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","title":"t","isAvailable":true},"data":null,"ipAddress":null,"createdAt":"x"}""",
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","username":"u","actionType":"a","description":"d","entityType":null,"entityId":null,"subject":null,"data":null,"ipAddress":null,"createdAt":"x"}""",
                    )
            ),
            "ClientAppSessionSchema" to (
                ClientAppSessionSchema.serializer() to
                    listOf(
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","browser":null,"os":"iOS","platform":"IOS","ip":null,"createdAt":"2026-03-01T10:00:00+03:00","lastSeenAt":"2026-03-01T10:00:00.120Z","current":true}""",
                    )
            ),
            "CreateScheduleWidgetRequest" to (
                CreateScheduleWidgetRequest.serializer() to
                    listOf(
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","name":"  Main  "}""",
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","name":"W","horizon":7,"enabled":false}""",
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","name":"W","horizon":91}""",
                        """{"id":"0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b","name":"   "}""",
                    )
            ),
            "DisplaySettings" to (
                DisplaySettings.serializer() to
                    listOf(
                        """{}""",
                        """{"tasks":{"columns":["a","b"]},"dashboard":{}}""",
                        """{"clients":{"savedViews":[{"id":"v","name":"V","filterJson":{"z":1,"a":{"y":[2.50],"b":null},"z":3}}]}}""",
                    )
            ),
        )

    @Test
    fun generate() {
        val json =
            buildJsonObject {
                put("scalars", buildJsonObject {
                    put("LocalDate", cases(serializer<LocalDate>(), dates.map { JsonPrimitive(it).toString() }))
                    put("LocalTime", cases(serializer<LocalTime>(), times.map { JsonPrimitive(it).toString() }))
                    put("Instant", cases(serializer<Instant>(), instants.map { JsonPrimitive(it).toString() }))
                    put("ClientId", cases(ClientId.serializer(), uuids.map { JsonPrimitive(it).toString() }))
                })
                put("models", buildJsonObject { models.forEach { (name, case) -> put(name, cases(case.first, case.second)) } })
            }
        File("../server-rs/crates/api/tests/fixtures/kotlin_json.json")
            .writeText(Json { prettyPrint = true }.encodeToString(json) + "\n")
    }

    /** Входы [inputs] и их запись после разбора [serializer]'ом `serverJson`; `null` — Kotlin отклоняет вход. */
    @Suppress("UNCHECKED_CAST")
    private fun cases(serializer: KSerializer<*>, inputs: List<String>) =
        buildJsonArray {
            inputs.forEach { input ->
                val s = serializer as KSerializer<Any?>
                val output = runCatching { serverJson.encodeToString(s, serverJson.decodeFromString(s, input)) }.getOrNull()
                add(buildJsonObject {
                    put("input", input)
                    put("output", output?.let { JsonPrimitive(it) } ?: JsonNull)
                })
            }
        }
}
