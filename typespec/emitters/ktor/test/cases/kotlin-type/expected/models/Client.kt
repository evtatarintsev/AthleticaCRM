package models

import com.example.Level
import com.example.ids.ClientId
import com.example.money.Money
import kotlinx.serialization.*

@Serializable
data class Client(
    @SerialName("id")
    val id: ClientId,
    @SerialName("manager")
    val manager: ClientId?,
    @SerialName("balance")
    val balance: Money,
    @SerialName("level")
    val level: Level,
)
