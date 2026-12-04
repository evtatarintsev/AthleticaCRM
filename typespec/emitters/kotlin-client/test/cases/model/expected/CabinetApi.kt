// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.example.api

import io.ktor.client.HttpClient
import io.ktor.client.request.*
import io.ktor.http.*

/** Клиентский API Cabinet: метод на операцию спеки, ошибки — значения [ApiError]. */
interface CabinetApi {
    suspend fun detail(id: ItemId): ApiResult<Item>
}

/** [CabinetApi] поверх Ktor: базовый адрес, JSON и токен доступа настраивает [client]. */
class KtorCabinetApi(
    private val client: HttpClient,
) : CabinetApi {
    override suspend fun detail(id: ItemId): ApiResult<Item> =
        apiJson<Item>("items/detail") {
            client.get("items/detail") {
                parameter("id", id.value)
            }
        }
}
