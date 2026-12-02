package models

import kotlin.jvm.JvmInline
import kotlinx.serialization.*
import kotlinx.serialization.descriptors.*
import kotlinx.serialization.encoding.*
import kotlinx.serialization.json.*

@Serializable(with = IdSerializer::class)
sealed interface Id {
    @JvmInline value class Str(val value: String) : Id
    @JvmInline value class Int32(val value: Int) : Id
}

object IdSerializer : KSerializer<Id> {
    // shortcut: descriptor is a dummy STRING, works for JSON only
    override val descriptor = PrimitiveSerialDescriptor("Id", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: Id) = when (value) {
        is Id.Str -> encoder.encodeString(value.value)
        is Id.Int32 -> encoder.encodeInt(value.value)
    }

    override fun deserialize(decoder: Decoder): Id {
        val json = decoder as? JsonDecoder ?: throw SerializationException("Id: only JSON supported")
        val p = json.decodeJsonElement() as? JsonPrimitive
            ?: throw SerializationException("Id: expected a primitive")
        if (p.isString) return Id.Str(p.content)
        p.intOrNull?.let { return Id.Int32(it) }
        throw SerializationException("Id: unexpected value $p")
    }
}
