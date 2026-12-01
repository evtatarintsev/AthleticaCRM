package org.athletica.crm.api.schemas.clients

import kotlinx.datetime.LocalDate
import kotlinx.serialization.Serializable
import org.athletica.crm.api.schemas.medicalcertificates.MedicalCertificateSchema
import org.athletica.crm.core.Gender
import org.athletica.crm.core.customfields.CustomFieldValue
import org.athletica.crm.core.entityids.ClientId
import org.athletica.crm.core.entityids.LeadSourceId
import org.athletica.crm.core.entityids.UploadId
import org.athletica.crm.core.money.Money
import kotlin.time.Instant

/** Полные данные клиента, возвращаемые после создания или запроса деталей. */
@Serializable
data class ClientDetailResponse(
    /** Уникальный идентификатор клиента. */
    val id: ClientId,
    /** Отображаемое имя клиента. */
    val name: String,
    /** Момент появления клиента в системе. */
    val createdAt: Instant,
    /** Идентификатор загрузки аватарки клиента, либо null если аватарка не задана. */
    val avatarId: UploadId? = null,
    /** День рождения клиента, либо null если не указан. */
    val birthday: LocalDate? = null,
    /** Пол клиента. */
    val gender: Gender,
    /** Группы в которых состоит клиент. */
    val groups: List<ClientGroup>,
    /** Баланс личного счёта клиента (отрицательный — задолженность). */
    val balance: Money,
    /** Документы, прикреплённые к клиенту. */
    val docs: List<ClientDoc>,
    /** Идентификатор источника клиента, либо null если не указан. */
    val leadSourceId: LeadSourceId? = null,
    /** Значения кастомных полей клиента. */
    val customFields: List<CustomFieldValue> = emptyList(),
    /** Контакты клиента (телефон, email и т.п.). */
    val contacts: List<ClientContactSchema> = emptyList(),
    /** Состояние клиента: активный или архивный. */
    val state: ClientState = ClientState.ACTIVE,
    /** Медицинская справка; `null` — настройка «Медицинские справки» выключена. */
    val medicalCertificate: MedicalCertificateSchema? = null,
)
