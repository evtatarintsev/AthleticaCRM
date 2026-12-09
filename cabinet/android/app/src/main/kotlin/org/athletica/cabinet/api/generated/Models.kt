// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.athletica.cabinet.api.generated

import kotlin.time.Instant
import kotlinx.datetime.LocalDate
import kotlinx.datetime.LocalTime
import kotlinx.serialization.*
import kotlinx.serialization.json.JsonClassDiscriminator

@Serializable
enum class AttendancePresence {
    @SerialName("PRESENT")
    PRESENT,
    @SerialName("ABSENT")
    ABSENT,
}

@Serializable
data class ClientAppAbsenceNoticeRequest(
    val orgId: OrgId,
    val clientId: ClientId,
    val sessionId: SessionId,
)

@Serializable
data class ClientAppBalanceEntrySchema(
    val id: LedgerTransactionId,
    val occurredOn: LocalDate,
    val kind: LedgerKind,
    val amount: Money,
)

@Serializable
data class ClientAppBalanceResponse(
    val balance: Money,
    val unpaidSessions: Int,
    val entries: List<ClientAppBalanceEntrySchema>,
)

@Serializable
data class ClientAppDocumentResponse(
    val markdown: String,
)

@Serializable
data class ClientAppHomeResponse(
    val clientName: String,
    val orgName: String,
)

@Serializable
data class ClientAppInvitationRequest(
    val orgId: OrgId,
)

@Serializable
data class ClientAppInvitationSchema(
    val orgId: OrgId,
    val orgName: String,
    val invitedAt: Instant,
    val clientCount: Int,
)

@Serializable
data class ClientAppInvitationsResponse(
    val invitations: List<ClientAppInvitationSchema>,
)

@Serializable
data class ClientAppLoginRequest(
    val phone: String,
    val code: String? = null,
    val acceptedTermsVersion: String? = null,
    val callSecret: String? = null,
)

@Serializable
data class ClientAppMedicalCertificateResponse(
    val certificate: MedicalCertificateSchema?,
)

@Serializable
data class ClientAppMembershipDebitSchema(
    val sessionId: SessionId,
    val sessionDate: LocalDate,
    val groupName: String?,
)

@Serializable
data class ClientAppMembershipFreezeSchema(
    val startDate: LocalDate,
    val endDate: LocalDate,
)

@Serializable
data class ClientAppMembershipSchema(
    val id: MembershipId,
    val name: String,
    val state: ClientAppMembershipState,
    val sessionsTotal: Int?,
    val sessionsRemaining: Int?,
    val startDate: LocalDate?,
    val endDate: LocalDate?,
    val activateOn: LocalDate?,
    val endingSoon: List<EndingSoonReason>,
    val ended: Boolean,
    val freeze: ClientAppMembershipFreezeSchema?,
    val closedOn: LocalDate?,
    val debits: List<ClientAppMembershipDebitSchema>,
)

@Serializable
enum class ClientAppMembershipState {
    @SerialName("INACTIVE")
    INACTIVE,
    @SerialName("ACTIVE")
    ACTIVE,
    @SerialName("CLOSED")
    CLOSED,
    @SerialName("REVOKED")
    REVOKED,
}

@Serializable
data class ClientAppMembershipsResponse(
    val memberships: List<ClientAppMembershipSchema>,
)

@Serializable
data class ClientAppMovedFromSchema(
    val date: LocalDate,
    val startTime: LocalTime,
)

@Serializable
data class ClientAppProfileSchema(
    val orgId: OrgId,
    val orgName: String,
    val clientId: ClientId,
    val clientName: String,
)

@Serializable
data class ClientAppProfilesResponse(
    val profiles: List<ClientAppProfileSchema>,
    val newInvitations: Int,
)

@Serializable
data class ClientAppRefreshRequest(
    val refreshToken: String,
)

@Serializable
data class ClientAppRequestCallRequest(
    val phone: String,
)

@Serializable
data class ClientAppRequestCallResponse(
    val started: Boolean,
    val retryAfterSeconds: Long,
    val callPhone: String?,
    val callPhoneHtml: String?,
    val expiresInSeconds: Long,
    val termsVersion: String,
    val callSecret: String?,
)

@Serializable
data class ClientAppRequestCodeRequest(
    val phone: String,
)

@Serializable
data class ClientAppRequestCodeResponse(
    val sent: Boolean,
    val retryAfterSeconds: Long,
    val termsVersion: String,
)

@Serializable
data class ClientAppScheduleResponse(
    val weekStart: LocalDate,
    val today: LocalDate,
    val sessions: List<ClientAppScheduleSessionSchema>,
    val next: ClientAppScheduleSessionSchema?,
)

