// Сгенерировано эмиттером typespec-kotlin-client-emitter из спеки typespec/main.tsp.
// Не редактировать вручную: после изменения спеки выполните `mise run generate`.

package org.athletica.cabinet.api.generated

import io.ktor.client.HttpClient
import io.ktor.client.plugins.auth.AuthCircuitBreaker
import io.ktor.client.request.*
import io.ktor.client.request.forms.*
import io.ktor.http.*
import kotlinx.datetime.LocalDate

/** Клиентский API Cabinet: метод на операцию спеки, ошибки — значения [ApiError]. */
interface CabinetApi {
    suspend fun absenceNoticesCancel(body: ClientAppAbsenceNoticeRequest): ApiResult<Unit>

    suspend fun absenceNoticesCreate(body: ClientAppAbsenceNoticeRequest): ApiResult<Unit>

    suspend fun accountDelete(): ApiResult<Unit>

    suspend fun balance(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppBalanceResponse>

    suspend fun connect(body: ClientAppInvitationRequest): ApiResult<Unit>

    suspend fun home(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppHomeResponse>

    suspend fun invitations(): ApiResult<ClientAppInvitationsResponse>

    suspend fun login(body: ClientAppLoginRequest): ApiResult<Unit>

    suspend fun logout(): ApiResult<Unit>

    suspend fun medicalCertificate(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppMedicalCertificateResponse>

    suspend fun medicalCertificateUpload(orgId: OrgId, clientId: ClientId, file: UploadFile): ApiResult<Unit>

    suspend fun memberships(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppMembershipsResponse>

    suspend fun mobileLogin(body: ClientAppLoginRequest): ApiResult<ClientAppTokensResponse>

    suspend fun mobileRefresh(body: ClientAppRefreshRequest): ApiResult<ClientAppTokensResponse>

    suspend fun notMe(body: ClientAppInvitationRequest): ApiResult<Unit>

    suspend fun privacyPolicy(): ApiResult<ClientAppDocumentResponse>

    suspend fun profiles(): ApiResult<ClientAppProfilesResponse>

    suspend fun refresh(): ApiResult<Unit>

    suspend fun requestCall(body: ClientAppRequestCallRequest): ApiResult<ClientAppRequestCallResponse>

    suspend fun requestCode(body: ClientAppRequestCodeRequest): ApiResult<ClientAppRequestCodeResponse>

    suspend fun schedule(orgId: OrgId, clientId: ClientId, weekOf: LocalDate? = null): ApiResult<ClientAppScheduleResponse>

    suspend fun sessions(): ApiResult<ClientAppSessionsResponse>

    suspend fun sessionsTerminate(body: ClientAppTerminateSessionRequest): ApiResult<Unit>

    suspend fun sessionsTerminateOthers(): ApiResult<Unit>

    suspend fun visits(orgId: OrgId, clientId: ClientId, monthOf: LocalDate? = null): ApiResult<ClientAppVisitsResponse>
}

/** [CabinetApi] поверх Ktor: базовый адрес, JSON и токен доступа настраивает [client]. */
class KtorCabinetApi(
    private val client: HttpClient,
) : CabinetApi {
    override suspend fun absenceNoticesCancel(body: ClientAppAbsenceNoticeRequest): ApiResult<Unit> =
        apiUnit("client-app/absence-notices/cancel") {
            client.post("client-app/absence-notices/cancel") {
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun absenceNoticesCreate(body: ClientAppAbsenceNoticeRequest): ApiResult<Unit> =
        apiUnit("client-app/absence-notices/create") {
            client.post("client-app/absence-notices/create") {
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun accountDelete(): ApiResult<Unit> =
        apiUnit("client-app/account/delete") {
            client.post("client-app/account/delete")
        }

    override suspend fun balance(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppBalanceResponse> =
        apiJson<ClientAppBalanceResponse>("client-app/balance") {
            client.get("client-app/balance") {
                parameter("orgId", orgId.value)
                parameter("clientId", clientId.value)
            }
        }

    override suspend fun connect(body: ClientAppInvitationRequest): ApiResult<Unit> =
        apiUnit("client-app/connect") {
            client.post("client-app/connect") {
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun home(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppHomeResponse> =
        apiJson<ClientAppHomeResponse>("client-app/home") {
            client.get("client-app/home") {
                parameter("orgId", orgId.value)
                parameter("clientId", clientId.value)
            }
        }

    override suspend fun invitations(): ApiResult<ClientAppInvitationsResponse> =
        apiJson<ClientAppInvitationsResponse>("client-app/invitations") {
            client.get("client-app/invitations")
        }

    override suspend fun login(body: ClientAppLoginRequest): ApiResult<Unit> =
        apiUnit("client-app/auth/login") {
            client.post("client-app/auth/login") {
                attributes.put(AuthCircuitBreaker, Unit)
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun logout(): ApiResult<Unit> =
        apiUnit("client-app/auth/logout") {
            client.post("client-app/auth/logout")
        }

    override suspend fun medicalCertificate(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppMedicalCertificateResponse> =
        apiJson<ClientAppMedicalCertificateResponse>("client-app/medical-certificate") {
            client.get("client-app/medical-certificate") {
                parameter("orgId", orgId.value)
                parameter("clientId", clientId.value)
            }
        }

    override suspend fun medicalCertificateUpload(orgId: OrgId, clientId: ClientId, file: UploadFile): ApiResult<Unit> =
        apiUnit("client-app/medical-certificate/upload") {
            client.submitFormWithBinaryData(
                "client-app/medical-certificate/upload",
                formData {
                    append("orgId", orgId.value)
                    append("clientId", clientId.value)
                    appendFile("file", file)
                },
            )
        }

    override suspend fun memberships(orgId: OrgId, clientId: ClientId): ApiResult<ClientAppMembershipsResponse> =
        apiJson<ClientAppMembershipsResponse>("client-app/memberships") {
            client.get("client-app/memberships") {
                parameter("orgId", orgId.value)
                parameter("clientId", clientId.value)
            }
        }

    override suspend fun mobileLogin(body: ClientAppLoginRequest): ApiResult<ClientAppTokensResponse> =
        apiJson<ClientAppTokensResponse>("client-app/auth/mobile/login") {
            client.post("client-app/auth/mobile/login") {
                attributes.put(AuthCircuitBreaker, Unit)
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun mobileRefresh(body: ClientAppRefreshRequest): ApiResult<ClientAppTokensResponse> =
        apiJson<ClientAppTokensResponse>("client-app/auth/mobile/refresh") {
            client.post("client-app/auth/mobile/refresh") {
                attributes.put(AuthCircuitBreaker, Unit)
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun notMe(body: ClientAppInvitationRequest): ApiResult<Unit> =
        apiUnit("client-app/not-me") {
            client.post("client-app/not-me") {
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun privacyPolicy(): ApiResult<ClientAppDocumentResponse> =
        apiJson<ClientAppDocumentResponse>("client-app/privacy-policy") {
            client.get("client-app/privacy-policy") {
                attributes.put(AuthCircuitBreaker, Unit)
            }
        }

    override suspend fun profiles(): ApiResult<ClientAppProfilesResponse> =
        apiJson<ClientAppProfilesResponse>("client-app/profiles") {
            client.get("client-app/profiles")
        }

    override suspend fun refresh(): ApiResult<Unit> =
        apiUnit("client-app/auth/refresh") {
            client.post("client-app/auth/refresh") {
                attributes.put(AuthCircuitBreaker, Unit)
            }
        }

    override suspend fun requestCall(body: ClientAppRequestCallRequest): ApiResult<ClientAppRequestCallResponse> =
        apiJson<ClientAppRequestCallResponse>("client-app/auth/request-call") {
            client.post("client-app/auth/request-call") {
                attributes.put(AuthCircuitBreaker, Unit)
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun requestCode(body: ClientAppRequestCodeRequest): ApiResult<ClientAppRequestCodeResponse> =
        apiJson<ClientAppRequestCodeResponse>("client-app/auth/request-code") {
            client.post("client-app/auth/request-code") {
                attributes.put(AuthCircuitBreaker, Unit)
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun schedule(orgId: OrgId, clientId: ClientId, weekOf: LocalDate?): ApiResult<ClientAppScheduleResponse> =
        apiJson<ClientAppScheduleResponse>("client-app/schedule") {
            client.get("client-app/schedule") {
                parameter("orgId", orgId.value)
                parameter("clientId", clientId.value)
                parameter("weekOf", weekOf)
            }
        }

    override suspend fun sessions(): ApiResult<ClientAppSessionsResponse> =
        apiJson<ClientAppSessionsResponse>("client-app/sessions") {
            client.get("client-app/sessions")
        }

    override suspend fun sessionsTerminate(body: ClientAppTerminateSessionRequest): ApiResult<Unit> =
        apiUnit("client-app/sessions/terminate") {
            client.post("client-app/sessions/terminate") {
                contentType(ContentType.Application.Json)
                setBody(body)
            }
        }

    override suspend fun sessionsTerminateOthers(): ApiResult<Unit> =
        apiUnit("client-app/sessions/terminate-others") {
            client.post("client-app/sessions/terminate-others")
        }

    override suspend fun visits(orgId: OrgId, clientId: ClientId, monthOf: LocalDate?): ApiResult<ClientAppVisitsResponse> =
        apiJson<ClientAppVisitsResponse>("client-app/visits") {
            client.get("client-app/visits") {
                parameter("orgId", orgId.value)
                parameter("clientId", clientId.value)
                parameter("monthOf", monthOf)
            }
        }
}
