// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.example.api

import io.ktor.client.HttpClient
import io.ktor.client.plugins.auth.AuthCircuitBreaker
import io.ktor.client.request.*
import io.ktor.client.request.forms.*
import io.ktor.http.*
import kotlinx.datetime.LocalDate

/** Клиентский API Cabinet: метод на операцию спеки, ошибки — значения [ApiError]. */
interface CabinetApi {
    suspend fun connect(body: ConnectRequest): ApiResult<Unit>

    suspend fun login(body: ConnectRequest): ApiResult<Tokens>

    suspend fun policy(): ApiResult<Tokens>

    suspend fun upload(orgId: OrgId, note: String, size: Int, file: UploadFile): ApiResult<Unit>

    suspend fun week(orgId: OrgId, count: Int, weekOf: LocalDate? = null): ApiResult<Week>
}

/** [CabinetApi] поверх Ktor: базовый адрес, JSON и токен доступа настраивает [client]. */
class KtorCabinetApi(
    private val client: HttpClient,
) : CabinetApi {
    override suspend fun connect(body: ConnectRequest): ApiResult<Unit> =
        apiUnit("items/connect") {
            client.post("items/connect") {
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun login(body: ConnectRequest): ApiResult<Tokens> =
        apiJson<Tokens>("auth/login") {
            client.post("auth/login") {
                attributes.put(AuthCircuitBreaker, Unit)
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun policy(): ApiResult<Tokens> =
        apiJson<Tokens>("auth/policy") {
            client.get("auth/policy") {
                attributes.put(AuthCircuitBreaker, Unit)
            }
        }

    override suspend fun upload(orgId: OrgId, note: String, size: Int, file: UploadFile): ApiResult<Unit> =
        apiUnit("items/upload") {
            client.submitFormWithBinaryData(
                "items/upload",
                formData {
                    append("orgId", orgId.value)
                    append("note", note)
                    append("size", size.toString())
                    appendFile("file", file)
                },
            )
        }

    override suspend fun week(orgId: OrgId, count: Int, weekOf: LocalDate?): ApiResult<Week> =
        apiJson<Week>("items/week") {
            client.get("items/week") {
                parameter("orgId", orgId.value)
                parameter("count", count)
                parameter("weekOf", weekOf)
            }
        }
}
