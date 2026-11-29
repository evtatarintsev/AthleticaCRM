package org.athletica.crm.api.schemas.medicalcertificates

import kotlinx.datetime.LocalDate
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonClassDiscriminator
import org.athletica.crm.api.schemas.upload.UploadResponse
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.UploadId

/** Состояние медицинской справки клиента на «сегодня» организации (дискриминатор `type`). */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonClassDiscriminator("type")
sealed interface MedicalCertificateStateSchema

/** Срок справки не задан. */
@Serializable
@SerialName("missing")
data object MissingMedicalCertificateState : MedicalCertificateStateSchema

/** Справка действительна до [until] включительно. */
@Serializable
@SerialName("valid")
data class ValidMedicalCertificateState(
    /** Последний день действия справки. */
    val until: LocalDate,
    /** До окончания справки осталось меньше 14 дней. */
    val expiringSoon: Boolean,
) : MedicalCertificateStateSchema

/** Справка просрочена: последний день действия [until] уже прошёл. */
@Serializable
@SerialName("expired")
data class ExpiredMedicalCertificateState(
    /** Последний день действия справки. */
    val until: LocalDate,
) : MedicalCertificateStateSchema

/** Медицинская справка клиента: состояние, документ и справка на проверке. */
@Serializable
data class MedicalCertificateSchema(
    /** Состояние текущей справки. */
    val state: MedicalCertificateStateSchema,
    /** Файл документа текущей справки; `null` — документа нет. */
    val document: UploadResponse? = null,
    /** Файл справки, загруженной клиентом и ждущей подтверждения; `null` — на проверке ничего нет. */
    val pendingDocument: UploadResponse? = null,
)

/** Фильтр списка клиентов по медицинской справке. */
@Serializable
enum class MedicalCertificateFilter {
    /** Срок справки не задан. */
    MISSING,

    /** Справка действительна, но до окончания меньше 14 дней. */
    EXPIRING,

    /** Справка просрочена. */
    EXPIRED,

    /** Есть справка на проверке. */
    PENDING,
}

/** Настройка организации «Медицинские справки». */
@Serializable
data class MedicalCertificateSettingsResponse(
    /** Включён ли контроль медицинских справок. */
    val enabled: Boolean,
)

/** Запрос на изменение настройки «Медицинские справки». */
@Serializable
data class UpdateMedicalCertificateSettingsRequest(
    /** Включить или выключить контроль медицинских справок. */
    val enabled: Boolean,
)

/** Запрос на установку срока справки клиента сотрудником. */
@Serializable
data class SetMedicalCertificateRequest(
    /** Клиент. */
    val clientId: ClientId,
    /** Последний день действия справки. */
    val validUntil: LocalDate,
    /** Загруженный файл документа справки; `null` — текущий документ справки остаётся. */
    val uploadId: UploadId? = null,
)

/** Запрос на снятие справки клиента или отклонение справки на проверке. */
@Serializable
data class MedicalCertificateClientRequest(
    /** Клиент. */
    val clientId: ClientId,
)

/** Запрос на подтверждение справки на проверке. */
@Serializable
data class ConfirmMedicalCertificateRequest(
    /** Клиент. */
    val clientId: ClientId,
    /** Последний день действия подтверждаемой справки. */
    val validUntil: LocalDate,
)

/** Справка выбранного клиента в кабинете. */
@Serializable
data class ClientAppMedicalCertificateResponse(
    /** Справка; `null` — организация не ведёт медицинские справки. */
    val certificate: MedicalCertificateSchema?,
)
