package org.athletica.cabinet

import android.app.Application
import android.os.Build
import androidx.datastore.preferences.preferencesDataStore
import io.ktor.client.engine.okhttp.OkHttp
import org.athletica.cabinet.network.CabinetClient
import org.athletica.cabinet.session.KeystoreCipher
import org.athletica.cabinet.session.ProfileStore
import org.athletica.cabinet.session.SessionStore
import java.util.Locale

/** Хранилище приложения: сеанс и выбранный профиль. */
private val android.content.Context.store by preferencesDataStore("cabinet")

/** Приложение кабинета: собирает зависимости один раз на процесс, без DI-фреймворка. */
class CabinetApplication : Application() {
    /** Сеанс на устройстве. */
    val sessions by lazy { SessionStore(store, KeystoreCipher()) }

    /** Выбранный профиль. */
    val profiles by lazy { ProfileStore(store) }

    /** HTTP-клиент и API кабинета. */
    val client by lazy {
        CabinetClient(
            engine = OkHttp.create(),
            baseUrl = BuildConfig.API_URL,
            userAgent = "Athletica/${BuildConfig.VERSION_NAME} (Android ${Build.VERSION.RELEASE}; ${Build.MODEL})",
            language = { Locale.getDefault().toLanguageTag() },
            sessions = sessions,
        )
    }
}
