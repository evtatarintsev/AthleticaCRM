// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.example.api

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import kotlinx.serialization.json.JsonClassDiscriminator

@Serializable
enum class Currency {
    @SerialName("RUB")
    RUB,
    @SerialName("USD")
    USD,
}

@Serializable
data class Item(
    /** Идентификатор. */
    val id: ItemId,
    val ref: String?,
    val note: String,
    val slug: String,
    val count: Int,
    val total: Long,
    val ratio: Double,
    val done: Boolean,
    val day: LocalDate,
    val at: Instant,
    val time: LocalTime,
    val price: Money,
    val state: State,
    val period: Period?,
    val tags: List<Tag>,
    val labels: Map<String, String>,
    val limit: Int = 20,
    val title: String? = null,
    val kind: Period = Period.LAST_MONTH,
)

@Serializable
@JvmInline
value class ItemId(
    val value: String,
)

/** Сумма в минорных единицах. */
@Serializable
data class Money(
    val minorUnits: Long,
    val currency: Currency,
)

@Serializable
enum class Period {
    @SerialName("last-month")
    LAST_MONTH,
    @SerialName("30d")
    LAST_30_DAYS,
}

/** Состояние элемента. */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonClassDiscriminator("type")
sealed interface State

@Serializable
@SerialName("expired")
data class StateExpired(
    val until: LocalDate,
) : State

@Serializable
@SerialName("missing")
data object StateMissing : State

@Serializable
data class Tag(
    val name: String,
    val color: String? = null,
)
