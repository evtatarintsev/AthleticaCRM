package org.athletica.cabinet.home

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import io.ktor.http.ContentType
import io.ktor.utils.io.jvm.javaio.toByteReadChannel
import kotlinx.coroutines.launch
import org.athletica.cabinet.R
import org.athletica.cabinet.api.generated.ApiError
import org.athletica.cabinet.api.generated.ApiResult
import org.athletica.cabinet.api.generated.CabinetApi
import org.athletica.cabinet.api.generated.ClientAppProfileSchema
import org.athletica.cabinet.api.generated.MedicalCertificateStateSchema
import org.athletica.cabinet.api.generated.MedicalCertificateStateSchemaExpired
import org.athletica.cabinet.api.generated.MedicalCertificateStateSchemaMissing
import org.athletica.cabinet.api.generated.MedicalCertificateStateSchemaValid
import org.athletica.cabinet.api.generated.UploadFile
import org.athletica.cabinet.ui.CabinetCard
import org.athletica.cabinet.ui.ErrorText
import org.athletica.cabinet.ui.LoadedContent
import org.athletica.cabinet.ui.Muted
import org.athletica.cabinet.ui.Palette
import org.athletica.cabinet.ui.errorText
import org.athletica.cabinet.ui.fullDate
import org.athletica.cabinet.ui.rememberLoaded
import java.io.FileNotFoundException

/** Наибольший размер файла справки, как на сервере: 10 МБ. */
private const val MAX_BYTES = 10L * 1024 * 1024

/** Типы файлов справки, которые предлагает системный выбор, — как `accept` в вебе. */
private val TYPES = arrayOf("image/*", "application/pdf")

/** Файл [uri] для загрузки: имя, тип и размер из системы; поток открывается при отправке. */
private fun uploadFile(
    context: Context,
    uri: Uri,
): UploadFile {
    val resolver = context.contentResolver
    var name = "certificate"
    var size: Long? = null
    resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
        if (it.moveToFirst()) {
            name = it.getString(0) ?: name
            size = if (it.isNull(1)) null else it.getLong(1)
        }
    }
    val type = resolver.getType(uri)?.let(ContentType::parse) ?: ContentType.Application.OctetStream
    return UploadFile(name, type, size) {
        (resolver.openInputStream(uri) ?: throw FileNotFoundException(uri.toString())).toByteReadChannel()
    }
}

/**
 * Блок медицинской справки профиля [profile] на главной: состояние и дата, скачивание документа,
 * пометка «на проверке» и загрузка фото или PDF новой справки системным выбором файлов.
 * Организация без справок — блок скрыт.
 */
@Composable
fun MedicalCertificateBlock(
    api: CabinetApi,
    profile: ClientAppProfileSchema,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val (state, reload) =
        rememberLoaded("certificate/${profile.orgId.value}/${profile.clientId.value}") { api.medicalCertificate(profile.orgId, profile.clientId) }
    val tooLarge = stringResource(R.string.certificate_tooLarge)
    var failure by remember { mutableStateOf<ApiError?>(null) }
    val pick =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri == null) {
                return@rememberLauncherForActivityResult
            }
            error = null
            failure = null
            val file = uploadFile(context, uri)
            if ((file.size ?: 0) > MAX_BYTES) {
                error = tooLarge
                return@rememberLauncherForActivityResult
            }
            scope.launch {
                busy = true
                val result = api.medicalCertificateUpload(profile.orgId, profile.clientId, file)
                busy = false
                when (result) {
                    is ApiResult.Success -> reload()
                    is ApiResult.Failure -> failure = result.error
                }
            }
        }
    LoadedContent(state, reload) { response ->
        val certificate = response.certificate ?: return@LoadedContent
        CabinetCard {
            Text(stringResource(R.string.certificate_title), style = MaterialTheme.typography.titleMedium)
            CertificateState(certificate.state)
            certificate.document?.let { document ->
                TextButton({ context.startActivity(Intent(Intent.ACTION_VIEW, document.url.toUri())) }) {
                    Text(stringResource(R.string.certificate_download))
                }
            }
            if (certificate.pendingDocument != null) {
                Muted(stringResource(R.string.certificate_pending))
            }
            OutlinedButton({ pick.launch(TYPES) }, enabled = !busy) {
                Text(stringResource(if (busy) R.string.certificate_uploading else R.string.certificate_upload))
            }
            error?.let { ErrorText(it) }
            failure?.let { ErrorText(errorText(it)) }
        }
    }
}

/** Состояние справки [state] с датой. */
@Composable
private fun CertificateState(state: MedicalCertificateStateSchema) {
    val locale = LocalConfiguration.current.locales[0]
    when (state) {
        MedicalCertificateStateSchemaMissing -> Muted(stringResource(R.string.certificate_missing))
        is MedicalCertificateStateSchemaValid -> {
            Text(stringResource(R.string.certificate_validUntil, fullDate(state.until, locale)))
            if (state.expiringSoon) {
                Text(stringResource(R.string.certificate_expiringSoon), color = Palette.warningText)
            }
        }
        is MedicalCertificateStateSchemaExpired ->
            Text(stringResource(R.string.certificate_expiredSince, fullDate(state.until, locale)), color = Palette.warningText)
    }
}
