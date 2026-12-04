// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.example.api

import kotlinx.datetime.LocalDate
import kotlinx.serialization.*

@Serializable
data class ConnectRequest(
    val orgId: OrgId,
)

@Serializable
@JvmInline
value class OrgId(
    val value: String,
)

@Serializable
data class Tokens(
    val accessToken: String,
)

@Serializable
data class Week(
    val start: LocalDate,
)