@Serializable
data class ClientAppScheduleSessionSchema(
    val sessionId: SessionId,
    val date: LocalDate,
    val startTime: LocalTime,
    val endTime: LocalTime,
    val groupName: String?,
    val hallName: String,
    val coaches: List<String>,
    val status: SessionStatus,
    val movedFrom: ClientAppMovedFromSchema?,
    val hasStarted: Boolean,
    val absenceNoticeAt: Instant?,
)

@Serializable
@JvmInline
value class ClientAppSessionId(
    val value: String,
)

@Serializable
data class ClientAppSessionSchema(
    val id: ClientAppSessionId,
    val browser: String?,
    val os: String?,
    val platform: DevicePlatform,
    val ip: String?,
    val createdAt: Instant,
    val lastSeenAt: Instant,
    val current: Boolean,
)

@Serializable
data class ClientAppSessionsResponse(
    val sessions: List<ClientAppSessionSchema>,
    val phone: String,
)

@Serializable
data class ClientAppTerminateSessionRequest(
    val sessionId: ClientAppSessionId,
)

@Serializable
data class ClientAppTokensResponse(
    val accessToken: String,
    val refreshToken: String,
)

@Serializable
data class ClientAppVisitSchema(
    val sessionId: SessionId,
    val date: LocalDate,
    val startTime: LocalTime,
    val groupName: String?,
    val presence: AttendancePresence,
)

@Serializable
data class ClientAppVisitsResponse(
    val monthStart: LocalDate,
    val visits: List<ClientAppVisitSchema>,
    val presentCount: Int,
    val planned: List<LocalDate>,
    val today: LocalDate,
)

@Serializable
@JvmInline
value class ClientId(
    val value: String,
)

@Serializable
enum class Currency {
    @SerialName("RUB")
    RUB,
    @SerialName("USD")
    USD,
    @SerialName("EUR")
    EUR,
    @SerialName("KZT")
    KZT,
    @SerialName("BYN")
    BYN,
    @SerialName("UAH")
    UAH,
}

@Serializable
enum class DevicePlatform {
    @SerialName("MACOS")
    MACOS,
    @SerialName("WINDOWS")
    WINDOWS,
    @SerialName("LINUX")
    LINUX,
    @SerialName("IOS")
    IOS,
    @SerialName("ANDROID")
    ANDROID,
    @SerialName("OTHER")
    OTHER,
}

@Serializable
enum class EndingSoonReason {
    @SerialName("BY_DATE")
    BY_DATE,
    @SerialName("BY_SESSIONS")
    BY_SESSIONS,
}

@Serializable
enum class LedgerKind {
    @SerialName("SALE")
    SALE,
    @SerialName("SALE_RETURN")
    SALE_RETURN,
    @SerialName("PAYMENT")
    PAYMENT,
    @SerialName("PAYOUT")
    PAYOUT,
    @SerialName("ADJUSTMENT")
    ADJUSTMENT,
    @SerialName("INCOME")
    INCOME,
    @SerialName("EXPENSE")
    EXPENSE,
    @SerialName("TRANSFER")
    TRANSFER,
    @SerialName("OPENING")
    OPENING,
    @SerialName("REVERSAL")
    REVERSAL,
}

@Serializable
@JvmInline
value class LedgerTransactionId(
    val value: String,
)

@Serializable
data class MedicalCertificateSchema(
    val state: MedicalCertificateStateSchema,
    val document: UploadResponse? = null,
    val pendingDocument: UploadResponse? = null,
)

@OptIn(ExperimentalSerializationApi::class)
@Serializable
@JsonClassDiscriminator("type")
sealed interface MedicalCertificateStateSchema

@Serializable
@SerialName("expired")
data class MedicalCertificateStateSchemaExpired(
    val until: LocalDate,
) : MedicalCertificateStateSchema

@Serializable
@SerialName("missing")
data object MedicalCertificateStateSchemaMissing : MedicalCertificateStateSchema

@Serializable
@SerialName("valid")
data class MedicalCertificateStateSchemaValid(
    val until: LocalDate,
    val expiringSoon: Boolean,
) : MedicalCertificateStateSchema

@Serializable
@JvmInline
value class MembershipId(
    val value: String,
)

@Serializable
data class Money(
    val minorUnits: Long,
    val currency: Currency,
)

@Serializable
@JvmInline
value class OrgId(
    val value: String,
)

@Serializable
@JvmInline
value class SessionId(
    val value: String,
)

@Serializable
enum class SessionStatus {
    @SerialName("SCHEDULED")
    SCHEDULED,
    @SerialName("COMPLETED")
    COMPLETED,
    @SerialName("CANCELLED")
    CANCELLED,
}

@Serializable
@JvmInline
value class UploadId(
    val value: String,
)

@Serializable
data class UploadResponse(
    val id: UploadId,
    val url: String,
    val originalName: String,
    val contentType: String,
    val sizeBytes: Long,
)
