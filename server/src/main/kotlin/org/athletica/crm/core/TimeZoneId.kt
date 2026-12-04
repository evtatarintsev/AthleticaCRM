package org.athletica.crm.core

import kotlinx.datetime.TimeZone
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import org.athletica.crm.core.errors.CommonDomainError
import org.athletica.crm.core.errors.DomainError
import org.athletica.crm.core.errors.ensure
import kotlin.jvm.JvmInline

/**
 * Идентификатор часового пояса IANA (`Europe/Moscow`). Смещения вида `+03:00` не принимаются:
 * PostgreSQL читает POSIX-смещения с обратным знаком, а пояс организации подставляется в `AT TIME ZONE`.
 */
@Serializable(with = TimeZoneId.Serializer::class)
@JvmInline
value class TimeZoneId private constructor(val value: String) {
    companion object {
        /** Пояс [value]; неизвестный идентификатор — `INVALID_TIMEZONE`. */
        fun from(value: String): TimeZoneId {
            ensure(value in TimeZone.availableZoneIds) { CommonDomainError("INVALID_TIMEZONE", "Неизвестный часовой пояс") }
            return TimeZoneId(value)
        }
    }

    /** Сериализатор, проверяющий пояс при чтении. */
    object Serializer : KSerializer<TimeZoneId> {
        override val descriptor = PrimitiveSerialDescriptor("TimeZoneId", PrimitiveKind.STRING)

        override fun serialize(encoder: Encoder, value: TimeZoneId) = encoder.encodeString(value.value)

        override fun deserialize(decoder: Decoder): TimeZoneId =
            try {
                from(decoder.decodeString())
            } catch (e: DomainError) {
                throw SerializationException(e.message)
            }
    }
}
