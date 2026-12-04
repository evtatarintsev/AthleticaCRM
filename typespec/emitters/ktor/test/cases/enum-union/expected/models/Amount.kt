package models

import kotlin.jvm.JvmInline
import kotlinx.serialization.*
import kotlinx.serialization.descriptors.*
import kotlinx.serialization.encoding.*
import kotlinx.serialization.json.*

@Serializable(with = AmountSerializer::class)
sealed interface Amount {
    @JvmInline value class Float64(val value: Double) : Amount
    @JvmInline value class Int64(val value: Long) : Amount
    @JvmInline value class Bool(val value: Boolean) : Amount
}

object AmountSerializer : KSerializer<Amount> {
    // shortcut: descriptor is a dummy STRING, works for JSON only
    override val descriptor = PrimitiveSerialDescriptor("Amount", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: Amount) = when (value) {
        is Amount.Float64 -> encoder.encodeDouble(value.value)
        is Amount.Int64 -> encoder.encodeLong(value.value)
        is Amount.Bool -> encoder.encodeBoolean(value.value)
    }

    override fun deserialize(decoder: Decoder): Amount {
        val json = decoder as? JsonDecoder ?: throw SerializationException("Amount: only JSON supported")
        val p = json.decodeJsonElement() as? JsonPrimitive
            ?: throw SerializationException("Amount: expected a primitive")
        if (p.isString) throw SerializationException("Amount: unexpected string")
        p.booleanOrNull?.let { return Amount.Bool(it) }
        p.longOrNull?.let { return Amount.Int64(it) }
        p.doubleOrNull?.let { return Amount.Float64(it) }
        throw SerializationException("Amount: unexpected value $p")
    }
}
